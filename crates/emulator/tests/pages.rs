//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The pages for people must say the same as the code.

use mote_emulator::board::{Board, Style};
use mote_emulator::files::{chips, empty, list, with_wishes};
use mote_emulator::flash::CHIPS;
use mote_emulator::image::used;
use mote_emulator::run::{run, Limits};
use mote_machine::function::{Argument, FUNCTIONS};
use mote_machine::instruction as code;
use mote_machine::program::{self, Program};
use mote_modules::files::{Flash, SUPERBLOCKS};
use mote_translator::translate;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const README: &str = include_str!("../../../README.md");
const BENCHMARKS: &str = include_str!("../../../benchmarks/README.md");
const BYTECODE: &str = include_str!("../../../doc/bytecode.md");
const FILES: &str = include_str!("../../../doc/files.md");
const FIRMWARE: &str = include_str!("../../../doc/firmware.md");
const LANGUAGE: &str = include_str!("../../../doc/language.md");
const PINMAP: &str = include_str!("../../../doc/pinmap.md");
/// All pages, with their places in the repository.
const PAGES: &[(&str, &str)] = &[
    ("README.md", README),
    ("benchmarks/README.md", BENCHMARKS),
    ("examples/README.md", EXAMPLES),
    ("doc/bytecode.md", BYTECODE),
    ("doc/files.md", FILES),
    ("doc/firmware.md", FIRMWARE),
    ("doc/language.md", LANGUAGE),
    ("doc/pinmap.md", PINMAP),
];
const EXAMPLES: &str = include_str!("../../../examples/README.md");
const INSTRUCTIONS: &str = include_str!("../../machine/src/instruction.rs");
const WORDS: &str = include_str!("../../translator/src/words.rs");
const PLANT: &str = include_str!("../../../examples/plant.bas");

/// The cells of all table rows of a page. Lines of other kinds are passed over.
fn rows(page: &str) -> Vec<Vec<&str>> {
    let mut rows = Vec::new();
    for line in page.lines() {
        if let Some(line) = line.strip_prefix('|') {
            rows.push(line.trim_end_matches('|').split('|').map(|cell| cell.trim().trim_matches('`')).collect());
        }
    }
    rows
}

/// The rows of the table whose first line begins with this cell, and that line itself.
fn table<'a>(page: &'a str, first: &str) -> Vec<Vec<&'a str>> {
    let begin = page.find(&format!("\n| {first} |")).unwrap_or_else(|| panic!("no table `{first}`"));
    let rest = &page[begin + 1..];
    let mut rows = rows(&rest[..rest.find("\n\n").unwrap_or(rest.len())]);
    rows.remove(1); // the line `|---|---|` under the first one
    rows
}

/// The names of the files in a folder, without their endings. Folders in it do not count.
fn files(folder: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            names.push(path.file_stem().unwrap().to_string_lossy().into_owned());
        }
    }
    names.sort();
    names
}

/// The list of names that the examples use. No other file is there.
fn list_of_names(file: &str) -> Option<String> {
    match file {
        "names.txt" => Some(String::from(include_str!("../../../examples/names.txt"))),
        _ => None,
    }
}

/// What a program prints with so much memory, and how many instructions it takes.
fn run_with(source: &str, cells: usize) -> (String, usize) {
    let translation = match translate("benchmark.bas", source, &list_of_names) {
        Ok(translation) => translation,
        Err(complaint) => panic!("{complaint}"),
    };
    let mut output = Vec::new();
    let mut board = Board::new(&mut output);
    board.style = Style::Plain;
    let program = Program::open(&translation.bytes).ok().unwrap();
    let outcome = run(&program, &mut board, &Limits { cells, ..Limits::default() }).unwrap();
    (String::from_utf8(output).unwrap(), outcome.instructions as usize)
}

