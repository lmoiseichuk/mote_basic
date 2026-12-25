//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Names: variables, arrays, constants, procedures and device functions.

use super::{Draft, Parser};
use crate::complaint::{complaint, Complaint, Place};
use crate::lexer::{describe, Token};
use crate::tree::{two, Expression, Part, Step, Variable};
use crate::words;
use mote_machine::function::{by_name, Argument, Description, FILE_NAME};
use mote_machine::instruction as code;

/// What a name stands for.
#[derive(Clone, Copy)]
pub(super) enum Meaning {
    Constant(i32),
    Variable(Variable),
    /// An argument of the procedure. It can be read and not be changed.
    Parameter(Variable),
    /// The array's number and its lowest index.
    Array(usize, i32),
}

pub(super) struct Name {
    meaning: Meaning,
    /// Whether procedures see it.
    shared: bool,
    place: Place,
}

/// The first line of a procedure.
pub(super) struct Procedure {
    pub name: String,
    pub parameters: Vec<String>,
    pub gives_value: bool,
    pub keeps_all: bool,
    pub place: Place,
    /// Where its `declare` stands.
    pub declared: Option<Place>,
}

impl Procedure {
    pub fn word(&self) -> &'static str {
        match self.gives_value {
            true => "function",
            false => "sub",
        }
    }
}

/// A variable and what the program does with it, to find misspelt names.
pub(super) struct Usage {
    pub name: String,
    pub place: Place,
    kind: Kind,
    read: bool,
    set: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Ordinary,
    /// The value that a function gives.
    Result,
    /// An argument, or a variable that the translator made for itself.
    Hidden,
    /// It has the name of a variable of the main program, but is another one.
    Namesake,
}

impl Usage {
    /// A warning, if the variable looks like a mistake.
    pub fn problem(&self) -> Option<String> {
        let name = &self.name;
        match (self.kind, self.read, self.set) {
            (Kind::Hidden, _, _) => None,
            (Kind::Result, _, false) => Some(format!("the function `{name}` never gets a value, so it gives 0")),
            (Kind::Result, _, true) => None,
            (Kind::Namesake, true, false) => Some(format!(
                "`{name}` belongs to this procedure alone and never gets a value. To use the one of the main \
                 program, write `dim shared {name}` at the top"
            )),
            (_, true, false) => Some(format!("`{name}` never gets a value, so it is always 0")),
            (_, false, true) => Some(format!("nothing uses the value of `{name}`")),
            _ => None,
        }
    }
}

/// What gets a value: a variable, or an element of an array.
pub(super) enum Target {
    Variable(Variable),
    Element(usize, Expression),
}

impl<'a> Parser<'a> {
    // ---- Finding and making names ----

    /// The next token has to be a name.
    pub(super) fn expect_name(&mut self) -> Result<(&'a str, Place), Complaint> {
        let place = self.here();
        let name = match self.advance() {
            Token::Word(name) => name.as_str(),
            token => return Err(complaint(place, format!("here should be a name, not {}", describe(token)))),
        };
        if words::is_known(name) {
            return Err(complaint(place, format!("`{name}` is a word of BASIC and cannot be a name")));
        }
        match words::reason(name) {
            Some(reason) => Err(complaint(place, format!("`{name}`: {reason}"))),
            None => Ok((name, place)),
        }
    }

    pub(super) fn procedure_number(&self, name: &str) -> Option<usize> {
        self.procedures.iter().position(|procedure| procedure.name == name)
    }

    /// What a name means at this place. Inside a procedure its own names come first, then the shared
    /// ones of the main program.
    fn meaning(&self, name: &str) -> Option<Meaning> {
        if let Some(draft) = &self.procedure {
            if let Some(found) = draft.names.get(name) {
                return Some(found.meaning);
            }
        }
        match self.main.names.get(name) {
            Some(found) if found.shared || self.procedure.is_none() => Some(found.meaning),
            _ => None,
        }
    }

