//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The parser: reads the tokens statement by statement and writes down what has to happen.
//!
//! It is split by subject, and every file adds its functions to the same [`Parser`]:
//!
//! - this file -- lines, labels, jumps, `data`, `print`
//! - [`blocks`] -- `if`, `for`, `do`, `while`, `select`
//! - [`names`] -- `dim`, `const`, `static`, procedures and calls
//! - [`expression`] -- calculations

mod blocks;
mod expression;
mod names;

use crate::complaint::{complaint, Complaint, Place};
use crate::lexer::{describe, Source, Token};
use crate::tree::{Exchanges, Expression, Label, Outline, Part, Step};
use crate::words;
use blocks::Block;
use mote_machine::function;
use names::{Name, Procedure, Usage};
use std::collections::HashMap;

/// What `peek` finds behind the last token.
static LINE_END: Token = Token::LineEnd;

/// A label with a name or a number.
struct Named {
    label: Label,
    /// Where it stands. `None` as long as only jumps to it have been seen.
    defined: Option<Place>,
    /// The first jump to it.
    used: Option<Place>,
}

/// The main program or a procedure while it is being read.
#[derive(Default)]
struct Draft {
    steps: Vec<(Place, Step)>,
    names: HashMap<String, Name>,
    labels: HashMap<String, Named>,
    /// For every label the number of `data` values in front of it.
    data_before: Vec<usize>,
    blocks: Vec<Block>,
    /// The variables that live as long as the procedure runs.
    own: Vec<Usage>,
    /// Which procedure this is. `None` for the main program.
    procedure: Option<usize>,
    /// `static` behind the procedure's name: all its variables keep their values.
    keeps_all: bool,
}

impl Draft {
    /// Make a label that is not placed anywhere yet.
    fn new_label(&mut self) -> Label {
        self.data_before.push(0);
        self.data_before.len() - 1
    }

    /// The label with this name, for a jump that may come before it.
    fn label_to_use(&mut self, name: &str, place: Place) -> Label {
        if let Some(named) = self.labels.get_mut(name) {
            named.used = named.used.or(Some(place));
            return named.label;
        }
        let label = self.new_label();
        let named = Named { label, defined: None, used: Some(place) };
        self.labels.insert(String::from(name), named);
        label
    }
}

pub struct Parser<'a> {
    source: &'a Source,
    /// The next token.
    position: usize,
    /// The line of the statement that is being read.
    place: Place,
    /// The names and parameters of all procedures. They are collected first, so a procedure can be
    /// called before it is defined.
    procedures: Vec<Procedure>,
    main: Draft,
    /// The procedure that is being read, if any.
    procedure: Option<Draft>,
    /// The procedures that have been read, in the order of `procedures`.
    parts: Vec<Option<Part>>,
    /// The variables that live as long as the program.
    variables: Vec<Usage>,
    /// The number of elements of each array.
    arrays: Vec<usize>,
    data: Vec<i32>,
    /// How many values are open inside each other in the calculation that is being read: brackets, signs,
    /// arguments. And how many values it has so far.
    depth: usize,
    values: usize,
    warnings: Vec<Complaint>,
}

/// Understand a whole program. Gives the outline and the warnings, or the first mistake.
pub fn parse(source: &Source) -> Result<(Outline, Vec<Complaint>), Complaint> {
    let mut parser = Parser {
        source,
        position: 0,
        place: Place { file: 0, line: 1 },
        procedures: Vec::new(),
        main: Draft::default(),
        procedure: None,
        parts: Vec::new(),
        variables: Vec::new(),
        arrays: Vec::new(),
        data: Vec::new(),
        depth: 0,
        values: 0,
        warnings: Vec::new(),
    };
    parser.find_procedures()?;
    while parser.position < source.lexemes.len() {
        parser.line()?;
    }
    parser.finish()
}

/// `'a` is how long the source stays in memory. Tokens are borrowed from the source and not from the
/// parser, so the parser may change itself while it still looks at one.
impl<'a> Parser<'a> {
    // ---- Tokens ----

