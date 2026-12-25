//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The lexer cuts the text of a program into tokens, the smallest pieces that mean something.
//!
//! `total = total + 5   ' one more` becomes the word `total`, the sign `=`, the word `total`, the sign
//! `+`, the number 5 and the end of the line. After this, blanks and comments are gone, the files
//! named in `'$include:` stand where they were included, and the parser only sees BASIC.

use crate::complaint::{complaint, Complaint, Place};
use crate::radio_names::{self, RadioName};
use crate::words;

/// Reads a file that a program includes. `None` if there is no such file.
///
/// `dyn Fn` means "some function, chosen while the translator runs": the command `mote` reads from the
/// disk, the tests from a list in memory.
pub type Files<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Clone, PartialEq, Debug)]
pub enum Token {
    /// A word of the language or a name, in small letters: to BASIC `Total` and `total` are the same.
    Word(String),
    Number(i32),
    /// 2147483648. It is too large for a number, except with a minus sign in front of it.
    Smallest,
    Text(String),
    /// One of [`SIGNS`].
    Sign(&'static str),
    LineEnd,
}

/// The two-letter signs come first, so that `<=` is not taken for `<`.
const SIGNS: [&str; 17] = ["<=", ">=", "<>", "+", "-", "*", "/", "\\", "^", "(", ")", ",", ";", ":", "=", "<", ">"];

/// A token and where it stands.
#[derive(Clone, Debug)]
pub struct Lexeme {
    pub token: Token,
    pub place: Place,
}

/// The answer a program chooses for a missing device function: `'$stub: adc.read 999`.
#[derive(Debug)]
pub struct Stub {
    pub name: String,
    pub answer: i32,
    pub place: Place,
}

/// The names that go over the radio, and the file they come from: `'$names: 'names.txt'`.
#[derive(Debug)]
pub struct NameList {
    pub file: String,
    pub names: Vec<RadioName>,
}

/// A source file as it was read.
pub struct File {
    pub name: String,
    pub lines: Vec<String>,
}

/// Files that include each other would never end.
const DEEPEST_INCLUDE: usize = 8;

/// A whole program, cut into tokens.
///
/// `Default` lets the compiler write a function that makes an empty one.
#[derive(Default)]
pub struct Source {
    pub files: Vec<File>,
    pub lexemes: Vec<Lexeme>,
    pub stubs: Vec<Stub>,
    pub radio_names: Option<NameList>,
    /// How many files include each other at the moment.
    depth: usize,
}

impl Source {
    /// Read a program from its text.
    pub fn add(&mut self, name: &str, text: &str, files: Files) -> Result<(), Complaint> {
        let file = self.files.len();
        let lines: Vec<String> = text.lines().map(String::from).collect();
        self.files.push(File { name: String::from(name), lines: lines.clone() });
        self.depth += 1;
        // `enumerate` counts along, from 0.
        for (index, line) in lines.iter().enumerate() {
            let place = Place { file, line: index + 1 };
            // The question mark is short for: if this is an error, leave this function with it.
            self.add_line(line, place, files)?;
        }
        // A file that ends within a continued line.
        self.end_line(Place { file, line: lines.len() });
        self.depth -= 1;
        Ok(())
    }

    fn add_line(&mut self, line: &str, place: Place, files: Files) -> Result<(), Complaint> {
        let mut line = Line { rest: line, place };
        loop {
            line.skip_blanks();
            let first = match line.rest.chars().next() {
                Some(first) => first,
                None => break,
            };
            if first == '\'' {
                self.end_line(place);
                return self.comment(&line.rest[1..], place, files);
            }
            if first == '_' && is_blank_or_comment(&line.rest[1..]) {
                // The statement continues on the next line, so this line has no end.
                return Ok(());
            }
            let token = line.token(first)?;
            if token == Token::Word(String::from("rem")) {
                self.end_line(place);
                return self.comment(line.rest, place, files);
            }
            self.lexemes.push(Lexeme { token, place });
        }
        self.end_line(place);
        Ok(())
    }

