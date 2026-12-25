//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Shorter ways to calculate the same.
//!
//! Every calculation cuts off what does not fit into 32 bits, so a sum may be put together in any order.

use crate::assembler::length_of_number;
use crate::tree::{is_comparison, one, opposite, two, Expression, Outline, Step};
use mote_machine::function::{self, by_number};
use mote_machine::instruction as code;
use Expression::{Number, One, Two};

/// Simplify all calculations of a part.
pub fn simplify(outline: &mut Outline, part: usize) {
    for (_, step) in &mut outline.parts[part].steps {
        for value in step.values_mut() {
            *value = simplified(value.clone());
        }
        shorter_function(step);
    }
}

/// `pin.write 4, 1` is `pin.high 4`, and `pin.write 4, 0` is `pin.low 4`. Both have one number less.
fn shorter_function(step: &mut Step) {
    let Step::Device(description, arguments) = step else { return };
    let function = match (description.function, arguments.as_slice()) {
        (function::PIN_WRITE, [_, Number(1)]) => function::PIN_HIGH,
        (function::PIN_WRITE, [_, Number(0)]) => function::PIN_LOW,
        _ => return,
    };
    if let Some(shorter) = by_number(function) {
        *description = shorter;
        arguments.truncate(1);
    }
}

/// The same calculation, simplified from the inside to the outside.
pub fn simplified(mut value: Expression) -> Expression {
    for inner in value.inner_mut() {
        *inner = simplified(inner.clone());
    }
    match value {
        One(instruction, value) => one(instruction, *value),
        Two(instruction, left, right) => simplified_two(instruction, *left, *right),
        value => value,
    }
}

fn simplified_two(instruction: u8, left: Expression, right: Expression) -> Expression {
    match (left, right) {
        // Two fixed numbers.
        (Number(left), Number(right)) => two(instruction, Number(left), Number(right)),
        // The fixed number goes to the right: only one of the two sides does anything, so the order does not matter.
        (Number(0), value) if instruction == code::SUBTRACT => one(code::NEGATIVE, value),
        (Number(left), value) => match turned_around(instruction) {
            Some(instruction) => with_number(instruction, value, left),
            None => two(instruction, Number(left), value),
        },
        (value, Number(right)) => with_number(instruction, value, right),
        // `x + -y` is `x - y`, and `x - -y` is `x + y`.
        (left, One(code::NEGATIVE, right)) if instruction == code::ADD => two(code::SUBTRACT, left, *right),
        (left, One(code::NEGATIVE, right)) if instruction == code::SUBTRACT => two(code::ADD, left, *right),
        (left, right) => two(instruction, left, right),
    }
}

/// The instruction that does the same with its two values exchanged: `5 < x` is `x > 5`.
fn turned_around(instruction: u8) -> Option<u8> {
    match instruction {
        code::ADD | code::MULTIPLY | code::AND | code::OR | code::XOR => Some(instruction),
        code::LESS => Some(code::GREATER),
        code::LESS_OR_EQUAL => Some(code::GREATER_OR_EQUAL),
        code::GREATER => Some(code::LESS),
        code::GREATER_OR_EQUAL => Some(code::LESS_OR_EQUAL),
        code::EQUAL | code::NOT_EQUAL => Some(instruction),
        _ => None,
    }
}

/// A calculation with a fixed number on the right side.
fn with_number(instruction: u8, value: Expression, right: i32) -> Expression {
    match (instruction, right) {
        (code::ADD | code::SUBTRACT | code::OR | code::XOR, 0) => return value,
        (code::MULTIPLY | code::DIVIDE, 1) | (code::AND, -1) => return value,
        (code::MULTIPLY | code::DIVIDE, -1) => return one(code::NEGATIVE, value),
        (code::XOR, -1) => return one(code::NOT, value),
        // `(x > 5) = 0` is `x <= 5`.
        (code::EQUAL, 0) if is_condition(&value) => {
            if let Some(opposite) = opposite(&value) {
                return opposite;
            }
        }
        (code::NOT_EQUAL, 0) | (code::EQUAL, -1) if is_condition(&value) => return value,
        _ => {}
    }
    // `x - 5` counts as `x + -5` here, so that there is only one kind of sum.
    let adds = |instruction: u8, number: i32| match instruction {
        code::ADD => Some(number),
        code::SUBTRACT => Some(number.wrapping_neg()),
        _ => None,
    };
    if let Two(inner, first, second) = &value {
        match (first.as_ref(), second.as_ref()) {
            (first, Number(second)) => {
                match (adds(*inner, *second), adds(instruction, right)) {
                    // `x + 2 + 3`
                    (Some(second), Some(right)) => {
                        return with_number(code::ADD, first.clone(), second.wrapping_add(right));
                    }
                    // `x + 2 = 5` is `x = 3`. This is not true for `<`: the sum can go over the end.
                    (Some(second), None) if matches!(instruction, code::EQUAL | code::NOT_EQUAL) => {
                        return with_number(instruction, first.clone(), right.wrapping_sub(second));
                    }
                    _ => {}
                }
                if instruction == code::MULTIPLY && *inner == code::MULTIPLY {
                    return with_number(code::MULTIPLY, first.clone(), second.wrapping_mul(right));
                }
            }
            // `2 - x + 3`
            (Number(first), second) if *inner == code::SUBTRACT => {
                if let Some(right) = adds(instruction, right) {
                    return simplified_two(code::SUBTRACT, Number(first.wrapping_add(right)), second.clone());
                }
            }
            _ => {}
        }
    }
    let (instruction, right) = shorter_number(instruction, right);
    two(instruction, value, Number(right))
}

/// Whether a calculation gives only -1 or 0.
fn is_condition(value: &Expression) -> bool {
    match value {
        Two(code::AND | code::OR | code::XOR, left, right) => is_condition(left) && is_condition(right),
        Two(instruction, ..) => is_comparison(*instruction),
        One(code::NOT, value) => is_condition(value),
        Number(number) => matches!(number, 0 | -1),
        _ => false,
    }
}

/// `x < 16` needs two bytes for its number, and `x <= 15` only one. `x + -5` is `x - 5`.
fn shorter_number(instruction: u8, right: i32) -> (u8, i32) {
    let other = match instruction {
        code::ADD => Some((code::SUBTRACT, right.wrapping_neg())),
        code::SUBTRACT => Some((code::ADD, right.wrapping_neg())),
        // `checked_sub` gives `None` for the smallest number, which has none below it.
        code::LESS => right.checked_sub(1).map(|right| (code::LESS_OR_EQUAL, right)),
        code::GREATER_OR_EQUAL => right.checked_sub(1).map(|right| (code::GREATER, right)),
        code::GREATER => right.checked_add(1).map(|right| (code::GREATER_OR_EQUAL, right)),
        code::LESS_OR_EQUAL => right.checked_add(1).map(|right| (code::LESS, right)),
        _ => None,
    };
    match other {
        Some((instruction, other)) if length_of_number(other) < length_of_number(right) => (instruction, other),
        _ => (instruction, right),
    }
}
