//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The listing: every byte of a program, and what it means.
//!
//! Everything but the bytes is a comment, which begins with `'` as in BASIC. So a listing without its comments is the
//! program file. The lines of the source stand above the instructions that they became.

use crate::load::Loaded;
use mote_machine::function;
use mote_machine::instruction as code;
use mote_machine::program::{Program, ARRAY, CHECKSUM, HEADER, STUB, VERSION};
use std::collections::BTreeSet;

/// So many bytes stand in one line. Only texts are longer.
const IN_ONE_LINE: usize = 6;

/// Show a whole program. Without its source, variables have numbers instead of names.
pub fn list(program: &Program, loaded: &Loaded) -> String {
    let mut text = format!("' {}\n\n{}\n", crate::command::size(program, loaded.recursive), head(program));
    // Where procedures begin. Each one is called from somewhere in front of it.
    let mut beginnings = BTreeSet::new();
    let mut position = program.start();
    while position < program.end() {
        for (start, place) in &loaded.lines {
            if *start == position {
                let file = &loaded.files[place.file];
                text.push_str(&format!("' {}:{}: {}\n", file.name, place.line, file.lines[place.line - 1].trim()));
            }
        }
        let (end, meaning) = if beginnings.contains(&position) {
            text.push_str(&format!("\n' procedure {}\n", procedure_name(position, loaded)));
            (position + 2, procedure_size(program, position))
        } else {
            let instructions = read(program, position);
            for instruction in &instructions {
                if (code::CALL..=code::CALL_LONG).contains(&instruction.code) {
                    beginnings.insert(instruction.target(program));
                }
            }
            meaning(program, &instructions, &loaded.variables)
        };
        text.push_str(&line(program, position, end, &meaning));
        position = end;
    }
    // Behind the instructions are the data values, up to an `END`, or already the checksum.
    let checksum = program.length() - CHECKSUM;
    if position < checksum {
        text.push_str("\n' data\n");
        while position < checksum {
            let (end, meaning) = meaning(program, &read(program, position), &[]);
            text.push_str(&line(program, position, end, &meaning));
            position = end;
        }
    }
    text.push('\n');
    let name = format!("the checksum, and so the name of this program: {:08x}", program.identity());
    text.push_str(&line(program, position, program.length(), &name));
    text
}

/// What stands in front of the instructions.
fn head(program: &Program) -> String {
    let (arrays, stubs) = (usize::from(program.byte(4) & 0x0f), usize::from(program.byte(4) >> 4));
    let mut text = String::new();
    // The end of each part is the beginning of the next one.
    let mut position = 0;
    let mut part = |length: usize, meaning: &str| {
        text.push_str(&line(program, position, position + length, meaning));
        position += length;
    };
    part(1, &format!("a program, version {VERSION} of the bytecode"));
    part(2, &format!("{} bytes", program.length()));
    part(1, &format!("cells for the stack: {}", program.stack()));
    part(1, &format!("arrays: {arrays}, stubs: {stubs}"));
    part(2, &format!("cells for variables: {}", program.word(HEADER - 2)));
    for array in 0..arrays {
        // Each number is where its array ends, and the one in front of it is where it begins.
        let place = HEADER + array * ARRAY;
        let elements = program.word(place).saturating_sub(program.word(place - ARRAY));
        part(ARRAY, &format!("array {array} with {elements} elements ends here"));
    }
    for stub in 0..stubs {
        let place = HEADER + arrays * ARRAY + stub * STUB;
        let answer = program.word(place + 1) as i16;
        part(STUB, &format!("{answer} without {}", function_name(program.byte(place))));
    }
    text
}

/// Some bytes, and behind them as a comment the position of the first one and what they mean.
fn line(program: &Program, position: usize, end: usize, meaning: &str) -> String {
    let bytes: Vec<String> = (position..end).map(|at| format!("{:02x}", program.byte(at))).collect();
    let mut text = String::new();
    for (index, bytes) in bytes.chunks(IN_ONE_LINE).enumerate() {
        let bytes = bytes.join(" ");
        text.push_str(&match index {
            0 => format!("{bytes:17}  ' {position:5}  {meaning}\n"),
            _ => format!("{bytes}\n"),
        });
    }
    text
}

fn function_name(number: u8) -> String {
    match function::by_number(number) {
        Some(description) => String::from(description.name),
        None => format!("device function {number}"),
    }
}

