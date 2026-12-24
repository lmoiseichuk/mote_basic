//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Calculations: which operator comes first, and what stands between the operators.

use super::Parser;
use crate::complaint::{complaint, Complaint, Place};
use crate::lexer::{describe, Token};
use crate::tree::{is_comparison, one, two, Expression};
use crate::words;
use mote_machine::instruction as code;

/// The operators with two sides, from the one that is worked out last to the one that comes first.
///
/// This is QuickBASIC's order. It differs from that of C and Rust in three places, for which
/// [`advice`] asks for brackets.
const LEVELS: [&[(&str, u8)]; 8] = [
    &[("xor", code::XOR)],
    &[("or", code::OR)],
    &[("and", code::AND)],
    // `not` stands between `and` and the comparisons.
    &[
        ("=", code::EQUAL),
        ("<>", code::NOT_EQUAL),
        ("<", code::LESS),
        ("<=", code::LESS_OR_EQUAL),
        (">", code::GREATER),
        (">=", code::GREATER_OR_EQUAL),
    ],
    &[("+", code::ADD), ("-", code::SUBTRACT)],
    &[("mod", code::REMAINDER)],
    &[("\\", code::DIVIDE)],
    &[("*", code::MULTIPLY)],
];

const COMPARISONS: usize = 3;

/// How deep a calculation may be nested, and how many values it may have in all. Nobody writes that much.
/// But the functions here call themselves for every bracket, and without a limit an absurd line would end
/// the translator instead of the translation.
const DEEPEST: usize = 50;
const LONGEST: usize = 500;

/// A piece of a calculation, and the operator that was worked out last in it. There is none in a
/// single value or in brackets.
struct Piece {
    expression: Expression,
    last: Option<u8>,
}

impl Parser<'_> {
    /// Read a calculation.
    pub(super) fn expression(&mut self) -> Result<Expression, Complaint> {
        let piece = self.level(0)?;
        Ok(piece.expression)
    }

    /// Read the right side of `x = ...`.
    pub(super) fn right_side(&mut self) -> Result<Expression, Complaint> {
        let place = self.here();
        let piece = self.level(0)?;
        if piece.last == Some(code::EQUAL) {
            let text = "the second `=` compares, it does not set anything. Put the comparison in \
                        brackets, or write two statements";
            return Err(complaint(place, text));
        }
        Ok(piece.expression)
    }

    /// Read the condition of an `if` or a loop.
    pub(super) fn condition(&mut self) -> Result<Expression, Complaint> {
        let place = self.here();
        let condition = self.expression()?;
        if let Some(name) = flipped_device(&condition) {
            let text = format!(
                "`not` flips every bit, so `not {name}` is true for 1 as well. Compare with a number, \
                 as in `{name} = 0`"
            );
            return Err(complaint(place, text));
        }
        Ok(condition)
    }

    /// Read everything that the operators of this level and the later ones combine.
    fn level(&mut self, level: usize) -> Result<Piece, Complaint> {
        if level == LEVELS.len() {
            return self.value();
        }
        if level == 0 && self.depth == 0 {
            // A new calculation begins.
            self.values = 0;
        }
        if level == COMPARISONS && self.next_is_word("not") {
            let mut count = 0;
            while self.take_word("not") {
                count += 1;
            }
            let mut expression = self.level(COMPARISONS)?.expression;
            for _ in 0..count {
                expression = one(code::NOT, expression);
            }
            return Ok(Piece { expression, last: Some(code::NOT) });
        }
        let mut left = self.level(level + 1)?;
        loop {
            let place = self.here();
            let instruction = match operator(self.peek(), LEVELS[level]) {
                Some(instruction) => instruction,
                None => break,
            };
            self.position += 1;
            let right = self.level(level + 1)?;
            if let Some(text) = advice(instruction, left.last, right.last) {
                return Err(complaint(place, format!("{text}. Put brackets around what you mean")));
            }
            if matches!(instruction, code::DIVIDE | code::REMAINDER) && right.expression == Expression::Number(0) {
                return Err(complaint(place, "this divides by zero"));
            }
            left = Piece { expression: two(instruction, left.expression, right.expression), last: Some(instruction) };
        }
        self.refuse_operator()?;
        Ok(left)
    }

    /// The operators of QuickBASIC that are missing here deserve an explanation.
    fn refuse_operator(&self) -> Result<(), Complaint> {
        if self.next_is_sign("/") {
            return self.wrong(
                "`/` gives fractions, and mote_basic has only whole numbers. `\\` divides and drops the fraction",
            );
        }
        if self.next_is_sign("^") {
            return self.wrong("there is no `^` here. Multiply instead");
        }
        Ok(())
    }

    /// Read a single value: a number, a variable, a call, or something in brackets.
    fn value(&mut self) -> Result<Piece, Complaint> {
        self.depth += 1;
        self.values += 1;
        if self.depth > DEEPEST || self.values > LONGEST {
            return self.wrong("this calculation is too long. Put a part of it into a variable first");
        }
        let expression = self.single_value()?;
        self.depth -= 1;
        Ok(Piece { expression, last: None })
    }

    fn single_value(&mut self) -> Result<Expression, Complaint> {
        let place = self.here();
        let expression = match self.advance() {
            Token::Number(number) => Expression::Number(*number),
            Token::Sign("(") => {
                let inner = self.expression()?;
                self.expect_sign(")")?;
                inner
            }
            Token::Sign("-") if matches!(self.peek(), Token::Smallest) => {
                self.position += 1;
                Expression::Number(i32::MIN)
            }
            Token::Sign("-") => one(code::NEGATIVE, self.value()?.expression),
            Token::Sign("+") => self.value()?.expression,
            Token::Word(word) => self.word_value(word, place)?,
            Token::Smallest => return Err(complaint(place, "2147483648 is too large. Numbers go up to 2147483647")),
            Token::Text(_) => return Err(complaint(place, "a text can only be printed or given to a device function")),
            token => return Err(complaint(place, format!("here should be a value, not {}", describe(token)))),
        };
        Ok(expression)
    }

    fn word_value(&mut self, word: &str, place: Place) -> Result<Expression, Complaint> {
        match word {
            "abs" => self.function_of_one(code::ABSOLUTE),
            "sgn" => self.function_of_one(code::SIGN),
            "not" => Err(complaint(place, "put brackets around `not` and what belongs to it")),
            _ if words::is_known(word) => Err(complaint(place, format!("here should be a value, not `{word}`"))),
            _ => match words::reason(word) {
                Some(reason) => Err(complaint(place, format!("`{word}`: {reason}"))),
                None => self.name_value(word, place),
            },
        }
    }

    /// `abs(x)` and `sgn(x)`
    fn function_of_one(&mut self, instruction: u8) -> Result<Expression, Complaint> {
        self.expect_sign("(")?;
        let value = self.expression()?;
        self.expect_sign(")")?;
        Ok(one(instruction, value))
    }
}