/// Every instruction has its row on the page, and every byte its meaning.
#[test]
fn the_page_has_all_instructions() {
    // The names and numbers from the source: `pub const LESS: u8 = 0x28 + 1;`
    let mut wanted = BTreeMap::new();
    for line in INSTRUCTIONS.lines() {
        let Some(line) = line.strip_prefix("pub const ") else { continue };
        let Some((name, value)) = line.trim_end_matches(';').split_once(": u8 = 0x") else { continue };
        let (base, more) = value.split_once(" + ").unwrap_or((value, "0"));
        let number = u8::from_str_radix(base, 16).unwrap() + more.parse::<u8>().unwrap();
        wanted.insert(name, number);
    }
    // These are no instructions, and the others have no number of their own.
    let rows_begin = wanted.remove("ROWS").unwrap();
    assert_eq!((rows_begin, wanted.remove("PAIRS").unwrap()), (code::ROWS, code::PAIRS));
    let name_of = |number: u8| wanted.iter().find(|(_, other)| **other == number).map(|(name, _)| *name).unwrap();

    // The instructions themselves: code, name, what stands behind it, what it does.
    let mut on_page = Vec::new();
    for row in rows(BYTECODE) {
        let [number, name, behind, _] = row[..] else { continue };
        if !wanted.contains_key(name) || number.contains(" to ") {
            continue;
        }
        let code = wanted[name];
        assert_eq!(number, format!("{code:02x}"), "{name}");
        // Each operand has one byte, or as many as the number in brackets says. `letters` come on top.
        let mut length = 0;
        for operand in behind.split(", ").filter(|operand| !operand.is_empty() && *operand != "letters") {
            length += match operand.split_once(" (") {
                Some((_, bytes)) => bytes.trim_end_matches(')').parse().unwrap(),
                None => 1,
            };
        }
        let operand = usize::from((code::TEXT..=code::ELEMENT).contains(&code));
        assert_eq!(code::bytes_behind(code) + operand, length, "{name}");
        on_page.push(code);
    }
    // All of them, in the order of their numbers.
    let mut all: Vec<u8> = wanted.values().copied().filter(|code| *code < code::ROWS).collect();
    all.sort_unstable();
    assert_eq!(on_page, all);

    // The rows of eight bytes with one instruction.
    let mut in_code = Vec::new();
    for first in (code::ROWS..code::PAIRS).step_by(8) {
        let (instruction, operand) = code::from_row(first);
        in_code.push(format!(
            "{first:02x} to {:02x} | {} | {operand} to {}",
            first + 7,
            name_of(instruction),
            operand + 7
        ));
    }
    let on_page: Vec<_> = table(BYTECODE, "one instruction")[1..].iter().map(|row| row[..3].join(" | ")).collect();
    assert_eq!(on_page, in_code);

    // And those with two. In one of them, all eight bytes have a different instruction or operand.
    let mut in_code = Vec::new();
    for first in (code::PAIRS..=255).step_by(8) {
        let halves = |at: usize| {
            let (from, to) = (code::both(first)[at], code::both(first + 7)[at]);
            let text = |byte: u8| match byte {
                code::ROWS.. => {
                    let (instruction, operand) = code::from_row(byte);
                    (name_of(instruction), operand.to_string())
                }
                _ => (name_of(byte), String::new()),
            };
            let ((name, operand), (last_name, last_operand)) = (text(from), text(to));
            match (name == last_name, operand == last_operand) {
                (true, true) => format!("{name} {operand}"),
                (true, false) => format!("{name} {operand} to {last_operand}"),
                (false, _) => format!("{name} to {last_name}"),
            }
        };
        let (one, two) = (halves(0), halves(1));
        in_code.push(format!("{first:02x} to {:02x} | {} | {}", first.wrapping_add(7), one.trim(), two.trim()));
    }
    let on_page: Vec<_> =
        table(BYTECODE, "two instructions")[1..].iter().map(|row| row[..3].join(" | ").replace('`', "")).collect();
    assert_eq!(on_page, in_code);
}

