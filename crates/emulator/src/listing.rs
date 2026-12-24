//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The listing: every instruction of a program, under the BASIC line it comes from.

use crate::load::Loaded;
use mote_machine::function;
use mote_machine::instruction as code;
use mote_machine::program::{Program, CHECKSUM};
use std::collections::BTreeSet;

/// Show a whole program. Without its source, variables have numbers instead of names.
pub fn list(program: &Program, loaded: &Loaded) -> String {
    let mut text = format!("{}\n", crate::command::size(program, loaded.recursive));
    // Where procedures begin. Each one is called from somewhere in front of it.
    let mut beginnings = BTreeSet::new();
    let mut position = program.start();
    while position < program.end() {
        for (start, place) in &loaded.lines {
            if *start == position {
                let file = &loaded.files[place.file];
                text.push_str(&format!("{}:{}: {}\n", file.name, place.line, file.lines[place.line - 1].trim()));
            }
        }
        let (end, meaning) = if beginnings.contains(&position) {
            text.push_str(&format!("\nprocedure {}\n", procedure_name(position, loaded)));
            (position + 3, procedure_size(program, position))
        } else {
            let instruction = Instruction::read(program, position);
            if instruction.code == code::CALL {
                beginnings.insert(instruction.far(program));
            }
            (instruction.end, instruction.meaning(program, &loaded.variables))
        };
        text.push_str(&line(program, position, end, &meaning));
        position = end;
    }
    // Behind the instructions are the data values, up to an `END`, or already the checksum.
    if position < program.length() - CHECKSUM {
        text.push_str("\ndata\n");
        while program.byte(position) != code::END {
            let instruction = Instruction::read(program, position);
            text.push_str(&line(program, position, instruction.end, &instruction.meaning(program, &[])));
            position = instruction.end;
        }
    }
    text
}

/// Position, bytes and meaning. Of a long text only the first bytes are shown.
fn line(program: &Program, position: usize, end: usize, meaning: &str) -> String {
    let bytes: Vec<String> = (position..end).take(5).map(|at| format!("{:02x}", program.byte(at))).collect();
    format!("{position:7}  {:15}  {meaning}\n", bytes.join(" "))
}

fn procedure_name(position: usize, loaded: &Loaded) -> String {
    for (start, name) in &loaded.procedures {
        if *start == position {
            return name.clone();
        }
    }
    format!("at {position}")
}

/// The three bytes at the beginning of a procedure.
fn procedure_size(program: &Program, position: usize) -> String {
    let shape = program.byte(position);
    format!(
        "arguments: {}, own variables: {}, cells for calculations: {}{}",
        shape & !code::GIVES_VALUE,
        program.byte(position + 1),
        program.byte(position + 2),
        if shape & code::GIVES_VALUE != 0 { ", gives a value" } else { "" }
    )
}

/// An instruction, taken apart.
pub struct Instruction {
    code: u8,
    operand: u8,
    /// Where the bytes behind the instruction and its operand are.
    behind: usize,
    /// Where the next instruction begins.
    pub end: usize,
}

impl Instruction {
    /// The instruction at this position, from its short or its long form.
    pub fn read(program: &Program, position: usize) -> Instruction {
        let byte = program.byte(position);
        let (code, operand, behind) = match byte {
            code::SHORT.. => {
                let (code, operand) = code::from_short(byte);
                (code, operand, position + 1)
            }
            code::NEXT_PLACE..=code::DEVICE => (byte, program.byte(position + 1), position + 2),
            _ => (byte, 0, position + 1),
        };
        let letters = if code == code::TEXT { usize::from(operand) } else { 0 };
        Instruction { code, operand, behind, end: behind + code::bytes_behind(code) + letters }
    }

    /// Where a jump leads that has a distance of two bytes.
    fn far(&self, program: &Program) -> usize {
        self.target(i64::from(program.word(self.behind) as i16))
    }

    /// Where a jump over this distance leads. The interpreter calculates in the same way, so a damaged
    /// program shows what it would really do.
    fn target(&self, distance: i64) -> usize {
        usize::from((self.end as i64 + distance) as u16)
    }

