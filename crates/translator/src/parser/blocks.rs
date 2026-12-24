//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Blocks: `if`, `for`, `do`, `while` and `select`.
//!
//! Every block becomes labels and jumps. A list remembers the blocks that are open, the innermost one
//! last, so that `next` knows its `for`.

use super::Parser;
use crate::complaint::{complaint, Complaint, Place};
use crate::lexer::{describe, Token};
use crate::tree::{two, Expression, Label, Limit, Step, Variable};
use mote_machine::instruction as code;

/// A block that is still open.
pub(super) struct Block {
    pub place: Place,
    /// The label behind the block.
    end: Label,
    kind: Kind,
}

enum Kind {
    /// `next` is where to go on if the condition is false. `one_line`: it ends with its line.
    If {
        next: Label,
        in_else: bool,
        one_line: bool,
    },
    For {
        variable: Variable,
        name: String,
        top: Label,
        turn: Turn,
    },
    /// `do` and `while`. The condition at the top is tested at the bottom, which saves a jump in each
    /// round: the loop begins with a jump down to the test.
    Loop {
        is_while: bool,
        top: Label,
        test: Option<Test>,
    },
    Select {
        value: Expression,
        stage: Stage,
    },
}

/// The end of one round of a `for` loop.
enum Turn {
    /// Add 1 and compare, which is one instruction.
    Next(Limit),
    /// Add a step, and stay in the loop while the condition is true.
    Add { step: Expression, stay: Expression },
}

struct Test {
    check: Label,
    condition: Expression,
    /// Go on while the condition is true, or while it is false.
    wanted: bool,
}

/// How far a `select` is.
enum Stage {
    Begin,
    /// Inside a `case`. The label is where the next one is tested.
    Case(Label),
    Else,
}

impl Block {
    /// The word that began it.
    pub fn word(&self) -> &'static str {
        match self.kind {
            Kind::If { .. } => "if",
            Kind::For { .. } => "for",
            Kind::Loop { is_while: true, .. } => "while",
            Kind::Loop { is_while: false, .. } => "do",
            Kind::Select { .. } => "select case",
        }
    }

    /// The word that ends it.
    pub fn closer(&self) -> &'static str {
        match self.kind {
            Kind::If { .. } => "end if",
            Kind::For { .. } => "next",
            Kind::Loop { is_while: true, .. } => "wend",
            Kind::Loop { is_while: false, .. } => "loop",
            Kind::Select { .. } => "end select",
        }
    }

    /// Whether it is an `if` that ends with its line.
    fn ends_with_line(&self) -> bool {
        matches!(self.kind, Kind::If { one_line: true, .. })
    }

    /// What is wrong if `word` comes while this block is open.
    fn refuse(&self, word: &str) -> String {
        if self.ends_with_line() {
            return format!("the `if` goes up to the end of its line, so `{word}` has to stand on the next one");
        }
        format!("before `{word}` the `{}` of line {} needs its `{}`", self.word(), self.place.line, self.closer())
    }
}