    /// Give a name a meaning in the part of the program that is being read.
    fn define(&mut self, name: &str, place: Place, meaning: Meaning, shared: bool) -> Result<(), Complaint> {
        if by_name(name).is_some() {
            return Err(complaint(place, format!("`{name}` is a device function already")));
        }
        if let Some(number) = self.procedure_number(name) {
            let word = self.procedures[number].word();
            return Err(complaint(place, format!("`{name}` is a {word} already")));
        }
        if let Some(first) = self.draft().names.get(name) {
            let text = format!("`{name}` is in use since line {} already", first.place.line);
            return Err(complaint(place, text));
        }
        // A procedure may use the name of a variable again, but not that of a constant.
        if let Some(Name { meaning: Meaning::Constant(_), place: first, .. }) = self.main.names.get(name) {
            return Err(complaint(place, format!("`{name}` is a constant since line {}", first.line)));
        }
        let entry = Name { meaning, shared, place };
        self.draft().names.insert(String::from(name), entry);
        Ok(())
    }

    /// Make a variable. In the main program, and if it is `static`, it lives as long as the program.
    fn new_variable(&mut self, name: String, place: Place, kind: Kind, keeps: bool) -> Variable {
        let usage = Usage { name, place, kind, read: false, set: false };
        match &mut self.procedure {
            Some(draft) if !keeps => {
                draft.own.push(usage);
                Variable::Own(draft.own.len() - 1)
            }
            _ => {
                self.variables.push(usage);
                Variable::Program(self.variables.len() - 1)
            }
        }
    }

    /// Make a variable that the program has no name for, and give it a value.
    pub(super) fn hidden(&mut self, name: String, value: Expression) -> Variable {
        let place = self.place;
        let variable = self.new_variable(name, place, Kind::Hidden, false);
        self.add(Step::Set(variable, value));
        variable
    }

    fn usage(&mut self, variable: Variable) -> Option<&mut Usage> {
        match variable {
            Variable::Program(number) => self.variables.get_mut(number),
            Variable::Own(number) => self.draft().own.get_mut(number),
        }
    }

    pub(super) fn mark_read(&mut self, variable: Variable) {
        if let Some(usage) = self.usage(variable) {
            usage.read = true;
        }
    }

    /// The variable with this name. As in every BASIC, using a name is enough to make a variable.
    fn variable(&mut self, name: &str, place: Place) -> Result<Variable, Complaint> {
        match self.meaning(name) {
            Some(Meaning::Variable(variable)) | Some(Meaning::Parameter(variable)) => return Ok(variable),
            Some(Meaning::Constant(_)) => {
                return Err(complaint(place, format!("`{name}` is a constant and cannot be changed")))
            }
            Some(Meaning::Array(..)) => {
                return Err(complaint(place, format!("`{name}` is an array and needs an index: `{name}(0)`")))
            }
            None => {}
        }
        let namesake = self.procedure.is_some() && self.main.names.contains_key(name);
        let kind = if namesake { Kind::Namesake } else { Kind::Ordinary };
        let keeps = self.draft().keeps_all;
        let variable = self.new_variable(String::from(name), place, kind, keeps);
        self.define(name, place, Meaning::Variable(variable), false)?;
        Ok(variable)
    }

    /// The variable with this name, which is about to get a value.
    pub(super) fn variable_to_set(&mut self, name: &str, place: Place) -> Result<Variable, Complaint> {
        if let Some(Meaning::Parameter(_)) = self.meaning(name) {
            let text = format!(
                "`{name}` is a parameter. In QuickBASIC this would also change the variable of the caller, so \
                 copy it into another variable first"
            );
            return Err(complaint(place, text));
        }
        // Inside a function its own name is the value it will give.
        let variable = match self.own_result(name) {
            Some(variable) => variable,
            None => self.variable(name, place)?,
        };
        if let Some(usage) = self.usage(variable) {
            usage.set = true;
        }
        Ok(variable)
    }

