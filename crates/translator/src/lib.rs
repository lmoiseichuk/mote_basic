//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The translator: BASIC in, bytecode out. It runs on the PC.
//!
//! A program passes through these files, one after the other:
//!
//! - [`lexer`] -- text to tokens
//! - [`parser`] -- tokens to steps and calculations ([`tree`])
//! - [`optimizer`] -- fewer steps that do the same
//! - [`generator`] -- steps to instructions
//! - [`assembler`] -- instructions to bytes, with all jump distances
//!
//! The first mistake ends the translation. Warnings do not.

mod assembler;
mod complaint;
mod generator;
pub mod lexer;
mod optimizer;
mod parser;
mod radio_names;
mod tree;
mod words;

pub use complaint::Place;
pub use lexer::{File, Files};
pub use radio_names::RadioName;

use complaint::Complaint;
use lexer::Source;

/// A translated program.
pub struct Translation {
    /// The program file, ready to be sent to a sensor.
    pub bytes: Vec<u8>,
    /// The source files, for listings.
    pub files: Vec<File>,
    /// Which line the instructions come from: a position in `bytes`, and the line that begins there.
    pub lines: Vec<(usize, Place)>,
    /// The names of the variables, in the order of their cells.
    pub variables: Vec<String>,
    /// The procedures: the position in `bytes` where each begins, and its name.
    pub procedures: Vec<(usize, String)>,
    /// The list of the names that go over the radio, if the program has one.
    pub radio_names: Vec<RadioName>,
    /// A procedure calls itself, directly or through others. Then nobody knows how much memory the
    /// program needs.
    pub recursive: bool,
    pub warnings: Vec<String>,
}

/// Translate a program. `name` appears in complaints, `text` is the program, and `files` reads what
/// it includes. An error is a line such as `plant.bas:12: here should be ...`.
pub fn translate(name: &str, text: &str, files: Files) -> Result<Translation, String> {
    translate_with(name, text, files, true)
}

/// The same without the optimizer: every statement becomes instructions as it is written. Such a program is longer
/// and has to do the same, which the tests compare.
pub fn translate_as_written(name: &str, text: &str, files: Files) -> Result<Translation, String> {
    translate_with(name, text, files, false)
}

fn translate_with(name: &str, text: &str, files: Files, optimize: bool) -> Result<Translation, String> {
    let mut source = Source::default();
    match read(name, text, files, &mut source, optimize) {
        Ok(translation) => {
            let radio_names = match source.radio_names {
                Some(list) => list.names,
                None => Vec::new(),
            };
            Ok(Translation { files: source.files, radio_names, ..translation })
        }
        Err(complaint) => Err(with_place(&source, &complaint)),
    }
}

fn read(name: &str, text: &str, files: Files, source: &mut Source, optimize: bool) -> Result<Translation, Complaint> {
    source.add(name, text, files)?;
    let (mut outline, warnings) = parser::parse(source)?;
    if optimize {
        optimizer::optimize(&mut outline);
    }
    let mut translation = generator::generate(&outline, optimize)?;
    translation.warnings = warnings.iter().map(|warning| with_place(source, warning)).collect();
    Ok(translation)
}

/// Put file and line in front of a complaint, in the form that editors make clickable.
fn with_place(source: &Source, complaint: &Complaint) -> String {
    let name = match source.files.get(complaint.place.file) {
        Some(file) => file.name.as_str(),
        None => "",
    };
    format!("{name}:{}: {}", complaint.place.line, complaint.text)
}

/// Read a list of the names that go over the radio. `file` is its name, for complaints.
pub fn read_radio_names(file: &str, text: &str) -> Result<Vec<RadioName>, String> {
    match radio_names::read(text, 0) {
        Ok(names) => Ok(names),
        Err(complaint) => Err(format!("{file}:{}: {}", complaint.place.line, complaint.text)),
    }
}
