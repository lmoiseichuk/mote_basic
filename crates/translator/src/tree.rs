//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What the parser makes of a program, and the generator turns into bytecode.
//!
//! Calculations are trees: `a + b * 2` is an addition whose right side is a multiplication.
//! Statements are a flat list of simple steps, in which `if`, `for` and all other blocks have already
//! become labels and jumps.

use crate::complaint::Place;
use mote_machine::function::Description;
use mote_machine::instruction as code;
use mote_machine::interpreter::{calculate, convert};

/// A variable: the list it belongs to, and its number there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variable {
    /// Lives as long as the program: the main program's variables, and the `static` ones of procedures.
    Program(usize),
    /// Lives as long as its procedure runs. The arguments are the first ones.
    Own(usize),
}

/// A calculation.
///
/// `Box` puts the inner expression somewhere else in memory. Without it an expression would contain an
/// expression that contains an expression, and the compiler could not tell its size.
#[derive(Clone, PartialEq, Debug)]
pub enum Expression {
    Number(i32),
    Text(String),
    Variable(Variable),
    /// An element of an array: the array's number and the index, counted from 0.
    Element(usize, Box<Expression>),
    /// Call a function of the program.
    Call(usize, Vec<Expression>),
    /// Call a device function.
    Device(&'static Description, Vec<Expression>),
    /// The next value of the `data` lines.
    Read,
    /// An instruction with one value.
    One(u8, Box<Expression>),
    /// An instruction with two values.
    Two(u8, Box<Expression>, Box<Expression>),
}

/// A calculation with one value, worked out at once if the value is a fixed number.
pub fn one(instruction: u8, value: Expression) -> Expression {
    if instruction == code::NOT {
        // `not a = b` is the same as `a <> b`, and a byte shorter.
        if let Some(opposite) = opposite(&value) {
            return opposite;
        }
    }
    match value {
        Expression::Number(number) => Expression::Number(convert(instruction, number)),
        // Two of them cancel each other out: `not not a` is `a`.
        Expression::One(inner, value) if inner == instruction && matches!(inner, code::NOT | code::NEGATIVE) => *value,
        value => Expression::One(instruction, Box::new(value)),
    }
}

/// A calculation with two values, worked out at once if both are fixed numbers.
pub fn two(instruction: u8, left: Expression, right: Expression) -> Expression {
    match (left, right) {
        (Expression::Number(left), Expression::Number(right)) => {
            Expression::Number(calculate(instruction, left, right))
        }
        (left, right) => Expression::Two(instruction, Box::new(left), Box::new(right)),
    }
}

pub fn is_comparison(instruction: u8) -> bool {
    (code::LESS..=code::GREATER_OR_EQUAL).contains(&instruction)
}

/// The condition that is true whenever this one is false, if it takes as many instructions: comparisons,
/// also several of them joined by `and` and `or`.
pub fn opposite(condition: &Expression) -> Option<Expression> {
    let Expression::Two(instruction, left, right) = condition else { return None };
    let turned = match *instruction {
        // The lower three bits say when a comparison is true, so turning them around is enough.
        comparison if is_comparison(comparison) => {
            return Some(Expression::Two(comparison ^ 0x07, left.clone(), right.clone()));
        }
        // `not (a = 1 and b = 2)` is `a <> 1 or b <> 2`.
        code::AND => code::OR,
        code::OR => code::AND,
        _ => return None,
    };
    // `?` leaves this function with `None` if one of the two sides has no opposite.
    Some(Expression::Two(turned, Box::new(opposite(left)?), Box::new(opposite(right)?)))
}

/// A place in a list of steps that jumps lead to.
pub type Label = usize;

/// Where a `for` loop ends.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Limit {
    Number(i8),
    Variable(Variable),
}

/// One step of a program.
#[derive(Clone, PartialEq, Debug)]
pub enum Step {
    Label(Label),
    Jump(Label),
    /// Jump if the condition is true, or if it is false, as the second value says.
    JumpIf(Expression, bool, Label),
    Set(Variable, Expression),
    /// Array, index, value.
    SetElement(usize, Expression, Expression),
    /// Add 1 to the variable, and jump while it is not above the limit.
    Next(Variable, Limit, Label),
    Gosub(Label),
    Return,
    /// Call a `sub` of the program.
    Call(usize, Vec<Expression>),
    /// Call a device function that gives no value.
    Device(&'static Description, Vec<Expression>),
    /// Read the `data` values from this one on.
    Restore(usize),
    /// Leave a procedure; a function gives this value.
    Leave(Option<Expression>),
    End,
}

/// The main program or a procedure.
pub struct Part {
    pub name: String,
    pub arguments: usize,
    pub gives_value: bool,
    /// The names of its own variables, the arguments first.
    pub own: Vec<String>,
    /// Its steps, each with the line it comes from.
    pub steps: Vec<(Place, Step)>,
}

/// A whole program.
pub struct Outline {
    /// The main program, then the procedures.
    pub parts: Vec<Part>,
    /// The names of the program's variables.
    pub variables: Vec<String>,
    /// The number of elements of each array.
    pub arrays: Vec<usize>,
    pub data: Vec<i32>,
    /// Device functions and the answers the program wants when they are missing.
    pub stubs: Vec<(&'static Description, i32)>,
}