    /// The variable for the value of the function that is being read, if this is its name.
    fn own_result(&self, name: &str) -> Option<Variable> {
        let procedure = &self.procedures[self.procedure.as_ref()?.procedure?];
        if procedure.gives_value && procedure.name == name {
            return Some(Variable::Own(procedure.parameters.len()));
        }
        None
    }

    // ---- Setting values ----

    /// The name of a variable, or of an array with an index.
    pub(super) fn target_name(&mut self, name: &str, place: Place) -> Result<Target, Complaint> {
        match self.meaning(name) {
            Some(Meaning::Array(number, lowest)) => {
                let index = self.index(name, number, lowest)?;
                Ok(Target::Element(number, index))
            }
            _ => Ok(Target::Variable(self.variable_to_set(name, place)?)),
        }
    }

    pub(super) fn set(&mut self, target: Target, value: Expression) {
        match target {
            Target::Variable(variable) => self.add(Step::Set(variable, value)),
            Target::Element(array, index) => self.add(Step::SetElement(array, index, value)),
        }
    }

    pub(super) fn let_statement(&mut self) -> Result<(), Complaint> {
        let (name, place) = self.expect_name()?;
        self.assignment(name, place)
    }

    fn assignment(&mut self, name: &str, place: Place) -> Result<(), Complaint> {
        let target = self.target_name(name, place)?;
        self.expect_sign("=")?;
        let value = self.right_side()?;
        self.set(target, value);
        Ok(())
    }

    /// The index of an array in brackets, counted from 0.
    fn index(&mut self, name: &str, array: usize, lowest: i32) -> Result<Expression, Complaint> {
        let place = self.here();
        if !self.take_sign("(") {
            return Err(complaint(place, format!("`{name}` is an array and needs an index: `{name}(0)`")));
        }
        let index = self.expression()?;
        if self.next_is_sign(",") {
            return self.wrong("an array has one index here");
        }
        self.expect_sign(")")?;
        if let Expression::Number(index) = index {
            let count = self.arrays[array] as i64;
            let position = i64::from(index) - i64::from(lowest);
            if position < 0 || position >= count {
                let highest = i64::from(lowest) + count - 1;
                return Err(complaint(place, format!("`{name}` goes from {lowest} to {highest}")));
            }
        }
        match lowest {
            0 => Ok(index),
            _ => Ok(two(code::SUBTRACT, index, Expression::Number(lowest))),
        }
    }

    // ---- dim, const, static ----

    pub(super) fn dim_statement(&mut self) -> Result<(), Complaint> {
        let shared = self.take_word("shared");
        if shared && self.procedure.is_some() {
            return Err(complaint(self.place, "`dim shared` stands in the main program, above the procedures"));
        }
        self.declare_variables(shared, false)
    }

    pub(super) fn static_statement(&mut self) -> Result<(), Complaint> {
        if self.procedure.is_none() {
            return Err(complaint(
                self.place,
                "`static` works only in procedures. All other variables keep their value anyway",
            ));
        }
        self.declare_variables(false, true)
    }

    /// The list behind `dim` and `static`: `total, history(63), marks(-2 to 2) as long`
    fn declare_variables(&mut self, shared: bool, keeps: bool) -> Result<(), Complaint> {
        // `dim as long a, b` is FreeBASIC's way to say it once for all.
        let for_all = self.next_is_word("as");
        self.as_long()?;
        loop {
            let (name, place) = self.expect_name()?;
            if self.take_sign("(") {
                if self.procedure.is_some() && !keeps {
                    let text =
                        "an array in a procedure has to be `static`, or stand in the main program as `dim shared`";
                    return Err(complaint(place, text));
                }
                let (lowest, count) = self.bounds(name)?;
                self.arrays.push(count);
                let array = Meaning::Array(self.arrays.len() - 1, lowest);
                self.define(name, place, array, shared)?;
            } else {
                let keeps = keeps || self.draft().keeps_all;
                let variable = self.new_variable(String::from(name), place, Kind::Ordinary, keeps);
                self.define(name, place, Meaning::Variable(variable), shared)?;
            }
            if !for_all {
                self.as_long()?;
            }
            if !self.take_sign(",") {
                return Ok(());
            }
        }
    }