/// What one program may have, on the page and in the code.
#[test]
fn the_page_has_the_limits() {
    let at_most = |count: usize, of: &str| assert!(BYTECODE.contains(&format!("\n| {count} | {of}")), "{of}");
    at_most(code::VARIABLES, "variables outside");
    at_most(code::Size::LIMITS.own, "parameters and variables in one procedure");
    at_most(code::Size::LIMITS.arguments, "parameters of one procedure");
    at_most(code::Size::LIMITS.depth, "values on the stack at once in one procedure");
    at_most(program::ARRAYS, "arrays");
    at_most(program::STUBS, "stubs other than 0");
}

#[test]
fn the_page_has_all_device_functions() {
    let on_page: Vec<_> = table(BYTECODE, "number")[1..].iter().map(|row| row.join(" | ")).collect();
    let mut in_code = Vec::new();
    for description in FUNCTIONS {
        let mut arguments = Vec::new();
        for argument in description.arguments {
            arguments.push(match argument {
                Argument::Number => "number",
                Argument::Text => "text",
                Argument::File => "file",
                Argument::Name => "name",
            });
        }
        let gives_value = if description.gives_value { "yes" } else { "no" };
        let (number, name, arguments) = (description.function, description.name, arguments.join(", "));
        in_code.push(format!("{number:02x} | {name} | {arguments} | {gives_value}"));
    }
    assert_eq!(on_page, in_code);
}

/// The page shows the stored listing, and another test looks after that one.
#[test]
fn the_page_shows_the_example_as_it_is() {
    let (_, example) = BYTECODE.split_once("\n## An example\n").unwrap();
    let listing = example.split("```").nth(1).unwrap();
    assert_eq!(listing.trim_start(), include_str!("../../../examples/bytecode/plant.txt"));
}

/// The README shows `mote` at work. This starts the real command with the same words.
#[test]
fn the_readme_shows_the_command_as_it_is() {
    // The page has the program without the comment at its beginning, which ends with the first empty line.
    let (_, program) = PLANT.split_once("\n\n").unwrap();
    assert!(README.contains(program));
    let (_, shown) = README.split_once("\n$ tools/linux64/mote ").unwrap();
    let (arguments, shown) = shown.split("```").next().unwrap().split_once('\n').unwrap();
    // Cargo tells a test where the finished command is, and `../..` is the top folder of the repository.
    let mut command = Command::new(env!("CARGO_BIN_EXE_mote"));
    command.args(arguments.split(' ')).current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let result = command.output().unwrap();
    let mut output = String::from_utf8(result.stdout).unwrap();
    output.push_str(&String::from_utf8(result.stderr).unwrap());
    assert_eq!(shown, output);
}

/// The table of words on the language page has the lists of the translator, in the same order.
#[test]
fn the_language_page_has_all_words() {
    let mut in_code: Vec<Vec<&str>> = Vec::new();
    for list in WORDS.split(": &[&str] = &[").skip(1) {
        // Between the quotes stand the words, so they are every second piece.
        in_code.push(list.split("];").next().unwrap().split('"').skip(1).step_by(2).collect());
    }
    let (_, table) = LANGUAGE.split_once("\n## The words\n").unwrap();
    let mut on_page: Vec<Vec<&str>> = Vec::new();
    for line in table.lines().filter(|line| line.contains(" | `")) {
        let (_, words) = line.split_once(" | `").unwrap();
        on_page.push(words.trim_end_matches("` |").split("` `").collect());
    }
    assert_eq!(in_code.len(), 5);
    assert_eq!(on_page, in_code);
}

/// Whoever writes a program finds every device function on the language page.
#[test]
fn the_language_page_has_all_device_functions() {
    for description in FUNCTIONS {
        // The three parts of `print` have no name of their own in BASIC. `run` is a word of the language.
        let name = description.name.trim_end_matches(" program");
        if !name.starts_with("print") {
            assert!(LANGUAGE.contains(&format!("\n| `{name}")), "{name}");
        }
    }
}

