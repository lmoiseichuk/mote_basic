//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! `mote files`: the flash of a sensor in a file of the PC, to look into it and to put files there.

use crate::flash::{Chip, Memory, CHIPS};
use crate::load::load;
use mote_machine::program::Program;
use mote_modules::files::{File, Files, Flash, CHANGE, SUPERBLOCKS};
use mote_modules::programs::{self, LETTERS};

/// The memory for programs. No chip has more, so here everything fits.
const CELLS: usize = 32_768;

/// Whether these bytes are the flash of a sensor, and of which one: the superblocks tell. One of them may be damaged.
///
/// Of chips with the same flash this gives the first in the list, the one with less memory. What runs there runs on all.
pub fn recognise(bytes: &[u8]) -> Option<Memory> {
    for chip in CHIPS {
        if let Some(chip) = chip.with_size(bytes.len()) {
            let files = Files::new(Memory::with(chip, bytes.to_vec()), CELLS);
            // Without any good superblock two empty ones were written, and then this was something else.
            if files.flash().erased[..SUPERBLOCKS].iter().sum::<u32>() < 2 {
                return Some(files.into_flash());
            }
        }
    }
    None
}

/// `mote files sensor.files --chip ch32v003 boot=boot.bas main=plant.bas:1024 data=40`
pub fn command(file: &str, words: &[&str]) -> Result<(), String> {
    let (chip, wishes) = wishes(words)?;
    let files = match (std::fs::read(file), chip) {
        (Ok(bytes), _) => match recognise(&bytes) {
            Some(flash) => Files::new(flash, CELLS),
            None => return Err(format!("{file} is not the flash of a sensor")),
        },
        (Err(error), _) if wishes.is_empty() => return Err(format!("{file}: {error}")),
        (Err(_), chip) => empty(chip.unwrap_or(CHIPS[0])),
    };
    let files = with_wishes(files, &wishes)?;
    if !wishes.is_empty() {
        save(file, files.flash())?;
    }
    print!("{}", list(&files));
    Ok(())
}

/// The files of a chip that has none yet.
pub fn empty(chip: Chip) -> Files<Memory> {
    Files::new(Memory::new(chip), CELLS)
}

/// A file's name, and what it gets.
type Wish<'a> = (&'a str, &'a str);

/// The chip, if there is one in the command, and all words such as `main=plant.bas`.
pub fn wishes<'a>(words: &[&'a str]) -> Result<(Option<Chip>, Vec<Wish<'a>>), String> {
    let mut chip = None;
    let mut wishes = Vec::new();
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        match (*word, word.split_once('=')) {
            ("--chip", _) => chip = Some(chip_by_name(rest.next().unwrap_or(&""))?),
            (_, Some(wish)) => wishes.push(wish),
            _ => return Err(format!("`{word}` should be a name with what it gets, such as main=plant.bas")),
        }
    }
    Ok((chip, wishes))
}

pub fn with_wishes(mut files: Files<Memory>, wishes: &[Wish]) -> Result<Files<Memory>, String> {
    for (name, what) in wishes {
        files = put(files, name, what)?;
    }
    Ok(files)
}

/// Write the flash into its file.
pub fn save(file: &str, flash: &Memory) -> Result<(), String> {
    match std::fs::write(file, flash.bytes()) {
        Ok(()) => Ok(()),
        Err(error) => Err(format!("{file}: {error}")),
    }
}

/// How many files there can be: as many as the list has places, or as there are pages. Every file has at least one page,
/// and the list and its backup have two.
pub fn most(chip: Chip) -> usize {
    empty(chip).entries().count().min(chip.size / chip.page_size - SUPERBLOCKS)
}

/// `mote chips`: what `--chip` stands for.
pub fn chips() -> String {
    let mut text = String::from("chip      bytes for a program  bytes of flash  in a page  files at most\n");
    for chip in CHIPS {
        // The firmware of most chips has a part of this flash.
        let flash = if chip.is_behind_firmware { chip.end() } else { chip.size };
        let (memory, page, files) = (chip.numbers * 4, chip.page_size, most(*chip));
        text.push_str(&format!("{:8}  {memory:19}  {flash:14}  {page:9}  {files:13}\n", chip.name));
    }
    text
}