    /// `63)` or `-2 to 2)`. Gives the lowest index and the number of elements.
    fn bounds(&mut self, name: &str) -> Result<(i32, usize), Complaint> {
        let place = self.here();
        if self.next_is_sign(")") {
            return Err(complaint(place, format!("how many elements does `{name}` have?")));
        }
        let first = self.constant()?;
        let (lowest, highest) = match self.take_word("to") {
            true => (first, self.constant()?),
            false => (0, first),
        };
        if self.next_is_sign(",") {
            return self.wrong("an array has one index here");
        }
        self.expect_sign(")")?;
        let count = i64::from(highest) - i64::from(lowest) + 1;
        // `try_from` fails if the number does not fit into the other type.
        match u16::try_from(count) {
            Ok(count) if count > 0 => Ok((lowest, usize::from(count))),
            _ => Err(complaint(place, format!("`{name}` cannot go from {lowest} to {highest}"))),
        }
    }

    fn as_long(&mut self) -> Result<(), Complaint> {
        if !self.take_word("as") || self.take_word("long") {
            return Ok(());
        }
        self.wrong("every variable here is a whole number of 32 bits, `as long`")
    }

    /// A calculation with nothing but fixed numbers in it.
    fn constant(&mut self) -> Result<i32, Complaint> {
        let place = self.here();
        match self.expression()? {
            Expression::Number(number) => Ok(number),
            _ => Err(complaint(place, "here should be a fixed number")),
        }
    }

    /// `const probe = 2, day = 24 * 60 * 60`
    pub(super) fn const_statement(&mut self) -> Result<(), Complaint> {
        loop {
            let (name, place) = self.expect_name()?;
            self.as_long()?;
            self.expect_sign("=")?;
            let value = self.constant()?;
            let shared = self.procedure.is_none();
            self.define(name, place, Meaning::Constant(value), shared)?;
            if !self.take_sign(",") {
                return Ok(());
            }
        }
    }

    /// `deflng a-z` says what is true here anyway.
    pub(super) fn deflng_statement(&mut self) -> Result<(), Complaint> {
        if self.take_word("a") && self.take_sign("-") && self.take_word("z") {
            return Ok(());
        }
        Err(complaint(self.place, "the only form here is `deflng a-z`: every variable is `long`"))
    }

    // ---- Procedures ----

    /// Collect the first lines of all procedures before anything else is read.
    pub(super) fn find_procedures(&mut self) -> Result<(), Complaint> {
        let mut line_begins = true;
        for (index, lexeme) in self.source.lexemes.iter().enumerate() {
            if line_begins {
                if let Token::Word(word) = &lexeme.token {
                    if word == "sub" || word == "function" {
                        self.position = index + 1;
                        self.place = lexeme.place;
                        let procedure = self.header(word)?;
                        self.check_procedure_name(&procedure)?;
                        self.procedures.push(procedure);
                        self.parts.push(None);
                    }
                }
            }
            line_begins = lexeme.token == Token::LineEnd;
        }
        self.position = 0;
        Ok(())
    }

    fn check_procedure_name(&self, procedure: &Procedure) -> Result<(), Complaint> {
        let name = &procedure.name;
        if by_name(name).is_some() {
            return Err(complaint(procedure.place, format!("`{name}` is a device function already")));
        }
        match self.procedure_number(name) {
            Some(number) => {
                let line = self.procedures[number].place.line;
                Err(complaint(procedure.place, format!("`{name}` is defined in line {line} already")))
            }
            None => Ok(()),
        }
    }