impl Parser<'_> {
    fn open(&mut self, end: Label, kind: Kind) {
        let place = self.place;
        self.draft().blocks.push(Block { place, end, kind });
    }

    /// Take the innermost block off the list. It must be the one that `closer` ends.
    fn close(&mut self, closer: &str) -> Result<Block, Complaint> {
        let place = self.place;
        match self.draft().blocks.pop() {
            Some(block) if block.closer() == closer => Ok(block),
            Some(block) => Err(complaint(place, block.refuse(closer))),
            None => Err(complaint(place, format!("there is nothing that `{closer}` could end"))),
        }
    }

    // ---- if ----

    /// Whether an `if` is open that ends with this line.
    pub(super) fn is_in_line_if(&self) -> bool {
        let draft = self.procedure.as_ref().unwrap_or(&self.main);
        draft.blocks.iter().any(Block::ends_with_line)
    }

    pub(super) fn if_statement(&mut self) -> Result<bool, Complaint> {
        let condition = self.condition()?;
        let (next, end) = (self.new_label(), self.new_label());
        self.add(Step::JumpIf(condition, false, next));
        // `if x = 1 goto 100` needs no `then`.
        if !self.next_is_word("goto") {
            self.expect_word("then")?;
        }
        let one_line = !matches!(self.peek(), Token::LineEnd);
        self.open(end, Kind::If { next, in_else: false, one_line });
        self.jump_to_number()
    }

    /// Behind `then` and `else` a number alone is a jump. Gives `false` if there was one, because then
    /// the statement is complete.
    fn jump_to_number(&mut self) -> Result<bool, Complaint> {
        match self.peek() {
            Token::Number(_) => {
                self.goto_statement()?;
                Ok(false)
            }
            _ => Ok(true),
        }
    }

    pub(super) fn elseif_statement(&mut self) -> Result<bool, Complaint> {
        self.next_branch("elseif")?;
        let condition = self.condition()?;
        self.expect_word("then")?;
        let after = self.new_label();
        self.add(Step::JumpIf(condition, false, after));
        if let Some(Block { kind: Kind::If { next, .. }, .. }) = self.draft().blocks.last_mut() {
            *next = after;
        }
        self.jump_to_number()
    }

    pub(super) fn else_statement(&mut self) -> Result<bool, Complaint> {
        // On one line, `else` belongs to the innermost `if` that has none yet.
        while let Some(Block { kind: Kind::If { in_else: true, one_line: true, .. }, end, .. }) =
            self.draft().blocks.last()
        {
            let end = *end;
            self.put_label(end);
            self.draft().blocks.pop();
        }
        let one_line = self.next_branch("else")?;
        if !one_line && self.next_is_word("if") {
            return self.wrong("write `elseif` in one word, or the block needs a second `end if`");
        }
        if let Some(Block { kind: Kind::If { in_else, .. }, .. }) = self.draft().blocks.last_mut() {
            *in_else = true;
        }
        self.jump_to_number()
    }

    /// End one branch of the innermost `if` and begin the next. Gives whether the `if` is on one line.
    fn next_branch(&mut self, word: &str) -> Result<bool, Complaint> {
        let place = self.place;
        let (next, end, one_line) = match self.draft().blocks.last() {
            Some(Block { kind: Kind::If { in_else: true, .. }, .. }) => {
                return Err(complaint(place, format!("`{word}` cannot follow `else`")));
            }
            Some(Block { kind: Kind::If { next, one_line, .. }, end, .. }) => (*next, *end, *one_line),
            Some(block) => return Err(complaint(place, block.refuse(word))),
            None => return Err(complaint(place, format!("`{word}` has no `if`"))),
        };
        if one_line && word == "elseif" {
            return Err(complaint(place, "`elseif` needs an `if` over several lines"));
        }
        self.add(Step::Jump(end));
        self.put_label(next);
        Ok(one_line)
    }

    pub(super) fn end_if(&mut self) -> Result<(), Complaint> {
        let block = self.close("end if")?;
        self.finish_if(block)
    }

    fn finish_if(&mut self, block: Block) -> Result<(), Complaint> {
        if let Kind::If { next, in_else, .. } = block.kind {
            if !in_else {
                self.put_label(next);
            }
        }
        self.put_label(block.end);
        Ok(())
    }

    /// At the end of a line all `if`s on that line end too.
    pub(super) fn end_of_line(&mut self) -> Result<(), Complaint> {
        while let Some(Block { kind: Kind::If { one_line: true, .. }, .. }) = self.draft().blocks.last() {
            let block = self.close("end if")?;
            self.finish_if(block)?;
        }
        // An `if` further down in the list means that a block within the line is still open.
        for (index, block) in self.draft().blocks.iter().enumerate() {
            if let Kind::If { one_line: true, .. } = block.kind {
                let inner = &self.draft().blocks[index + 1];
                let text = format!("the `{}` must end on the line of its `if`", inner.word());
                return Err(complaint(inner.place, text));
            }
        }
        Ok(())
    }

    // ---- for ----

    /// `for i = 1 to 8`, `for t = 100 to 0 step -10`
    pub(super) fn for_statement(&mut self) -> Result<(), Complaint> {
        let (name, place) = self.expect_name()?;
        let variable = self.variable_to_set(name, place)?;
        self.expect_sign("=")?;
        let start = self.expression()?;
        self.expect_word("to")?;
        let limit = self.expression()?;
        let step = match self.take_word("step") {
            true => self.expression()?,
            false => Expression::Number(1),
        };
        if mentions(&limit, variable) || mentions(&step, variable) {
            let text = format!(
                "the end of the loop depends on `{name}` itself, and BASICs disagree whether that is its \
                 value before or after the start. Use another variable"
            );
            return Err(complaint(place, text));
        }
        // The loop reads its variable, even if nothing else does.
        self.mark_read(variable);
        self.add(Step::Set(variable, start.clone()));

        let current = Expression::Variable(variable);
        let (stay, turn) = match step {
            Expression::Number(1) => {
                let limit = match limit {
                    // The end fits into the instruction, or it gets a variable of its own.
                    Expression::Number(number) if i8::try_from(number).is_ok() => Limit::Number(number as i8),
                    limit => Limit::Variable(self.hidden(format!("end of {name}"), limit)),
                };
                let end = match limit {
                    Limit::Number(number) => Expression::Number(i32::from(number)),
                    Limit::Variable(end) => Expression::Variable(end),
                };
                (two(code::LESS_OR_EQUAL, current, end), Turn::Next(limit))
            }
            Expression::Number(0) => return Err(complaint(place, "a loop with `step 0` never ends")),
            Expression::Number(number) => {
                let limit = self.fixed(format!("end of {name}"), limit);
                let comparison = if number > 0 { code::LESS_OR_EQUAL } else { code::GREATER_OR_EQUAL };
                let stay = two(comparison, current, limit);
                (stay.clone(), Turn::Add { step: Expression::Number(number), stay })
            }
            step => {
                // Which way the loop runs is known only when it starts.
                let limit = self.fixed(format!("end of {name}"), limit);
                let step = self.fixed(format!("step of {name}"), step);
                let zero = Expression::Number(0);
                let up = two(
                    code::AND,
                    two(code::GREATER_OR_EQUAL, step.clone(), zero.clone()),
                    two(code::LESS_OR_EQUAL, current.clone(), limit.clone()),
                );
                let down =
                    two(code::AND, two(code::LESS, step.clone(), zero), two(code::GREATER_OR_EQUAL, current, limit));
                let stay = two(code::OR, up, down);
                (stay.clone(), Turn::Add { step, stay })
            }
        };
        let (top, end) = (self.new_label(), self.new_label());
        // Put the start into the condition: with fixed numbers the answer is known already.
        match with_value(&stay, variable, &start) {
            Expression::Number(0) => self.add(Step::Jump(end)),
            Expression::Number(_) => {}
            _ => self.add(Step::JumpIf(stay, false, end)),
        }
        self.put_label(top);
        self.open(end, Kind::For { variable, name: String::from(name), top, turn });
        Ok(())
    }

    /// A value that must not change while the loop runs: a fixed number, or a variable of its own.
    fn fixed(&mut self, name: String, value: Expression) -> Expression {
        match value {
            Expression::Number(_) => value,
            value => Expression::Variable(self.hidden(name, value)),
        }
    }

    /// `next`, `next i`, or `next j, i` for two loops at once
    pub(super) fn next_statement(&mut self) -> Result<(), Complaint> {
        loop {
            let wanted = match self.at_end() {
                true => None,
                false => Some(self.expect_name()?),
            };
            let block = self.close("next")?;
            let (variable, name, top, turn) = match block.kind {
                Kind::For { variable, name, top, turn } => (variable, name, top, turn),
                _ => return Ok(()),
            };
            if let Some((wanted, place)) = wanted {
                if wanted != name {
                    let text = format!("the innermost loop is `for {name}` in line {}", block.place.line);
                    return Err(complaint(place, text));
                }
            }
            match turn {
                Turn::Next(limit) => self.add(Step::Next(variable, limit, top)),
                Turn::Add { step, stay } => {
                    self.add(Step::Set(variable, two(code::ADD, Expression::Variable(variable), step)));
                    self.add(Step::JumpIf(stay, true, top));
                }
            }
            self.put_label(block.end);
            if wanted.is_none() || !self.take_sign(",") {
                return Ok(());
            }
        }
    }

    // ---- do and while ----

    pub(super) fn do_statement(&mut self) -> Result<(), Complaint> {
        let condition = self.loop_condition()?;
        self.begin_loop(false, condition);
        Ok(())
    }

    pub(super) fn while_statement(&mut self) -> Result<(), Complaint> {
        let condition = self.condition()?;
        self.begin_loop(true, Some((condition, true)));
        Ok(())
    }

    /// `while x < 5` or `until x = 5` behind `do` or `loop`. The second value says which answer keeps
    /// the loop going.
    fn loop_condition(&mut self) -> Result<Option<(Expression, bool)>, Complaint> {
        if self.take_word("while") {
            return Ok(Some((self.condition()?, true)));
        }
        if self.take_word("until") {
            return Ok(Some((self.condition()?, false)));
        }
        Ok(None)
    }

    fn begin_loop(&mut self, is_while: bool, condition: Option<(Expression, bool)>) {
        let (top, end) = (self.new_label(), self.new_label());
        let test = match condition {
            Some((condition, wanted)) => {
                let check = self.new_label();
                self.add(Step::Jump(check));
                Some(Test { check, condition, wanted })
            }
            None => None,
        };
        self.put_label(top);
        self.open(end, Kind::Loop { is_while, top, test });
    }

    pub(super) fn loop_statement(&mut self) -> Result<(), Complaint> {
        let condition = self.loop_condition()?;
        self.end_loop("loop", condition)
    }

    pub(super) fn wend_statement(&mut self) -> Result<(), Complaint> {
        self.end_loop("wend", None)
    }

    fn end_loop(&mut self, closer: &str, bottom: Option<(Expression, bool)>) -> Result<(), Complaint> {
        let block = self.close(closer)?;
        let (top, test) = match block.kind {
            Kind::Loop { top, test, .. } => (top, test),
            _ => return Ok(()),
        };
        match (test, bottom) {
            (Some(_), Some(_)) => {
                return Err(complaint(
                    self.place,
                    "the condition stands behind `do` or behind `loop`, not behind both",
                ));
            }
            (Some(test), None) => {
                self.put_label(test.check);
                self.add(Step::JumpIf(test.condition, test.wanted, top));
            }
            (None, Some((condition, wanted))) => self.add(Step::JumpIf(condition, wanted, top)),
            (None, None) => self.add(Step::Jump(top)),
        }
        self.put_label(block.end);
        Ok(())
    }

    /// `exit do`, `exit for`, `exit sub`, ...
    pub(super) fn exit_statement(&mut self) -> Result<(), Complaint> {
        let place = self.place;
        let word = match self.advance() {
            Token::Word(word) => word.as_str(),
            token => return Err(complaint(place, format!("`exit` cannot go with {}", describe(token)))),
        };
        match word {
            "sub" | "function" => return self.exit_procedure(word),
            "do" | "for" | "while" => {}
            _ => return Err(complaint(place, format!("`exit` cannot go with `{word}`"))),
        }
        // `rev` walks backwards: the innermost block comes first.
        let mut end = None;
        for block in self.draft().blocks.iter().rev() {
            if block.word() == word {
                end = Some(block.end);
                break;
            }
        }
        match end {
            Some(end) => {
                self.add(Step::Jump(end));
                Ok(())
            }
            None => Err(complaint(place, format!("this `exit {word}` is not inside a `{word}`"))),
        }
    }

    // ---- select ----

    pub(super) fn select_statement(&mut self) -> Result<(), Complaint> {
        self.expect_word("case")?;
        // A variable is compared where it is. Anything else is worked out once and kept.
        let value = match self.expression()? {
            Expression::Variable(variable) => Expression::Variable(variable),
            value => Expression::Variable(self.hidden(String::from("selected value"), value)),
        };
        let end = self.new_label();
        self.open(end, Kind::Select { value, stage: Stage::Begin });
        Ok(())
    }

    /// Between `select case` and the first `case` nothing can happen.
    pub(super) fn check_select(&mut self, word: &str) -> Result<(), Complaint> {
        if word == "case" || word == "end" {
            return Ok(());
        }
        let place = self.place;
        match self.draft().blocks.last() {
            Some(Block { kind: Kind::Select { stage: Stage::Begin, .. }, .. }) => {
                Err(complaint(place, "behind `select case` the first `case` has to come"))
            }
            _ => Ok(()),
        }
    }

    /// `case 1, 5 to 9, is > 20` or `case else`
    pub(super) fn case_statement(&mut self) -> Result<(), Complaint> {
        let place = self.place;
        let (value, end, previous) = match self.draft().blocks.last() {
            Some(Block { kind: Kind::Select { value, stage }, end, .. }) => {
                let previous = match stage {
                    Stage::Begin => None,
                    Stage::Case(next) => Some(*next),
                    Stage::Else => return Err(complaint(place, "`case else` must be the last one")),
                };
                (value.clone(), *end, previous)
            }
            _ => return Err(complaint(place, "`case` has no `select case`")),
        };
        if let Some(next) = previous {
            self.add(Step::Jump(end));
            self.put_label(next);
        }
        let stage = match self.take_word("else") {
            true => Stage::Else,
            false => Stage::Case(self.case_tests(&value)?),
        };
        if let Some(Block { kind: Kind::Select { stage: current, .. }, .. }) = self.draft().blocks.last_mut() {
            *current = stage;
        }
        Ok(())
    }

    /// Test the values behind `case`. Gives the label for the case that none of them fits.
    fn case_tests(&mut self, value: &Expression) -> Result<Label, Complaint> {
        let (body, next) = (self.new_label(), self.new_label());
        loop {
            let test = self.case_test(value)?;
            if self.take_sign(",") {
                self.add(Step::JumpIf(test, true, body));
            } else {
                self.add(Step::JumpIf(test, false, next));
                self.put_label(body);
                return Ok(next);
            }
        }
    }

    fn case_test(&mut self, value: &Expression) -> Result<Expression, Complaint> {
        let place = self.here();
        let test = if self.take_word("is") {
            let comparison = match self.advance() {
                Token::Sign("=") => code::EQUAL,
                Token::Sign("<>") => code::NOT_EQUAL,
                Token::Sign("<") => code::LESS,
                Token::Sign("<=") => code::LESS_OR_EQUAL,
                Token::Sign(">") => code::GREATER,
                Token::Sign(">=") => code::GREATER_OR_EQUAL,
                _ => return Err(complaint(place, "behind `is` a comparison has to come, such as `is > 5`")),
            };
            two(comparison, value.clone(), self.expression()?)
        } else {
            let first = self.expression()?;
            match self.take_word("to") {
                true => two(
                    code::AND,
                    two(code::GREATER_OR_EQUAL, value.clone(), first),
                    two(code::LESS_OR_EQUAL, value.clone(), self.expression()?),
                ),
                false => two(code::EQUAL, value.clone(), first),
            }
        };
        // A function could change the variable while the cases are still being tested.
        if calls_procedure(&test) {
            return Err(complaint(
                place,
                "behind `case` the program's own functions cannot be called. Put the value in a variable first",
            ));
        }
        Ok(test)
    }

    pub(super) fn end_select(&mut self) -> Result<(), Complaint> {
        let block = self.close("end select")?;
        match block.kind {
            Kind::Select { stage: Stage::Case(next), .. } => self.put_label(next),
            Kind::Select { stage: Stage::Begin, .. } => {
                return Err(complaint(block.place, "this `select case` has no `case`"));
            }
            _ => {}
        }
        self.put_label(block.end);
        Ok(())
    }
}