    /// Mark the end of a line, but not after an empty one.
    fn end_line(&mut self, place: Place) {
        match self.lexemes.last() {
            None | Some(Lexeme { token: Token::LineEnd, .. }) => {}
            Some(_) => self.lexemes.push(Lexeme { token: Token::LineEnd, place }),
        }
    }

    /// A comment that begins with `$` and a word is an instruction to the translator.
    fn comment(&mut self, text: &str, place: Place, files: Files) -> Result<(), Complaint> {
        let text = match text.trim_start().strip_prefix('$') {
            Some(text) => text,
            None => return Ok(()),
        };
        let length = text.chars().take_while(char::is_ascii_alphabetic).count();
        let name = text[..length].to_lowercase();
        let rest = text[length..].trim_start();
        // `$5 a piece` is just a comment.
        if name.is_empty() {
            return Ok(());
        }
        let rest = match rest.strip_prefix(':') {
            Some(rest) => rest,
            None => return Err(complaint(place, format!("`'${name}` needs a colon behind it"))),
        };
        match name.as_str() {
            "include" => self.include(rest, place, files),
            "stub" => self.stub(rest, place),
            "names" => self.names(rest, place, files),
            _ => Err(complaint(
                place,
                format!("`'${name}:` is not an instruction. There are `'$include:`, `'$names:` and `'$stub:`"),
            )),
        }
    }

    /// `'$include: 'filters.bas'`
    fn include(&mut self, rest: &str, place: Place, files: Files) -> Result<(), Complaint> {
        let name = match in_quotes(rest) {
            Some(name) => name,
            None => return Err(complaint(place, "write it as `'$include: 'filters.bas'`")),
        };
        if self.depth >= DEEPEST_INCLUDE {
            return Err(complaint(place, format!("`{name}` is included by itself, over and over")));
        }
        match files(name) {
            Some(text) => self.add(name, &text, files),
            None => Err(complaint(place, format!("there is no file `{name}`"))),
        }
    }

    /// `'$names: 'names.txt'`
    fn names(&mut self, rest: &str, place: Place, files: Files) -> Result<(), Complaint> {
        let name = match in_quotes(rest) {
            Some(name) => name,
            None => return Err(complaint(place, "write it as `'$names: 'names.txt'`")),
        };
        if let Some(list) = &self.radio_names {
            // An included file may name the list for itself. But with two lists a number could mean two things.
            return match list.file == name {
                true => Ok(()),
                false => Err(complaint(place, format!("the program has the list `{}` already", list.file))),
            };
        }
        let text = match files(name) {
            Some(text) => text,
            None => return Err(complaint(place, format!("there is no file `{name}`"))),
        };
        // Among the source files it is only there for complaints about it.
        let file = self.files.len();
        self.files.push(File { name: String::from(name), lines: text.lines().map(String::from).collect() });
        let names = radio_names::read(&text, file)?;
        self.radio_names = Some(NameList { file: String::from(name), names });
        Ok(())
    }