    /// `twice (x) static` behind `sub` or `function`
    fn header(&mut self, word: &str) -> Result<Procedure, Complaint> {
        let place = self.place;
        let (name, _) = self.expect_name()?;
        let parameters = self.parameters()?;
        let gives_value = word == "function";
        if gives_value {
            // `function twice (x) as long`, as FreeBASIC has it.
            self.as_long()?;
        }
        let keeps_all = self.take_word("static");
        Ok(Procedure { name: String::from(name), parameters, gives_value, keeps_all, place, declared: None })
    }

    /// `(x, y as long)`, or nothing at all
    fn parameters(&mut self) -> Result<Vec<String>, Complaint> {
        let mut parameters = Vec::new();
        if !self.take_sign("(") || self.take_sign(")") {
            return Ok(parameters);
        }
        loop {
            let (name, _) = self.expect_name()?;
            if self.next_is_sign("(") {
                return self.wrong("an array cannot be given to a procedure. Make it `dim shared`");
            }
            self.as_long()?;
            parameters.push(String::from(name));
            if !self.take_sign(",") {
                self.expect_sign(")")?;
                return Ok(parameters);
            }
        }
    }

    /// The first line of a procedure: from here on, everything belongs to it.
    pub(super) fn procedure_statement(&mut self, word: &str) -> Result<(), Complaint> {
        let place = self.place;
        if let Some(number) = self.draft().procedure {
            let outer = &self.procedures[number];
            let (word, line) = (outer.word(), outer.place.line);
            return Err(complaint(place, format!("the `{word}` of line {line} needs its `end {word}` first")));
        }
        self.check_draft_blocks()?;
        let header = self.header(word)?;
        let number = match self.procedure_number(&header.name) {
            Some(number) => number,
            None => return Err(complaint(place, format!("`{word}` has to begin its line"))),
        };
        self.procedure = Some(Draft { procedure: Some(number), keeps_all: header.keeps_all, ..Draft::default() });
        for parameter in header.parameters {
            let variable = self.new_variable(parameter.clone(), place, Kind::Hidden, false);
            self.define(&parameter, place, Meaning::Parameter(variable), false)?;
        }
        if header.gives_value {
            // Its place is right behind the parameters, see `own_result`.
            self.new_variable(header.name, place, Kind::Result, false);
        }
        Ok(())
    }

    fn check_draft_blocks(&self) -> Result<(), Complaint> {
        match self.main.blocks.last() {
            Some(block) => {
                let text =
                    format!("the `{}` of line {} needs its `{}` first", block.word(), block.place.line, block.closer());
                Err(complaint(self.place, text))
            }
            None => Ok(()),
        }
    }

    /// Check that `word` fits the procedure that is being read. Gives the procedure's number.
    fn current_procedure(&self, before: &str, word: &str) -> Result<usize, Complaint> {
        let number = match &self.procedure {
            Some(draft) => draft.procedure,
            None => None,
        };
        match number {
            Some(number) if self.procedures[number].word() == word => Ok(number),
            _ => Err(complaint(self.place, format!("this `{before} {word}` is not inside a `{word}`"))),
        }
    }

    pub(super) fn exit_procedure(&mut self, word: &str) -> Result<(), Complaint> {
        let number = self.current_procedure("exit", word)?;
        self.leave(number);
        Ok(())
    }

    /// Leave the procedure. A function takes its value along.
    fn leave(&mut self, number: usize) {
        let procedure = &self.procedures[number];
        if !procedure.gives_value {
            self.add(Step::Leave(None));
            return;
        }
        let result = Variable::Own(procedure.parameters.len());
        // Often the value was set in the step before. Then it need not be stored at all.
        let (place, value) = match self.draft().steps.pop() {
            Some((place, Step::Set(variable, value))) if variable == result => (place, value),
            Some(other) => {
                self.draft().steps.push(other);
                (self.place, Expression::Variable(result))
            }
            None => (self.place, Expression::Variable(result)),
        };
        self.draft().steps.push((place, Step::Leave(Some(value))));
    }