/// Every module of a firmware has its row on the firmware page, and can be chosen by that name.
#[test]
fn the_firmware_page_has_all_modules() {
    let ports = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports");
    let mut modules = Vec::new();
    for port in ["ch32", "esp32c6"] {
        let settings = std::fs::read_to_string(ports.join(port).join("Cargo.toml")).unwrap();
        for module in files(&ports.join(port).join("src/modules")) {
            assert!(settings.contains(&format!("\n{module} = [")), "{port}: {module} is no feature");
            modules.push(module);
        }
    }
    modules.sort();
    modules.dedup();
    let mut on_page: Vec<_> = table(FIRMWARE, "feature")[1..].iter().map(|row| row[0]).collect();
    on_page.sort();
    assert_eq!(on_page, modules);
    // The table of sizes has a row for each module of the CH32 chips. Two rows more count several modules together.
    let sizes = table(FIRMWARE, "bytes of flash");
    for module in files(&ports.join("ch32/src/modules")) {
        assert!(sizes.iter().any(|row| row[0] == module), "{module} has no size");
    }
}

/// Every chip has its column, with the numbers that stand in its source.
#[test]
fn the_firmware_page_has_all_chips() {
    let ports = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports");
    let chips = files(&ports.join("ch32/chips"));
    // The flash of each chip as `mote` knows it.
    let numbers = |cell: &str| cell.split(' ').next().unwrap().replace(',', "").parse::<usize>().unwrap();
    let in_table = table(FIRMWARE, "for a program");
    for (name, cell) in in_table[0].iter().zip(&in_table[2]).skip(1) {
        let chip = CHIPS.iter().find(|chip| chip.name == name.to_lowercase().replace('-', "")).unwrap();
        assert_eq!(numbers(cell), if chip.is_behind_firmware { chip.end() } else { chip.size }, "{name}");
    }
    let on_page = |row: &[&str]| {
        let mut names: Vec<_> = row[1..].iter().map(|name| name.to_lowercase()).collect();
        names.sort();
        names
    };
    assert_eq!(on_page(&table(FIRMWARE, "bytes of flash")[0]), chips);
    let rows = table(FIRMWARE, "for a program");
    assert_eq!(on_page(&rows[0]), [&chips[..], &["esp32-c6".to_string()]].concat());
    for (column, chip) in rows[0].iter().enumerate().skip(1) {
        let source = match chip.to_lowercase().as_str() {
            "esp32-c6" => ports.join("esp32c6/src/main.rs"),
            name => ports.join(format!("ch32/src/chips/{name}.rs")),
        };
        let source = std::fs::read_to_string(source).unwrap().replace('_', "");
        let wanted = format!("const NUMBERS: usize = {};", rows[1][column].replace(',', ""));
        assert!(source.contains(&wanted), "{chip}: {wanted}");
    }
}

/// How much room each chip has, calculated again from the size of its firmware and its pages.
#[test]
fn the_readme_has_the_room_on_every_chip() {
    let rows = table(README, "room on the chip");
    assert_eq!(rows.len() - 1, CHIPS.len());
    let firmware = table(FIRMWARE, "bytes of flash");
    let all_modules = firmware.iter().find(|row| row[0].starts_with("all but")).unwrap();
    // 9,216 bytes are `9 KB`, and 8,704 are `8.5 KB`.
    let bytes = |cell: &str| {
        let number = cell.trim_start_matches("up to ").trim_end_matches(" KB").replace(',', "");
        (number.parse::<f64>().unwrap() * 1024.0) as usize
    };
    for row in &rows[1..] {
        let chip = CHIPS.iter().find(|chip| chip.name == row[0].to_lowercase().replace('-', "")).unwrap();
        // On a CH32 the files begin with the next page behind the firmware.
        let pages = match firmware[0].iter().position(|name| *name == row[0]) {
            Some(column) => {
                let firmware = all_modules[column].replace(',', "").parse::<usize>().unwrap();
                (chip.end() - firmware) / chip.page_size
            }
            None => chip.size / chip.page_size,
        } - SUPERBLOCKS;
        assert_eq!(bytes(row[1]), pages * chip.page_size, "{}: flash for files", row[0]);
        let half = pages / 2 * chip.page_size;
        assert_eq!(bytes(row[2]), half.min(0x10000), "{}: a program", row[0]);
        assert_eq!(bytes(row[3]), chip.numbers * 4, "{}: memory", row[0]);
    }
}