    /// `'$stub: adc.read 999`
    fn stub(&mut self, rest: &str, place: Place) -> Result<(), Complaint> {
        let wrong = complaint(place, "write it as `'$stub: adc.read 999`");
        let mut line = Line { rest, place };
        let mut tokens = Vec::new();
        loop {
            line.skip_blanks();
            match line.rest.chars().next() {
                None | Some('\'') => break,
                Some(first) => tokens.push(line.token(first)?),
            }
        }
        // A slice pattern: it fits only a list of exactly this shape.
        let (name, answer) = match tokens.as_slice() {
            [Token::Word(name), Token::Number(answer)] => (name, *answer),
            [Token::Word(name), Token::Sign("-"), Token::Number(answer)] => (name, -*answer),
            _ => return Err(wrong),
        };
        if answer < i32::from(i16::MIN) || answer > i32::from(i16::MAX) {
            return Err(complaint(place, "a stub answers from -32768 to 32767"));
        }
        self.stubs.push(Stub { name: name.clone(), answer, place });
        Ok(())
    }
}

/// The file's name in `'filters.bas'`, and whatever may stand behind it.
fn in_quotes(rest: &str) -> Option<&str> {
    // Cut at the quotes: before the first, between them, after the second.
    let mut pieces = rest.splitn(3, '\'');
    match (pieces.next(), pieces.next(), pieces.next()) {
        (Some(before), Some(name), Some(_)) if before.trim().is_empty() => Some(name.trim()),
        _ => None,
    }
}

const SIXTEEN_BITS: &str = "a number of 16 bits. All numbers here have 32, so leave the `%` out";

/// What is left of a line that is being cut up from left to right.
struct Line<'a> {
    rest: &'a str,
    place: Place,
}

impl<'a> Line<'a> {
    fn skip_blanks(&mut self) {
        // The last one is Ctrl-Z, with which DOS editors ended a file.
        self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\u{1a}']);
    }