    fn peek(&self) -> &'a Token {
        self.peek_at(0)
    }

    /// Look further ahead.
    fn peek_at(&self, distance: usize) -> &'a Token {
        match self.source.lexemes.get(self.position + distance) {
            Some(lexeme) => &lexeme.token,
            None => &LINE_END,
        }
    }

    fn advance(&mut self) -> &'a Token {
        let token = self.peek();
        self.position += 1;
        token
    }

    /// Where the next token stands.
    fn here(&self) -> Place {
        match self.source.lexemes.get(self.position) {
            Some(lexeme) => lexeme.place,
            None => self.place,
        }
    }

    fn next_is_sign(&self, sign: &str) -> bool {
        matches!(self.peek(), Token::Sign(found) if *found == sign)
    }

    fn next_is_word(&self, word: &str) -> bool {
        matches!(self.peek(), Token::Word(found) if found == word)
    }

    /// Pass over a sign if it is the next token.
    fn take_sign(&mut self, sign: &str) -> bool {
        let found = self.next_is_sign(sign);
        if found {
            self.position += 1;
        }
        found
    }

    fn take_word(&mut self, word: &str) -> bool {
        let found = self.next_is_word(word);
        if found {
            self.position += 1;
        }
        found
    }

    fn expect_sign(&mut self, sign: &str) -> Result<(), Complaint> {
        if self.take_sign(sign) {
            return Ok(());
        }
        self.wrong(format!("here should be `{sign}`, not {}", describe(self.peek())))
    }

    fn expect_word(&mut self, word: &str) -> Result<(), Complaint> {
        if self.take_word(word) {
            return Ok(());
        }
        self.wrong(format!("here should be `{word}`, not {}", describe(self.peek())))
    }

    /// Whether the statement ends here. Behind an `if` on the same line, `else` ends a statement too.
    fn at_end(&self) -> bool {
        matches!(self.peek(), Token::LineEnd)
            || self.next_is_sign(":")
            || self.next_is_word("else") && self.is_in_line_if()
    }

    /// Complain about the line of the next token.
    ///
    /// `T` stands for whatever the caller would have returned: with an error there is no such value.
    fn wrong<T>(&self, text: impl Into<String>) -> Result<T, Complaint> {
        Err(complaint(self.here(), text))
    }

    // ---- Steps and labels ----

    /// The part of the program that is being read: the procedure if there is one, or the main program.
    fn draft(&mut self) -> &mut Draft {
        match &mut self.procedure {
            Some(draft) => draft,
            None => &mut self.main,
        }
    }

    fn add(&mut self, step: Step) {
        let place = self.place;
        self.draft().steps.push((place, step));
    }

    fn new_label(&mut self) -> Label {
        self.draft().new_label()
    }

    /// Put a label here.
    fn put_label(&mut self, label: Label) {
        let count = self.data.len();
        self.draft().data_before[label] = count;
        self.add(Step::Label(label));
    }

    /// A label stands at the beginning of a line: a number, or a name with a colon.
    fn line_label(&mut self) -> Result<(), Complaint> {
        let name = match (self.peek(), self.peek_at(1)) {
            (Token::Number(number), _) => {
                self.position += 1;
                number.to_string()
            }
            // The name of a sub before a colon calls the sub. Everything else is a label.
            (Token::Word(name), Token::Sign(":")) if self.can_be_label(name) => {
                self.position += 2;
                name.clone()
            }
            _ => return Ok(()),
        };
        let place = self.place;
        let label = match self.draft().labels.get_mut(&name) {
            Some(Named { defined: Some(first), .. }) => {
                let line = first.line;
                return Err(complaint(place, format!("the label `{name}` already stands in line {line}")));
            }
            Some(named) => {
                named.defined = Some(place);
                named.label
            }
            None => {
                let label = self.new_label();
                let named = Named { label, defined: Some(place), used: None };
                self.draft().labels.insert(name, named);
                label
            }
        };
        self.put_label(label);
        Ok(())
    }

    fn can_be_label(&self, name: &str) -> bool {
        !words::is_known(name)
            && words::reason(name).is_none()
            && function::by_name(name).is_none()
            && self.procedure_number(name).is_none()
    }

    // ---- Lines and statements ----

    fn line(&mut self) -> Result<(), Complaint> {
        self.place = self.here();
        self.line_label()?;
        while !matches!(self.peek(), Token::LineEnd) {
            if self.take_sign(":") {
                continue;
            }
            self.place = self.here();
            let goes_on = self.statement()?;
            if !goes_on && !self.at_end() {
                return self.wrong(format!("{} does not belong here", describe(self.peek())));
            }
        }
        self.position += 1;
        self.end_of_line()
    }

    /// Read one statement. Gives `true` if the next one may follow without a colon, as after `then`.
    fn statement(&mut self) -> Result<bool, Complaint> {
        let word = match self.advance() {
            Token::Word(word) => word.as_str(),
            token => {
                let text = format!("a statement does not begin with {}", describe(token));
                return Err(complaint(self.place, text));
            }
        };
        self.check_select(word)?;
        match word {
            "if" => return self.if_statement(),
            "elseif" => return self.elseif_statement(),
            "else" => return self.else_statement(),
            "endif" => self.end_if()?,
            "end" => self.end_statement()?,
            "run" => self.run_statement()?,
            "select" => self.select_statement()?,
            "case" => self.case_statement()?,
            "for" => self.for_statement()?,
            "next" => self.next_statement()?,
            "do" => self.do_statement()?,
            "loop" => self.loop_statement()?,
            "while" => self.while_statement()?,
            "wend" => self.wend_statement()?,
            "exit" => self.exit_statement()?,
            "goto" => self.goto_statement()?,
            "gosub" => self.gosub_statement()?,
            "return" => self.return_statement()?,
            "let" => self.let_statement()?,
            "print" => self.print_statement()?,
            "data" => self.data_statement()?,
            "read" => self.read_statement()?,
            "restore" => self.restore_statement()?,
            "dim" => self.dim_statement()?,
            "const" => self.const_statement()?,
            "static" => self.static_statement()?,
            "deflng" => self.deflng_statement()?,
            "declare" => self.declare_statement()?,
            "sub" | "function" => self.procedure_statement(word)?,
            "call" => self.call_statement()?,
            _ => self.name_statement(word)?,
        }
        Ok(false)
    }

    /// `end` alone ends the program; `end if` and its relatives end a block.
    fn end_statement(&mut self) -> Result<(), Complaint> {
        if self.at_end() {
            self.add(Step::End);
            return Ok(());
        }
        match self.advance() {
            Token::Word(word) if word == "if" => self.end_if(),
            Token::Word(word) if word == "select" => self.end_select(),
            Token::Word(word) if word == "sub" || word == "function" => self.end_procedure(word),
            token => Err(complaint(self.place, format!("`end` cannot go with {}", describe(token)))),
        }
    }

    /// `run "main"`: end this program and start another one. If it is not there, this one goes on.
    fn run_statement(&mut self) -> Result<(), Complaint> {
        let name = self.file_name("run")?;
        let goes_on = self.new_label();
        if let Some(run) = function::by_number(function::RUN) {
            self.add(Step::JumpIf(Expression::Device(run, vec![name]), false, goes_on));
        }
        self.add(Step::End);
        self.put_label(goes_on);
        Ok(())
    }

    // ---- Jumps ----

    /// The number or name behind `goto`, `gosub` and `restore`.
    fn label_name(&mut self) -> Result<String, Complaint> {
        let name = match self.peek() {
            Token::Number(number) => number.to_string(),
            Token::Word(name) if self.can_be_label(name) => name.clone(),
            token => return self.wrong(format!("here should be a label, not {}", describe(token))),
        };
        self.position += 1;
        Ok(name)
    }

    fn goto_statement(&mut self) -> Result<(), Complaint> {
        let name = self.label_name()?;
        let place = self.place;
        let label = self.draft().label_to_use(&name, place);
        self.add(Step::Jump(label));
        Ok(())
    }

    fn gosub_statement(&mut self) -> Result<(), Complaint> {
        self.only_in_main("gosub")?;
        let name = self.label_name()?;
        let label = self.main.label_to_use(&name, self.place);
        self.add(Step::Gosub(label));
        Ok(())
    }

    fn return_statement(&mut self) -> Result<(), Complaint> {
        self.only_in_main("return")?;
        self.add(Step::Return);
        Ok(())
    }

    /// `gosub` belongs to the time before procedures. Inside one, a `sub` does the same and better.
    fn only_in_main(&self, word: &str) -> Result<(), Complaint> {
        match self.procedure {
            Some(_) => Err(complaint(self.place, format!("`{word}` works only outside of procedures"))),
            None => Ok(()),
        }
    }

    // ---- Data ----

    /// `data 1, 2, -3`
    fn data_statement(&mut self) -> Result<(), Complaint> {
        self.only_in_main("data")?;
        loop {
            let negative = self.take_sign("-");
            if !negative {
                // `+5` is 5.
                self.take_sign("+");
            }
            let value = match self.advance() {
                Token::Number(number) if negative => -*number,
                Token::Number(number) => *number,
                Token::Smallest if negative => i32::MIN,
                token => {
                    let text = format!("`data` takes only numbers, not {}", describe(token));
                    return Err(complaint(self.place, text));
                }
            };
            self.data.push(value);
            if !self.take_sign(",") {
                return Ok(());
            }
        }
    }

    /// `read a, history(3)`
    fn read_statement(&mut self) -> Result<(), Complaint> {
        loop {
            let (name, place) = self.expect_name()?;
            let target = self.target_name(name, place)?;
            self.set(target, Expression::Read);
            if !self.take_sign(",") {
                return Ok(());
            }
        }
    }

    fn restore_statement(&mut self) -> Result<(), Complaint> {
        if self.at_end() {
            self.add(Step::Restore(0));
            return Ok(());
        }
        // `data` stands in the main program, so its labels count, also for a `restore` in a procedure. The
        // label may still come, so its number is written down for now. `resolve_restores` turns it into
        // the number of a value.
        let name = self.label_name()?;
        let label = self.main.label_to_use(&name, self.place);
        self.add(Step::Restore(label + 1));
        Ok(())
    }

    /// At the end of the program every label has its place.
    fn resolve_restores(&mut self) {
        let data_before = &self.main.data_before;
        resolve_restores_of(&mut self.main.steps, data_before);
        // `flatten` passes over procedures that have not been read. At the end there are none.
        for part in self.parts.iter_mut().flatten() {
            resolve_restores_of(&mut part.steps, data_before);
        }
    }

    // ---- Print ----

    /// `print "moisture"; m;`
    fn print_statement(&mut self) -> Result<(), Complaint> {
        // A `;` at the end keeps the line open.
        let mut keep_open = false;
        while !self.at_end() {
            match self.peek() {
                Token::Text(text) => {
                    self.position += 1;
                    self.add_device("print text", vec![Expression::Text(text.clone())]);
                }
                Token::Sign(",") => {}
                _ => {
                    let value = self.expression()?;
                    self.add_device("print number", vec![value]);
                }
            }
            if self.next_is_sign(",") {
                return self.wrong("`print` has no columns here. Use `;` instead of the comma");
            }
            keep_open = self.take_sign(";");
            if !keep_open && !self.at_end() {
                return match self.peek() {
                    // A word of the language begins something new.
                    Token::Word(word) if words::is_known(word) => {
                        self.wrong(format!("before `{word}` should be `:` or a new line"))
                    }
                    token => self.wrong(format!("before {} should be `;`", describe(token))),
                };
            }
        }
        if !keep_open {
            self.add_device("print line", Vec::new());
        }
        Ok(())
    }

    /// Add a call of one of the parts of `print`.
    fn add_device(&mut self, name: &str, arguments: Vec<Expression>) {
        if let Some(description) = function::by_name(name) {
            self.add(Step::Device(description, arguments));
        }
    }

    // ---- The end ----

    fn finish(mut self) -> Result<(Outline, Vec<Complaint>), Complaint> {
        if let Some(draft) = &self.procedure {
            if let Some(number) = draft.procedure {
                let procedure = &self.procedures[number];
                let word = procedure.word();
                return Err(complaint(procedure.place, format!("this `{word}` has no `end {word}`")));
            }
        }
        self.add(Step::End);
        self.check_draft(&self.main)?;
        self.warn_about_labels();
        self.warn_about_variables();
        self.resolve_restores();
        let mut stubs = Vec::new();
        for stub in &self.source.stubs {
            match function::by_name(&stub.name) {
                Some(description) if description.gives_value => stubs.push((description, stub.answer)),
                Some(_) => {
                    let text = format!("`{}` gives no value, so it needs no stub", stub.name);
                    return Err(complaint(stub.place, text));
                }
                None => {
                    let text = format!("there is no device function `{}`", stub.name);
                    return Err(complaint(stub.place, text));
                }
            }
        }
        let main = Part {
            name: String::from("main program"),
            arguments: 0,
            gives_value: false,
            own: Vec::new(),
            steps: self.main.steps,
        };
        let mut parts = vec![main];
        // `flatten` passes over the empty places. There are none: every procedure has been read.
        parts.extend(self.parts.into_iter().flatten());
        let outline = Outline {
            parts,
            variables: self.variables.into_iter().map(|usage| usage.name).collect(),
            arrays: self.arrays,
            data: self.data,
            stubs,
            exchanges: Exchanges::default(),
        };
        Ok((outline, self.warnings))
    }

    /// What must be true at the end of the main program and of every procedure: no block is open, and
    /// every jump has its label.
    fn check_draft(&self, draft: &Draft) -> Result<(), Complaint> {
        if let Some(block) = draft.blocks.last() {
            return Err(complaint(block.place, format!("this `{}` has no `{}`", block.word(), block.closer())));
        }
        let mut missing: Option<(Label, Place, &String)> = None;
        for (name, named) in &draft.labels {
            if let (None, Some(place)) = (named.defined, named.used) {
                // A `HashMap` has no order, so look for the first one in the program: labels are numbered as
                // they come.
                let earlier = match missing {
                    Some((first, ..)) => named.label < first,
                    None => true,
                };
                if earlier {
                    missing = Some((named.label, place, name));
                }
            }
        }
        let part = match draft.procedure {
            Some(_) => "this procedure",
            None => "the main program",
        };
        match missing {
            Some((_, place, name)) => Err(complaint(place, format!("there is no label `{name}` in {part}"))),
            None => Ok(()),
        }
    }

    /// A misspelt call at the beginning of a line looks like a label: `fulsh : sleep 5`.
    fn warn_about_labels(&mut self) {
        let mut warnings = Vec::new();
        for (name, named) in &self.draft().labels {
            let is_number = name.starts_with(|letter: char| letter.is_ascii_digit());
            if let (Some(place), None, false) = (named.defined, named.used, is_number) {
                warnings.push(complaint(place, format!("nothing jumps to the label `{name}`")));
            }
        }
        self.warnings.extend(warnings);
    }

    fn warn_about_variables(&mut self) {
        for usage in &self.variables {
            if let Some(text) = usage.problem() {
                self.warnings.push(complaint(usage.place, text));
            }
        }
        self.warnings.sort_by_key(|warning| (warning.place.file, warning.place.line));
    }
}

/// Put the number of the `data` value into every `restore` that has a label so far.
fn resolve_restores_of(steps: &mut [(Place, Step)], data_before: &[usize]) {
    for (_, step) in steps {
        if let Step::Restore(item) = step {
            if *item > 0 {
                *item = data_before[*item - 1];
            }
        }
    }
}