/// What a benchmark costs, measured again: how many instructions it takes, and how many lines and bytes it has.
#[test]
fn the_benchmark_page_has_the_right_numbers() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let number = |cell: &str| cell.replace(',', "").parse::<usize>().unwrap();
    // The first column of this table has links, such as [`fib`](fib.bas).
    let programs = table(BENCHMARKS, "program");
    assert_eq!(programs.len(), 5);
    for row in &programs[1..] {
        let file = row[0].split_once("](").unwrap().1.trim_end_matches(')');
        let source = std::fs::read_to_string(repository.join("benchmarks").join(file)).unwrap();
        assert_eq!(number(row[2]), run_with(&source, 32_768).1, "{file}");
    }
    // Behind the programs come a row with the sums, and one with how many times as large native code is.
    let sizes = table(BENCHMARKS, "in bytes");
    let (names, last) = sizes[1..].split_at(sizes.len() - 3);
    let mut wanted: Vec<_> = ["fib", "list_build", "method_call", "binary_trees"].map(String::from).to_vec();
    // plant_with_numbers.bas is plant.bas once more, and boot.bas does what native code cannot: it changes programs.
    wanted.extend(
        files(&repository.join("examples"))
            .into_iter()
            .filter(|name| !["plant_with_numbers", "boot", "names", "README"].contains(&name.as_str())),
    );
    assert_eq!(names.iter().map(|row| row[0]).collect::<Vec<_>>(), wanted);
    let mut sums = [0; 6];
    for (index, row) in names.iter().enumerate() {
        let folder = if index < 4 { "benchmarks" } else { "examples" };
        let source = std::fs::read_to_string(repository.join(folder).join(format!("{}.bas", row[0]))).unwrap();
        // Lines with something in them besides a comment, as in benchmarks/native/sizes.sh.
        let mut lines = Vec::new();
        for line in source.lines() {
            let comment = line.match_indices('\'').find(|(at, _)| !line[at + 1..].starts_with('$'));
            let line = comment.map_or(line, |(at, _)| &line[..at]).trim_end();
            if !line.is_empty() {
                lines.push(line);
            }
        }
        let text = lines.iter().map(|line| line.len() + 1).sum::<usize>();
        let bytecode = translate(row[0], &source, &list_of_names).unwrap().bytes.len();
        // `sizes.sh --page` brings all of them up to date.
        assert_eq!([number(row[1]), number(row[2]), number(row[3])], [lines.len(), text, bytecode], "{}", row[0]);
        for (sum, cell) in sums.iter_mut().zip(&row[1..]) {
            *sum += number(cell);
        }
    }
    // The README has one of them as an example.
    let row = names.iter().find(|row| row[0] == "irrigation").unwrap();
    let example = format!("[`irrigation.bas`](examples/irrigation.bas), {} lines | {} |", row[1], row[3]);
    assert!(README.contains(&example), "{example}");
    assert_eq!(last[0][1..].iter().map(|cell| number(cell)).collect::<Vec<_>>(), sums);
    for (cell, native) in last[1][4..].iter().zip(&sums[3..]) {
        assert_eq!(*cell, format!("{:.2}", *native as f64 / sums[2] as f64));
    }
}

