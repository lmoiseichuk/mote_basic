//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What the translator says about a program: where, and what is wrong there.

/// A line of a source file.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Place {
    /// The file's number, in the order in which the files were read. 0 is the program itself.
    pub file: usize,
    /// The line, counted from 1.
    pub line: usize,
}

/// A mistake that ends the translation, or a warning.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Complaint {
    pub place: Place,
    pub text: String,
}

/// Make a complaint.
///
/// `impl Into<String>` accepts anything that can become a `String`: a fixed text in quotes as well as
/// the result of `format!`.
pub fn complaint(place: Place, text: impl Into<String>) -> Complaint {
    Complaint { place, text: text.into() }
}