pub fn chip_by_name(name: &str) -> Result<Chip, String> {
    for chip in CHIPS {
        if chip.name == name {
            return Ok(*chip);
        }
    }
    let names: Vec<&str> = CHIPS.iter().map(|chip| chip.name).collect();
    Err(format!("--chip needs one of these: {}. `mote chips` shows what they have", names.join(", ")))
}

/// Put one file there: a program, room for numbers, or nothing.
fn put(mut files: Files<Memory>, name: &str, what: &str) -> Result<Files<Memory>, String> {
    if name.is_empty() || name.len() > LETTERS {
        return Err(format!("`{name}` is no name for a file: it can have 1 to {LETTERS} letters"));
    }
    let file = programs::name(name.as_bytes());
    let page_size = files.flash().page_size();
    let good = if what.is_empty() {
        files.delete(file)
    } else if let Ok(numbers) = what.parse::<usize>() {
        files.delete(file);
        files.save(file, (numbers * 4).div_ceil(page_size), &[])
    } else {
        // Behind the file's name there may be the bytes to allocate.
        let (what, allocated) = match what.rsplit_once(':') {
            Some((file, number)) if number.parse::<usize>().is_ok() => (file, number.parse().unwrap_or(0_usize)),
            _ => (what, 0),
        };
        let bytes = bytes_of(what)?;
        files.save(file, allocated.div_ceil(page_size), &bytes)
    };
    if !good {
        return Err(format!("`{name}` finds no room, or there is no such file"));
    }
    Ok(files)
}

/// A translated program or a change as it is, and BASIC translated.
fn bytes_of(file: &str) -> Result<Vec<u8>, String> {
    match std::fs::read(file) {
        Ok(bytes) if bytes.first() == Some(&CHANGE) => Ok(bytes),
        _ => Ok(load(file)?.bytes),
    }
}

/// What is there, one line for each file.
pub fn list(files: &Files<Memory>) -> String {
    let flash = files.flash();
    let page_size = flash.page_size();
    let pages = flash.bytes().len() / page_size;
    let chips: Vec<&str> = CHIPS.iter().filter(|chip| chip.is_like(flash.chip)).map(|chip| chip.name).collect();
    let mut text = format!("{}: {pages} pages of {page_size} bytes\n", chips.join(" or "));
    text.push_str("file      first page  pages  bytes used\n");
    let mut line = |name: &str, first: usize, pages: usize, length: usize, what: &str| {
        text.push_str(&format!("{name:<8}  {first:>10}  {pages:>5}  {length:>10}  {what}\n"));
    };
    let mut free = pages - SUPERBLOCKS;
    line("(list)", 0, SUPERBLOCKS, 0, "the superblock and its backup");
    for entry in files.entries() {
        let file = files.file(entry);
        if file.exists() {
            let letters = files.name(entry).to_le_bytes();
            let name = String::from_utf8_lossy(&letters);
            line(name.trim_end_matches('\0'), file.first_page(), file.pages(), file.length(), &what(files, file));
            free = free.saturating_sub(file.pages());
        }
    }
    text.push_str(&format!("{:<8}  {:>10}  {free:>5}\n", "(free)", ""));
    text
}

/// A program, a change, or the numbers.
fn what(files: &Files<Memory>, file: File<u64>) -> String {
    let bytes = files.from(file.first_page()).get(..file.length()).unwrap_or(&[]);
    if let Ok(program) = Program::open(bytes) {
        return format!("program {:08x}", program.identity());
    }
    if bytes.first() == Some(&CHANGE) {
        return String::from("a change to a program");
    }
    if bytes.is_empty() {
        return String::from("empty");
    }
    // `chunks_exact` cuts the bytes into pieces of four and leaves out a shorter rest.
    let numbers = bytes.chunks_exact(4).map(|word| i32::from_le_bytes([word[0], word[1], word[2], word[3]]));
    let words: Vec<String> = numbers.take(12).map(|number| number.to_string()).collect();
    let more = if file.length() > 48 { " ..." } else { "" };
    format!("numbers {}{more}", words.join(" "))
}