/// How much a sensor has to do for one measurement, as the README and the page about the bytecode say.
#[test]
fn a_measurement_takes_so_many_instructions() {
    let bytes = translate("plant.bas", PLANT, &list_of_names).unwrap().bytes;
    let count = |sleeps| {
        let mut output = Vec::new();
        let limits = Limits { sleeps, ..Limits::default() };
        run(&Program::open(&bytes).ok().unwrap(), &mut Board::new(&mut output), &limits).unwrap().instructions
    };
    // The first round has no jump back in front of it, so the second one is counted.
    let wanted = format!("{} instructions", count(2) - count(1));
    for (name, page) in [("README.md", README), ("doc/bytecode.md", BYTECODE)] {
        let words: Vec<&str> = page.split_whitespace().collect();
        assert!(words.join(" ").contains(&wanted), "{name}: {wanted}");
    }
}

/// With the constants from the page, the benchmarks fit into the memory of every chip and calculate the same.
#[test]
fn the_benchmarks_fit_into_every_chip() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks");
    let memory = table(FIRMWARE, "for a program");
    let constants = table(BENCHMARKS, "constant");
    for (column, chip) in constants[0].iter().enumerate().skip(2) {
        let place = memory[0].iter().position(|name| name == chip).unwrap();
        let cells = memory[1][place].replace(',', "").parse().unwrap();
        let output = |program: &str| {
            let mut source = std::fs::read_to_string(folder.join(format!("{program}.bas"))).unwrap();
            for row in constants[1..].iter().filter(|row| row[1] == program) {
                // The whole line `const size = 10000` becomes another one.
                let begin = source.find(&format!("const {} = ", row[0])).unwrap();
                let end = begin + source[begin..].find('\n').unwrap();
                source.replace_range(begin..end, &format!("const {} = {}", row[0], row[column]));
            }
            run_with(&source, cells).0
        };
        assert_eq!(output("list_build"), " 49995000 \n", "{chip}");
        for line in output("binary_trees").lines() {
            // The line is about one tree, or it begins with the number of trees. Every tree adds -1.
            let (words, sum) = line.split_once("check:").unwrap();
            let trees = words.split_whitespace().next().unwrap().parse().unwrap_or(1);
            assert_eq!(sum.trim().parse::<i32>().unwrap(), -trees, "{chip}: {line}");
        }
    }
}

/// The drawings are made from the tables. So every wire of a section is in its drawing, and no other one.
#[test]
fn the_drawings_have_the_wires_of_the_tables() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let drawn = |file: &str| {
        let text = std::fs::read_to_string(folder.join(file)).unwrap();
        let mut wires: Vec<_> =
            text.split("<title>").skip(1).map(|rest| rest[..rest.find('<').unwrap()].to_string()).collect();
        wires.sort();
        wires
    };
    let mut all = Vec::new();
    for section in PINMAP.split("\n## ").skip(1) {
        let mut wires = Vec::new();
        for row in rows(section) {
            // The ends of a wire are written as `PART.PIN`.
            if row.len() == 4 && row[0].contains('.') && row[1].contains('.') {
                wires.push(format!("{} to {}", row[0], row[1]));
            }
        }
        if wires.is_empty() {
            continue;
        }
        wires.sort();
        let file = section.split("](").nth(1).unwrap().split(')').next().unwrap();
        assert_eq!(drawn(file), wires, "{file}: run tools/wiring.py");
        all.extend(wires);
    }
    all.sort();
    assert!(all.len() > 20);
    assert_eq!(drawn("wiring.svg"), all, "wiring.svg: run tools/wiring.py");
}

/// No page may show a program that the translator refuses, or about which it has something to say.
#[test]
fn the_programs_on_the_pages_can_be_translated() {
    let mut count = 0;
    for (name, page) in PAGES {
        // Behind every "```basic" stands a program, up to the next "```".
        for piece in page.split("```basic\n").skip(1) {
            let program = piece.split("```").next().unwrap();
            match translate(name, program, &|file| list_of_names(file).or(Some(String::new()))) {
                Ok(translation) => assert!(translation.warnings.is_empty(), "{:?}\n{program}", translation.warnings),
                Err(complaint) => panic!("{complaint}\n{program}"),
            }
            count += 1;
        }
    }
    assert!(count >= 5);
}