    /// Take letters off the front as long as `wanted` accepts them.
    fn take(&mut self, wanted: fn(char) -> bool) -> &'a str {
        let end = match self.rest.find(|letter| !wanted(letter)) {
            Some(end) => end,
            None => self.rest.len(),
        };
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest;
        taken
    }

    /// Take one particular letter off the front, if it is there.
    fn take_letter(&mut self, letter: char) -> bool {
        match self.rest.strip_prefix(letter) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn wrong<T>(&self, text: impl Into<String>) -> Result<T, Complaint> {
        Err(complaint(self.place, text))
    }

    /// Cut off the next token, whose first letter is known.
    fn token(&mut self, first: char) -> Result<Token, Complaint> {
        if first.is_ascii_alphabetic() {
            return self.word();
        }
        if first == '_' {
            return self.wrong("a name begins with a letter, and a `_` that continues the line is its last sign");
        }
        if first.is_ascii_digit() || first == '.' {
            return self.decimal();
        }
        if first == '&' {
            return self.other_base();
        }
        if first == '"' {
            return self.text();
        }
        if self.take_letter('?') {
            return Ok(Token::Word(String::from("print")));
        }
        for sign in SIGNS {
            if let Some(rest) = self.rest.strip_prefix(sign) {
                self.rest = rest;
                return Ok(Token::Sign(sign));
            }
        }
        self.wrong(format!("`{first}` does not belong here"))
    }

    /// A word or a name. Names may contain dots: `adc.read`, `oled.ssd1306.flush`.
    fn word(&mut self) -> Result<Token, Complaint> {
        let word = self.take(|letter| letter.is_ascii_alphanumeric() || letter == '_' || letter == '.');
        if word.ends_with('.') || word.contains("..") {
            return self.wrong(format!("the name `{word}` has a dot too many"));
        }
        let word = word.to_lowercase();
        // QuickBASIC marks the kind of a variable with a sign behind its name. In `x and&hff` this would be
        // the kind of the word `and`, and then follows a variable `hff`.
        if self.rest.starts_with('&') && words::is_known(&word) {
            return self.wrong(format!("a blank is missing between `{word}` and `&`"));
        }
        if self.take_letter('&') {
            return Ok(Token::Word(word));
        }
        for (mark, kind) in [
            ('$', "a text variable, and mote_basic has none"),
            ('%', SIXTEEN_BITS),
            ('!', "a number with a fraction, and mote_basic has only whole ones"),
            ('#', "a number with a fraction, and mote_basic has only whole ones"),
        ] {
            if self.rest.starts_with(mark) {
                return self.wrong(format!("`{word}{mark}` is {kind}"));
            }
        }
        Ok(Token::Word(word))
    }

    fn decimal(&mut self) -> Result<Token, Complaint> {
        let digits = self.take(|letter| letter.is_ascii_digit());
        // `1e3` and `1d3` are the short forms of 1000.0. In `5else` the letter begins a word.
        let has_exponent = self.rest.starts_with(['e', 'E', 'd', 'D'])
            && self.rest[1..].starts_with(|letter: char| letter.is_ascii_digit() || letter == '+' || letter == '-');
        if has_exponent || self.rest.starts_with(['.', '!', '#']) {
            return self.wrong("mote_basic has only whole numbers. Calculate in tenths or hundredths");
        }
        if self.rest.starts_with('%') {
            return self.wrong(format!("`{digits}%` is {SIXTEEN_BITS}"));
        }
        if self.rest.starts_with(|letter: char| letter.is_ascii_alphabetic() || letter == '_') {
            return self.wrong(format!("a letter follows directly after the number {digits}"));
        }
        self.take_letter('&');
        // `parse` reads a number from text. It fails if the number does not fit into 32 bits.
        match digits.parse::<u32>() {
            Ok(value) if value <= i32::MAX as u32 => Ok(Token::Number(value as i32)),
            Ok(value) if value == i32::MIN.unsigned_abs() => Ok(Token::Smallest),
            _ => self.wrong(format!("{digits} is too large. Numbers go up to 2147483647")),
        }
    }

    /// `&hff`, `&o17` or `&b101`
    fn other_base(&mut self) -> Result<Token, Complaint> {
        self.take_letter('&');
        let word = self.take(|letter| letter.is_ascii_alphanumeric()).to_lowercase();
        let (base, digits) = match word.chars().next() {
            Some('h') => (16, &word[1..]),
            Some('o') => (8, &word[1..]),
            Some('b') => (2, &word[1..]),
            _ => return self.wrong("`&` begins a number such as `&hff` or `&b101`"),
        };
        let value = match u32::from_str_radix(digits, base) {
            Ok(value) => value,
            Err(_) => return self.wrong(format!("`&{word}` is not a number of 32 bits")),
        };
        let long = self.take_letter('&');
        if !long && (0x8000..=0xffff).contains(&value) {
            return self.wrong(format!(
                "QuickBASIC takes `&{word}` for {}. Write that, or `&{word}&` for {value}",
                value as i32 - 0x1_0000
            ));
        }
        Ok(Token::Number(value as i32))
    }

    /// `"moisture"`. Two quotes inside a text stand for one: `"{""moisture"": 5}"`.
    fn text(&mut self) -> Result<Token, Complaint> {
        let mut text = String::new();
        self.take_letter('"');
        loop {
            text.push_str(self.take(|letter| letter != '"'));
            if !self.take_letter('"') {
                return self.wrong("the text has no closing quote");
            }
            if !self.take_letter('"') {
                break;
            }
            text.push('"');
        }
        if text.len() > 255 {
            return self.wrong("a text can have 255 letters");
        }
        Ok(Token::Text(text))
    }
}

fn is_blank_or_comment(text: &str) -> bool {
    let text = text.trim();
    text.is_empty() || text.starts_with('\'')
}

