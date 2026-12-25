//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The list of the names that go over the radio.
//!
//! `radio.send "moisture", m` is good to read, but the name would take 8 letters of the program and of every message.
//! So a sensor sends a number, and this list says which one belongs to which name. All programs and the receiver use
//! the same list, in a file of its own:
//!
//! ```text
//! ' a comment
//! 0 battery
//! 1 moisture
//! ```
//!
//! The numbers are written out, although they could be counted: so a line that is taken away or put in between does
//! not change what the other numbers mean.

use crate::complaint::{complaint, Complaint, Place};

/// A name and its number. A message has one byte for it, and `u8` is exactly that.
#[derive(Clone, PartialEq, Debug)]
pub struct RadioName {
    pub number: u8,
    pub name: String,
}

/// Read the list from the text of its file. `file` is the file's place among the source files, for complaints.
pub fn read(text: &str, file: usize) -> Result<Vec<RadioName>, Complaint> {
    let mut names: Vec<RadioName> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let place = Place { file, line: index + 1 };
        let line = line.trim();
        if line.is_empty() || line.starts_with('\'') {
            continue;
        }
        let new = match entry(line) {
            Some(new) => new,
            None => return Err(complaint(place, "write it as `1 moisture`: a number from 0 to 255 and a name")),
        };
        for old in &names {
            if old.number == new.number {
                let text = format!("the number {} belongs to `{}` already", old.number, old.name);
                return Err(complaint(place, text));
            }
            if old.name == new.name {
                return Err(complaint(place, format!("`{}` has the number {} already", old.name, old.number)));
            }
        }
        names.push(new);
    }
    Ok(names)
}

/// `1 moisture`. Everything behind the number is the name, so it may have blanks.
fn entry(line: &str) -> Option<RadioName> {
    let (number, name) = line.split_once([' ', '\t'])?;
    // `parse` also refuses what does not fit into a `u8`, and `ok()?` leaves the function with `None` then.
    let number = number.parse().ok()?;
    Some(RadioName { number, name: String::from(name.trim_start()) })
}