/// The page about the examples has a row for each of them.
#[test]
fn the_page_of_the_examples_has_all_of_them() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut on_page: Vec<_> = table(EXAMPLES, "program")[1..]
        .iter()
        .map(|row| row[0].split_once("](").unwrap().1.trim_end_matches(".bas)").to_string())
        .collect();
    on_page.sort();
    let there: Vec<_> =
        files(&folder).into_iter().filter(|name| !["names", "README"].contains(&name.as_str())).collect();
    assert_eq!(on_page, there);
}

/// Every link to a page of this repository, or to a heading on it, leads somewhere.
#[test]
fn the_links_between_the_pages_are_right() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // GitHub makes the anchor of a heading from its words, in small letters and with `-` between them.
    let anchor = |heading: &str| {
        let words = heading.trim_start_matches('#').trim().to_lowercase().replace(' ', "-");
        words.chars().filter(|letter| letter.is_alphanumeric() || *letter == '-' || *letter == '_').collect::<String>()
    };
    let mut count = 0;
    for (name, page) in PAGES {
        for piece in page.split("](").skip(1) {
            let link = piece.split(')').next().unwrap();
            if link.starts_with("https://") {
                continue;
            }
            let (file, wanted) = link.split_once('#').unwrap_or((link, ""));
            // Without a file the link leads to a heading on the same page.
            let place = repository.join(name);
            let target = if file.is_empty() { place } else { place.parent().unwrap().join(file) };
            if target.is_dir() && wanted.is_empty() {
                continue;
            }
            let text = std::fs::read_to_string(&target).unwrap_or_else(|error| panic!("{name}: {link}: {error}"));
            let found = text.lines().any(|line| line.starts_with('#') && anchor(line) == wanted);
            assert!(wanted.is_empty() || found, "{name}: {link}");
            count += 1;
        }
    }
    assert!(count >= 5);
}

/// The page about the files shows a real sensor, and what each chip has for files.
#[test]
fn the_page_about_the_files_is_right() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = |name: &str| repository.join("examples").join(name).to_string_lossy().into_owned();
    let (boot, main) = (example("boot.bas"), example("meter.bas"));
    // The firmware of the example is the one with all modules.
    let sizes = table(FIRMWARE, "bytes of flash");
    let all = sizes.iter().find(|row| row[0].starts_with("all but")).unwrap();
    let chip = CHIPS.iter().find(|chip| chip.name == sizes[0][1].to_lowercase()).unwrap();
    let chip = chip.with_firmware(all[1].replace(',', "").parse().unwrap()).unwrap();
    let wishes = [("boot", boot.as_str()), ("main", main.as_str()), ("data", "15")];
    let files = with_wishes(empty(chip), &wishes).unwrap();
    let length = chip.files_at + used(files.flash()).len();
    let end =
        format!("sensor.bin: {length} bytes for the beginning of the flash, the files begin at {:#x}", chip.files_at);
    let wanted = format!("data=15\n{}{end}\n", list(&files));
    assert!(FILES.contains(&wanted), "{wanted}");
    let in_letters = |bytes: &[u8]| bytes.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().join(" ");
    // Four bytes, and then twelve in each line.
    let (head, entries) = files.flash().bytes()[..chip.page_size].split_at(4);
    let mut lines = vec![in_letters(head)];
    lines.extend(entries.chunks(12).map(in_letters));
    // Behind the bytes of an entry stands its name.
    let begin = FILES.find("```\nf1 01").unwrap() + 4;
    let shown = FILES[begin..].split_once("```").unwrap().0.lines().map(|line| line.split("    ").next().unwrap());
    assert_eq!(shown.collect::<Vec<_>>(), lines);

    assert!(FILES.contains(&format!("$ tools/linux64/mote chips\n{}```", chips())));
}