/// The instruction for a token, if the token is one of these operators.
fn operator(token: &Token, operators: &[(&str, u8)]) -> Option<u8> {
    let found = match token {
        Token::Sign(sign) => *sign,
        Token::Word(word) => word.as_str(),
        _ => return None,
    };
    for (name, instruction) in operators {
        if *name == found {
            return Some(*instruction);
        }
    }
    None
}

/// Where C and Rust would read a line differently, or where it looks like something else.
fn advice(operator: u8, left: Option<u8>, right: Option<u8>) -> Option<&'static str> {
    let two_comparisons = match left {
        Some(left) => is_comparison(left) && is_comparison(operator),
        None => false,
    };
    match (operator, left, right) {
        (code::DIVIDE, _, Some(code::MULTIPLY)) => {
            Some("in BASIC `*` comes before `\\`, so `a \\ b * c` is `a \\ (b * c)`")
        }
        (code::REMAINDER, _, Some(code::MULTIPLY | code::DIVIDE)) => {
            Some("in BASIC `*` and `\\` come before `mod`, so `a mod b * c` is `a mod (b * c)`")
        }
        (code::XOR, Some(code::OR), _) | (code::XOR, _, Some(code::OR)) => Some("in BASIC `or` comes before `xor`"),
        _ if two_comparisons => Some("the second comparison compares the result of the first, which is -1 or 0"),
        _ => None,
    }
}

/// The name of a device function whose value is used with `not` in a condition.
///
/// Pins and buttons give 1 and 0, and `not 1` is -2, which is not 0 and therefore true.
fn flipped_device(condition: &Expression) -> Option<&'static str> {
    match condition {
        Expression::One(code::NOT, value) => match value.as_ref() {
            Expression::Device(description, _) => Some(description.name),
            inner => flipped_device(inner),
        },
        Expression::Two(code::AND | code::OR | code::XOR, left, right) => match flipped_device(left) {
            Some(name) => Some(name),
            None => flipped_device(right),
        },
        _ => None,
    }
}