    pub(super) fn end_procedure(&mut self, word: &str) -> Result<(), Complaint> {
        let number = self.current_procedure("end", word)?;
        self.leave(number);
        self.warn_about_labels();
        // `take` moves the draft out and leaves `None` behind: from here on the main program goes on.
        let draft = match self.procedure.take() {
            Some(draft) => draft,
            None => return Ok(()),
        };
        self.check_draft(&draft)?;
        for usage in &draft.own {
            if let Some(text) = usage.problem() {
                self.warnings.push(complaint(usage.place, text));
            }
        }
        let procedure = &self.procedures[number];
        self.parts[number] = Some(Part {
            name: procedure.name.clone(),
            arguments: procedure.parameters.len(),
            gives_value: procedure.gives_value,
            own: draft.own.into_iter().map(|usage| usage.name).collect(),
            steps: draft.steps,
        });
        Ok(())
    }

    /// `declare sub show (value)`. QuickBASIC needs this line before a procedure is used, this
    /// translator does not. It only checks that the line is true and stands there once.
    pub(super) fn declare_statement(&mut self) -> Result<(), Complaint> {
        let place = self.place;
        let gives_value = self.take_word("function");
        if !gives_value {
            self.expect_word("sub")?;
        }
        let (name, _) = self.expect_name()?;
        let count = self.parameters()?.len();
        if gives_value {
            self.as_long()?;
        }
        if by_name(name).is_some() {
            return Err(complaint(place, format!("`{name}` is a device function and needs no `declare`")));
        }
        let procedure = match self.procedure_number(name) {
            Some(number) => &mut self.procedures[number],
            None => return Err(complaint(place, format!("`{name}` is declared here, but it exists nowhere"))),
        };
        if (procedure.parameters.len(), procedure.gives_value) != (count, gives_value) {
            let arguments = vec![Argument::Number; procedure.parameters.len()];
            let real = shape(&arguments, procedure.gives_value);
            return Err(complaint(place, format!("`{name}` is different: {real}")));
        }
        if let Some(first) = procedure.declared {
            return Err(complaint(place, format!("`{name}` is declared in line {} already", first.line)));
        }
        procedure.declared = Some(place);
        Ok(())
    }

    // ---- Calls ----

    /// A statement that begins with a name: it sets a variable or calls something.
    pub(super) fn name_statement(&mut self, name: &str) -> Result<(), Complaint> {
        let place = self.place;
        if name == "shared" {
            let text = "a variable is shared where it is made, in the main program: `dim shared x`";
            return Err(complaint(place, text));
        }
        if words::is_known(name) {
            return Err(complaint(place, format!("a statement does not begin with `{name}`")));
        }
        if let Some(reason) = words::reason(name) {
            return Err(complaint(place, format!("`{name}`: {reason}")));
        }
        if self.next_is_sign("=") || matches!(self.meaning(name), Some(Meaning::Array(..))) {
            if by_name(name).is_some() {
                return Err(complaint(place, format!("`{name}` is a device function. It cannot be set")));
            }
            return self.assignment(name, place);
        }
        self.call(name, place)
    }

    pub(super) fn call_statement(&mut self) -> Result<(), Complaint> {
        let (name, place) = self.expect_name()?;
        self.call(name, place)
    }

    /// Call something that gives no value.
    fn call(&mut self, name: &str, place: Place) -> Result<(), Complaint> {
        let in_brackets = self.brackets_hold_all();
        let useless = |name: &str| complaint(place, format!("`{name}` gives a value, and nothing happens with it"));
        if let Some(number) = self.procedure_number(name) {
            if self.procedures[number].gives_value {
                return Err(useless(name));
            }
            let wanted = vec![Argument::Number; self.procedures[number].parameters.len()];
            let arguments = self.arguments(name, place, &wanted, in_brackets)?;
            self.add(Step::Call(number, arguments));
            return Ok(());
        }
        match by_name(name) {
            Some(description) if description.gives_value => Err(useless(name)),
            Some(description) => {
                let arguments = self.arguments(name, place, description.arguments, in_brackets)?;
                self.add(Step::Device(description, arguments));
                Ok(())
            }
            None => Err(complaint(place, unknown(name))),
        }
    }