/// Whether a calculation uses a variable.
fn mentions(expression: &Expression, variable: Variable) -> bool {
    match expression {
        Expression::Variable(found) => *found == variable,
        Expression::Element(_, index) => mentions(index, variable),
        Expression::Call(_, arguments) | Expression::Device(_, arguments) => {
            arguments.iter().any(|argument| mentions(argument, variable))
        }
        Expression::One(_, value) => mentions(value, variable),
        Expression::Two(_, left, right) => mentions(left, variable) || mentions(right, variable),
        Expression::Number(_) | Expression::Text(_) | Expression::Read => false,
    }
}

/// Whether a calculation calls a function of the program.
fn calls_procedure(expression: &Expression) -> bool {
    match expression {
        Expression::Call(..) => true,
        Expression::Element(_, index) => calls_procedure(index),
        Expression::Device(_, arguments) => arguments.iter().any(calls_procedure),
        Expression::One(_, value) => calls_procedure(value),
        Expression::Two(_, left, right) => calls_procedure(left) || calls_procedure(right),
        _ => false,
    }
}

/// A comparison with the variable replaced by a fixed number, if it is one.
fn with_value(condition: &Expression, variable: Variable, value: &Expression) -> Expression {
    match (condition, value) {
        (Expression::Two(instruction, left, right), Expression::Number(_)) => {
            if **left == Expression::Variable(variable) {
                return two(*instruction, value.clone(), right.as_ref().clone());
            }
            condition.clone()
        }
        _ => condition.clone(),
    }
}