fn procedure_name(position: usize, loaded: &Loaded) -> String {
    for (start, name) in &loaded.procedures {
        if *start == position {
            return name.clone();
        }
    }
    format!("at {position}")
}

/// The two bytes at the beginning of a procedure.
fn procedure_size(program: &Program, position: usize) -> String {
    let size = code::Size::new(program.word(position) as i32);
    format!(
        "arguments: {}, own variables: {}, cells for calculations: {}{}",
        size.arguments,
        size.own,
        size.depth,
        if size.gives_value { ", gives a value" } else { "" }
    )
}

/// An instruction, taken apart.
struct Instruction {
    code: u8,
    operand: u8,
    /// Where the bytes behind the instruction and its operand are.
    behind: usize,
    /// Where the next instruction begins.
    end: usize,
}

/// What begins at this position: one instruction, or two that share a byte.
fn read(program: &Program, position: usize) -> Vec<Instruction> {
    match program.byte(position) {
        byte @ code::PAIRS.. => {
            let [first, second] = code::both(byte);
            // First come the bytes that belong behind the first one, and then those of the second one.
            let first = Instruction::new(program, first, position + 1);
            let second = Instruction::new(program, second, first.end);
            vec![first, second]
        }
        byte => vec![Instruction::new(program, byte, position + 1)],
    }
}

/// Where the next instruction begins, and what these do, in words.
fn meaning(program: &Program, instructions: &[Instruction], names: &[String]) -> (usize, String) {
    let end = instructions.last().map_or(0, |last| last.end);
    let meanings: Vec<String> = instructions.iter().map(|instruction| instruction.meaning(program, names)).collect();
    (end, meanings.join(", "))
}

impl Instruction {
    /// The instruction of a byte below [`code::PAIRS`]. What belongs behind it begins at `behind`.
    fn new(program: &Program, byte: u8, behind: usize) -> Instruction {
        let (code, operand, behind) = match byte {
            code::ROWS.. => {
                let (code, operand) = code::from_row(byte);
                (code, operand, behind)
            }
            code::TEXT..=code::ELEMENT => (byte, program.byte(behind), behind + 1),
            _ => (byte, 0, behind),
        };
        let letters = if code == code::TEXT { usize::from(operand) } else { 0 };
        Instruction { code, operand, behind, end: behind + code::bytes_behind(code) + letters }
    }

    /// Where a jump leads. The interpreter calculates in the same way, so a damaged program shows what it would
    /// really do.
    fn target(&self, program: &Program) -> usize {
        let form = if self.code == code::NEXT { code::JUMP_BACK } else { self.code };
        let distance = match form % 4 {
            0 => i64::from(program.byte(self.behind)),
            1 => i64::from(program.byte(self.behind)) - 256,
            _ => i64::from(program.word(self.behind) as i16),
        };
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
        let target = self.target(program);
        let operand = self.operand;
        match self.code {
            code::NUMBER => format!("number {operand}"),
            code::NUMBER_WIDE => {
                format!("number {}", usize::from(operand) << 8 | usize::from(program.byte(self.behind)))
            }
            code::HUNDREDS => format!("number {}", i32::from(operand) * 100),
            code::NUMBER_SHORT => format!("number {}", program.word(self.behind) as i16),
            code::NUMBER_LONG => format!("number {}", program.long(self.behind)),
            code::LOAD => format!("load {}", place(operand)),
            code::STORE => format!("store {}", place(operand)),
            code::ADD_TO => format!("add to {}", place(operand)),
            code::ELEMENT if operand % 2 == 0 => format!("load element of array {}", operand / 2),
            code::ELEMENT => format!("store element of array {}", operand / 2),
            code::NEXT => format!("next {}, back to {target}", place(operand)),
            code::JUMP..=code::JUMP_LONG => format!("jump to {target}"),
            code::JUMP_ZERO..=code::JUMP_ZERO_LONG => format!("if false, jump to {target}"),
            code::JUMP_NOT_ZERO..=code::JUMP_NOT_ZERO_LONG => format!("if true, jump to {target}"),
            code::GOSUB => format!("gosub {target}"),
            code::RETURN => String::from("return"),
            code::CALL..=code::CALL_LONG => format!("call {target}"),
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
            code::DEVICE => function_name(operand),
            _ => String::from("nothing: there is no such instruction"),
        }
    }
}