    /// Whether the brackets that begin here go around all arguments: `show(1, 2)`, but not
    /// `show (1), 2`.
    fn brackets_hold_all(&self) -> bool {
        if !self.next_is_sign("(") {
            return false;
        }
        let mut depth = 0;
        let mut distance = 0;
        loop {
            match self.peek_at(distance) {
                Token::Sign("(") => depth += 1,
                Token::Sign(")") => depth -= 1,
                // The last bracket is missing, and then the complaint is about the end of the line.
                Token::LineEnd => return true,
                _ => {}
            }
            distance += 1;
            if depth == 0 {
                break;
            }
        }
        match self.peek_at(distance) {
            Token::LineEnd | Token::Sign(":") => true,
            Token::Word(word) => word == "else",
            _ => false,
        }
    }

    /// Read the arguments of a call and check them.
    fn arguments(
        &mut self,
        name: &str,
        place: Place,
        wanted: &[Argument],
        in_brackets: bool,
    ) -> Result<Vec<Expression>, Complaint> {
        let mut arguments = Vec::new();
        if in_brackets {
            self.expect_sign("(")?;
        }
        let empty = if in_brackets { self.next_is_sign(")") } else { self.at_end() };
        if !empty {
            loop {
                let argument = self.argument(name, wanted.get(arguments.len()))?;
                arguments.push(argument);
                if !self.take_sign(",") {
                    break;
                }
            }
        }
        if in_brackets {
            self.expect_sign(")")?;
        }
        if arguments.len() != wanted.len() {
            return Err(complaint(place, format!("`{name}` takes {}", list(wanted))));
        }
        Ok(arguments)
    }

    /// One argument. `wanted` is `None` if the call has more of them than it should.
    fn argument(&mut self, name: &str, wanted: Option<&Argument>) -> Result<Expression, Complaint> {
        match (wanted, self.peek()) {
            (Some(Argument::Text), Token::Text(text)) => {
                self.position += 1;
                Ok(Expression::Text(text.clone()))
            }
            (Some(Argument::File), _) => self.file_name(name),
            (Some(Argument::Name), Token::Text(text)) => {
                let number = self.radio_number(name, text)?;
                self.position += 1;
                Ok(Expression::Number(number))
            }
            (Some(Argument::Name), token) => {
                self.wrong(format!("`{name}` needs a name in quotes here, not {}", describe(token)))
            }
            (Some(Argument::Text), token) => {
                self.wrong(format!("`{name}` needs a text in quotes here, not {}", describe(token)))
            }
            _ => self.expression(),
        }
    }

    /// The name of a file, in quotes.
    pub(super) fn file_name(&mut self, function: &str) -> Result<Expression, Complaint> {
        match self.peek() {
            Token::Text(text) if (1..=FILE_NAME).contains(&text.len()) => {
                self.position += 1;
                Ok(Expression::Text(text.clone()))
            }
            Token::Text(_) => self.wrong(format!("the name of a file has 1 to {FILE_NAME} letters")),
            token => {
                self.wrong(format!("`{function}` needs the name of a file in quotes here, not {}", describe(token)))
            }
        }
    }

    /// The number of a name that goes over the radio.
    fn radio_number(&self, function: &str, name: &str) -> Result<i32, Complaint> {
        let list = match &self.source.radio_names {
            Some(list) => list,
            None => {
                return self.wrong(format!(
                    "`{function}` sends a number for the name, from a list such as `'$names: 'names.txt'`, and there is none"
                ))
            }
        };
        for known in &list.names {
            if known.name == name {
                return Ok(i32::from(known.number));
            }
        }
        self.wrong(format!("`{name}` is not in the list `{}`", list.file))
    }