/// How a token is named in a complaint.
pub fn describe(token: &Token) -> String {
    match token {
        Token::Word(word) => format!("`{word}`"),
        Token::Number(number) => format!("the number {number}"),
        Token::Smallest => String::from("the number 2147483648"),
        Token::Text(text) => format!("the text \"{text}\""),
        Token::Sign(sign) => format!("`{sign}`"),
        Token::LineEnd => String::from("the end of the line"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tokens of a text, or the complaint about it.
    fn tokens(text: &str) -> Result<Vec<Token>, String> {
        let mut source = Source::default();
        let files = |name: &str| match name {
            "one.bas" => Some(String::from("x = 1\n")),
            "loop.bas" => Some(String::from("'$include: 'loop.bas'\n")),
            _ => None,
        };
        match source.add("test.bas", text, &files) {
            Ok(()) => Ok(source.lexemes.into_iter().map(|lexeme| lexeme.token).collect()),
            Err(complaint) => Err(complaint.text),
        }
    }

    fn word(text: &str) -> Token {
        Token::Word(String::from(text))
    }

    /// Check that a text is refused, with a reason that mentions `part`.
    fn refused(text: &str, part: &str) {
        match tokens(text) {
            Ok(tokens) => panic!("{text} was accepted: {tokens:?}"),
            Err(reason) => assert!(reason.contains(part), "{text}: {reason}"),
        }
    }

    #[test]
    #[rustfmt::skip]
    fn words_numbers_texts_and_signs() {
        assert_eq!(
            tokens("Total=total+5 ' one more\r\n\n10 ? \"Hi there\";x&<=&hFF"),
            Ok(vec![
                word("total"), Token::Sign("="), word("total"), Token::Sign("+"), Token::Number(5), Token::LineEnd,
                Token::Number(10), word("print"), Token::Text(String::from("Hi there")), Token::Sign(";"),
                word("x"), Token::Sign("<="), Token::Number(255), Token::LineEnd,
            ])
        );
    }

    #[test]
    fn a_name_may_have_several_dots() {
        assert_eq!(tokens("oled.ssd1306.flush"), Ok(vec![word("oled.ssd1306.flush"), Token::LineEnd]));
        refused("adc. = 5", "a dot too many");
        refused("adc..read = 5", "a dot too many");
    }

    #[test]
    fn a_line_can_go_on_in_the_next_one() {
        assert_eq!(
            tokens("x = _ ' the rest follows\n 5"),
            Ok(vec![word("x"), Token::Sign("="), Token::Number(5), Token::LineEnd])
        );
    }

    #[test]
    fn numbers_at_the_limits() {
        assert_eq!(tokens("2147483647 2147483648"), Ok(vec![Token::Number(i32::MAX), Token::Smallest, Token::LineEnd]));
        assert_eq!(
            tokens("&hffffffff &h8000& &b101 &o17"),
            Ok(vec![Token::Number(-1), Token::Number(32768), Token::Number(5), Token::Number(15), Token::LineEnd,])
        );
        refused("x = 2147483649", "too large");
        refused("x = &h100000000", "32 bits");
        refused("x = &hffff", "for -1. Write that, or `&hffff&` for 65535");
        refused("x = 1.5", "whole numbers");
        refused("x = .5", "whole numbers");
        refused("x = 1e3", "whole numbers");
        refused("x = 5%", "leave the `%` out");
        refused("x = 12abc", "directly after the number 12");
    }

    #[test]
    #[rustfmt::skip]
    fn instructions_to_the_translator() {
        assert_eq!(
            tokens("' $INCLUDE:'one.bas' ' first\ny = 2 : rem $include: 'one.bas'"),
            Ok(vec![
                word("x"), Token::Sign("="), Token::Number(1), Token::LineEnd,
                word("y"), Token::Sign("="), Token::Number(2), Token::Sign(":"), Token::LineEnd,
                word("x"), Token::Sign("="), Token::Number(1), Token::LineEnd,
            ])
        );
        assert_eq!(tokens("' $5 a piece"), Ok(vec![]));
        refused("'$include: 'two.bas'", "no file `two.bas`");
        refused("'$include: 'loop.bas'", "over and over");
        refused("'$include: two.bas", "write it as");
        refused("'$stab: adc.read 999", "not an instruction");
        refused("'$stub adc.read 999", "colon");
        refused("'$stub: adc.read", "write it as");
        refused("'$stub: adc.read 40000", "32767");
    }

    #[test]
    fn what_quickbasic_has_and_a_sensor_does_not() {
        refused("a$ = \"x\"", "text variable");
        refused("a% = 1", "16 bits");
        refused("a! = 1", "fraction");
        refused("print \"no end", "closing quote");
        refused("x = 5 @ 3", "`@` does not belong here");
    }
}