    /// What it does, in words.
    fn meaning(&self, program: &Program, names: &[String]) -> String {
        let place = |place: u8| {
            // Every fourth place is one of the procedure's own.
            let (four, rest) = (usize::from(place / 4), usize::from(place % 4));
            if rest == 3 {
                return format!("own {four}");
            }
            let number = 3 * four + rest;
            match names.get(number) {
                Some(name) => name.clone(),
                None => format!("variable {number}"),
            }
        };
        let first = program.byte(self.behind);
        let second = program.byte(self.behind + 1);
        let near = self.target(i64::from(first as i8));
        let far = self.far(program);
        let operand = self.operand;
        match self.code {
            code::NUMBER => format!("number {operand}"),
            code::HUNDREDS => format!("number {}", i32::from(operand) * 100),
            code::NUMBER_SHORT => format!("number {}", program.word(self.behind) as i16),
            code::NUMBER_LONG => format!("number {}", program.long(self.behind)),
            code::LOAD => format!("load {}", place(operand)),
            code::STORE => format!("store {}", place(operand)),
            code::CLEAR => format!("store 0 in {}", place(operand)),
            code::ELEMENT if operand % 2 == 0 => format!("load element of array {}", operand / 2),
            code::ELEMENT => format!("store element of array {}", operand / 2),
            code::ADD_ONE => format!("add 1 to {}", place(operand)),
            code::INCREASE => format!("add {} to {}", first as i8, place(operand)),
            code::NEXT_NUMBER | code::NEXT_PLACE => {
                let limit = if self.code == code::NEXT_NUMBER { (first as i8).to_string() } else { place(first) };
                format!("next {} up to {limit}, back to {}", place(operand), self.target(-i64::from(second)))
            }
            code::JUMP => format!("jump to {near}"),
            code::JUMP_LONG => format!("jump to {far}"),
            code::JUMP_ZERO => format!("if false, jump to {}", self.target(i64::from(operand))),
            code::JUMP_ZERO_LONG => format!("if false, jump to {far}"),
            code::JUMP_NOT_ZERO => format!("if true, jump to {near}"),
            code::JUMP_NOT_ZERO_LONG => format!("if true, jump to {far}"),
            code::GOSUB => format!("gosub {far}"),
            code::RETURN => String::from("return"),
            code::CALL => format!("call {far}"),
            code::LEAVE => String::from("leave"),
            code::LEAVE_WITH_VALUE => String::from("leave with the value"),
            code::END => String::from("end"),
            code::TEXT => {
                let letters: Vec<u8> = (self.behind..self.end).map(|position| program.byte(position)).collect();
                format!("text \"{}\"", String::from_utf8_lossy(&letters))
            }
            code::READ => String::from("next data value"),
            code::RESTORE => format!("read the data from {} on", program.word(self.behind)),
            code::OR => String::from("or"),
            code::XOR => String::from("xor"),
            code::AND => String::from("and"),
            code::EQUAL => String::from("="),
            code::NOT_EQUAL => String::from("<>"),
            code::LESS => String::from("<"),
            code::LESS_OR_EQUAL => String::from("<="),
            code::GREATER => String::from(">"),
            code::GREATER_OR_EQUAL => String::from(">="),
            code::ADD => String::from("+"),
            code::SUBTRACT => String::from("-"),
            code::MULTIPLY => String::from("*"),
            code::DIVIDE => String::from("\\"),
            code::REMAINDER => String::from("mod"),
            code::NOT => String::from("not"),
            code::NEGATIVE => String::from("change the sign"),
            code::ABSOLUTE => String::from("abs"),
            code::SIGN => String::from("sgn"),
            code::DEVICE => {
                let function = program.function(usize::from(operand)).function;
                match function::by_number(function) {
                    Some(description) => String::from(description.name),
                    None => format!("device function {} of module {}", function.number, function.module),
                }
            }
            _ => String::from("nothing: there is no such instruction"),
        }
    }
}
