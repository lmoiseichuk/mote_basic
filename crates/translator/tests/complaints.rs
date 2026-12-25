//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What the translator refuses and what it warns about, held against `tests/refused.txt` and
//! `tests/warned.txt`.

use mote_translator::translate;

/// The lists of names that the programs in these files ask for: a good one, and some with a mistake.
fn files(name: &str) -> Option<String> {
    let text = match name {
        "names.txt" => "' the usual one\n\n0 battery\n1 moisture\n",
        "others.txt" => "0 temperature",
        "same_number.txt" => "0 battery\n0 moisture",
        "same_name.txt" => "0 battery\n1 battery",
        "too_many.txt" => "255 last\n256 one too many",
        "no_number.txt" => "battery",
        _ => return None,
    };
    Some(String::from(text))
}

/// The translator's words about a program: `12: here should be ...`, one per line.
fn words_about(program: &str, refused: bool) -> String {
    let words = match (translate("", program, &files), refused) {
        (Err(complaint), true) => vec![complaint],
        (Ok(translation), false) => translation.warnings,
        (Err(complaint), false) => vec![format!("refused, and it should not be: {complaint}")],
        (Ok(_), true) => vec![String::from("accepted, and it should not be")],
    };
    // The program has no name here, so every line begins with a colon, which is cut off.
    let lines: Vec<&str> = words.iter().map(|line| line.trim_start_matches(':')).collect();
    lines.join("\n")
}

/// Compare every program of a file with the words behind `mark` below it.
fn check(file: &str, mark: char, refused: bool) {
    let mut wrong = Vec::new();
    // The first piece explains the file.
    for piece in file.split("\n\n").skip(1) {
        let mut program = Vec::new();
        let mut expected = Vec::new();
        for line in piece.trim_end().lines() {
            match line.strip_prefix(mark) {
                Some(words) => expected.push(words.trim_start()),
                None => program.push(line),
            }
        }
        let program = program.join("\n");
        let (expected, words) = (expected.join("\n"), words_about(&program, refused));
        if words != expected {
            wrong.push(format!("{program}\n{mark} {}\n", words.replace('\n', &format!("\n{mark} "))));
        }
    }
    // What is printed has the form of the file, so it can replace the old words there if it is right.
    assert!(wrong.is_empty(), "\n{} different:\n\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn what_is_refused() {
    check(include_str!("../../../tests/refused.txt"), '>', true);
}

/// Of several missing labels, the first one is named. The translator's list of labels has another order every
/// time, so one try would not show much.
#[test]
fn the_first_missing_label_is_named() {
    for _ in 0..50 {
        let words = words_about("if x then goto first else goto second", true);
        assert_eq!(words, "1: there is no label `first` in the main program");
    }
}

#[test]
fn what_is_warned_about() {
    check(include_str!("../../../tests/warned.txt"), '?', false);
}
