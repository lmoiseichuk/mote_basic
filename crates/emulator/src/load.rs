//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Loading a program: BASIC is translated, a translated file is taken as it is.

use mote_machine::program::FIRST;
use mote_translator::{translate, File, Place, RadioName};
use std::path::Path;

/// A program, and what is known about its source. A translated file has none.
#[derive(Default)]
pub struct Loaded {
    pub bytes: Vec<u8>,
    pub files: Vec<File>,
    pub lines: Vec<(usize, Place)>,
    pub variables: Vec<String>,
    pub procedures: Vec<(usize, String)>,
    pub radio_names: Vec<RadioName>,
    pub recursive: bool,
    pub warnings: Vec<String>,
}

pub fn load(file: &str) -> Result<Loaded, String> {
    let bytes = match std::fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) => return Err(format!("{file}: {error}")),
    };
    // No BASIC program begins with this byte: it is no letter, no digit and no sign.
    if bytes.first() == Some(&FIRST) {
        return Ok(Loaded { bytes, ..Loaded::default() });
    }
    // Old files may contain letters that are not UTF-8. They become a question mark and do no harm.
    let text = String::from_utf8_lossy(&bytes);
    let folder = Path::new(file).parent().unwrap_or(Path::new(""));
    // `ok()` turns the result into an `Option`: why a file cannot be read does not matter here.
    let read = |name: &str| {
        let bytes = std::fs::read(folder.join(name)).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    let program = translate(file, &text, &read)?;
    Ok(Loaded {
        bytes: program.bytes,
        files: program.files,
        lines: program.lines,
        variables: program.variables,
        procedures: program.procedures,
        radio_names: program.radio_names,
        recursive: program.recursive,
        warnings: program.warnings,
    })
}