    /// A name inside a calculation.
    pub(super) fn name_value(&mut self, name: &str, place: Place) -> Result<Expression, Complaint> {
        match self.meaning(name) {
            Some(Meaning::Constant(value)) => return Ok(Expression::Number(value)),
            Some(Meaning::Array(number, lowest)) => {
                let index = self.index(name, number, lowest)?;
                return Ok(Expression::Element(number, Box::new(index)));
            }
            Some(Meaning::Variable(variable)) | Some(Meaning::Parameter(variable)) => {
                self.mark_read(variable);
                return self.plain_variable(name, variable);
            }
            None => {}
        }
        let in_brackets = self.next_is_sign("(");
        let nothing = |name: &str| complaint(place, format!("`{name}` gives no value"));
        if let Some(number) = self.procedure_number(name) {
            if !self.procedures[number].gives_value {
                return Err(nothing(name));
            }
            // `area = area * 2` looks harmless, but on the right side the function starts from the beginning.
            let calls_itself = self.procedure.as_ref().is_some_and(|draft| draft.procedure == Some(number));
            if calls_itself && !in_brackets && self.procedures[number].parameters.is_empty() {
                let text = format!(
                    "here `{name}` calls itself again. Its value so far cannot be read, so calculate with another variable"
                );
                self.warnings.push(complaint(place, text));
            }
            let wanted = vec![Argument::Number; self.procedures[number].parameters.len()];
            let arguments = self.function_arguments(name, place, &wanted, in_brackets)?;
            return Ok(Expression::Call(number, arguments));
        }
        // The type is written out here because the compiler cannot guess it from an empty `None`.
        let device: Option<&'static Description> = by_name(name);
        if let Some(description) = device {
            if !description.gives_value {
                return Err(nothing(name));
            }
            let arguments = self.function_arguments(name, place, description.arguments, in_brackets)?;
            return Ok(Expression::Device(description, arguments));
        }
        if in_brackets {
            return Err(complaint(place, unknown(name)));
        }
        let variable = self.variable(name, place)?;
        self.mark_read(variable);
        Ok(Expression::Variable(variable))
    }

    fn plain_variable(&self, name: &str, variable: Variable) -> Result<Expression, Complaint> {
        if self.next_is_sign("(") {
            return self.wrong(format!("`{name}` is a variable, neither an array nor a function"));
        }
        Ok(Expression::Variable(variable))
    }

    /// Inside a calculation, arguments always stand in brackets. A function without any needs none.
    fn function_arguments(
        &mut self,
        name: &str,
        place: Place,
        wanted: &[Argument],
        in_brackets: bool,
    ) -> Result<Vec<Expression>, Complaint> {
        if in_brackets {
            return self.arguments(name, place, wanted, true);
        }
        match wanted {
            [] => Ok(Vec::new()),
            _ => Err(complaint(place, format!("`{name}` takes {} in brackets", list(wanted)))),
        }
    }
}

fn unknown(name: &str) -> String {
    format!("`{name}` is unknown: it is no sub, no function, no array and no device function")
}

/// "a text and a number", for complaints
fn list(arguments: &[Argument]) -> String {
    let words: Vec<&str> = arguments
        .iter()
        .map(|argument| match argument {
            Argument::Number => "a number",
            Argument::Text => "a text",
            Argument::File => "the name of a file",
            Argument::Name => "a name in quotes",
        })
        .collect();
    match words.as_slice() {
        [] => String::from("nothing"),
        [first] => String::from(*first),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn shape(arguments: &[Argument], gives_value: bool) -> String {
    match gives_value {
        true => format!("a function that takes {}", list(arguments)),
        false => format!("a sub that takes {}", list(arguments)),
    }
}
