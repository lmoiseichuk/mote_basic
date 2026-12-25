//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! `mote image`: the first flash of a sensor. The firmware, the superblocks, boot, main and other files become one file
//! that is written by cable once. After that, everything but the firmware can change over the air.
//!
//! This is the same for every chip, and the firmware does not have to be built again for another boot or main. On a CH32
//! the files begin with the next page behind the firmware, wherever that ends. On an ESP32 the firmware tells how large the
//! flash is.

use crate::files;
use crate::flash::{Chip, Memory};
use crate::load::load;
use mote_modules::esp32::length_of_files;
use mote_modules::files::Flash;

/// What flash without anything in it looks like.
const EMPTY: u8 = 0xff;
/// The first bytes of an ELF file: this is what a compiler makes for a CH32.
const ELF: &[u8] = b"\x7fELF";

/// `mote image firmware sensor.bin --chip ch32v003 boot=boot.bas main=plant.bas data=40`, or with only `plant.bas`
/// behind the chip for a firmware without files.
pub fn command(firmware: &str, output: &str, words: &[&str]) -> Result<(), String> {
    // A single program is a word without `=`, and the name of a chip is none.
    let is_program = |index: usize| !words[index].contains('=') && !words[index].starts_with("--");
    let program = (0..words.len()).find(|index| is_program(*index) && (*index == 0 || words[index - 1] != "--chip"));
    let mut words = words.to_vec();
    let program = program.map(|index| words.remove(index));
    let (chip, wishes) = files::wishes(&words)?;
    let chip = match chip {
        Some(chip) => chip,
        None => return Err(String::from("--chip has to say for which chip the firmware is")),
    };
    let bytes = match std::fs::read(firmware) {
        Ok(bytes) => bytes,
        Err(error) => return Err(format!("{firmware}: {error}")),
    };
    let (image, chip) = match with_chip(&bytes, chip) {
        Ok(found) => found,
        Err(error) => return Err(format!("{firmware}: {error}")),
    };
    let image = match program {
        Some(_) if !wishes.is_empty() => {
            return Err(String::from("either one program, or names with what they get, such as main=plant.bas"))
        }
        Some(program) => together(image, chip, &load(program)?.bytes)?,
        None => {
            let files = files::with_wishes(files::empty(chip), &wishes)?;
            print!("{}", files::list(&files));
            together(image, chip, used(files.flash()))?
        }
    };
    if let Err(error) = std::fs::write(output, &image) {
        return Err(format!("{output}: {error}"));
    }
    let what = if program.is_some() { "the program begins" } else { "the files begin" };
    println!("{output}: {} bytes for the beginning of the flash, {what} at {:#x}", image.len(), chip.files_at);
    Ok(())
}

/// The firmware as it lies in the flash, and the chip with the place that this firmware leaves for the files.
pub fn with_chip(firmware: &[u8], chip: Chip) -> Result<(Vec<u8>, Chip), String> {
    let error = match (chip.is_behind_firmware, firmware.starts_with(ELF)) {
        (false, false) => match chip.with_size(length_of_files(firmware)) {
            Some(chip) => return Ok((firmware.to_vec(), chip)),
            None => "this does not begin with a boot loader: espflash save-image --merge puts one there",
        },
        (true, true) => {
            let image = from_elf(firmware, chip)?;
            match chip.with_firmware(image.len()) {
                Some(chip) => return Ok((image, chip)),
                None => "this firmware leaves no room for a program",
            }
        }
        // Only there it is certain where the firmware ends.
        (true, false) => "for this chip it has to be the file that `cargo build` makes",
        (false, true) => {
            "the firmware for an ESP32 first needs its boot loader and its partitions: espflash save-image --merge"
        }
    };
    Err(String::from(error))
}

/// The files up to the last page that is used. What is behind it in the flash does not matter.
pub fn used(files: &Memory) -> &[u8] {
    let used = files.bytes().iter().rposition(|byte| *byte != EMPTY).map_or(0, |last| last + 1);
    &files.bytes()[..used.next_multiple_of(files.chip.page_size)]
}

/// The firmware with these bytes where the files begin.
pub fn together(mut image: Vec<u8>, chip: Chip, bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() > chip.size {
        return Err(format!("the program is too long, there are {} bytes for it", chip.size));
    }
    let end = chip.files_at + bytes.len();
    if image.len() < end {
        image.resize(end, EMPTY);
    }
    if image[chip.files_at..].iter().take(chip.size).any(|byte| *byte != EMPTY) {
        return Err(format!("there is something in the place of the files, at {:#x}", chip.files_at));
    }
    image[chip.files_at..end].copy_from_slice(bytes);
    Ok(image)
}

/// Put the pieces of an ELF file where they belong in the flash.
///
/// The file has a list of its pieces: 32 bytes for each one, with the place in the file, the place in the flash and the
/// length.
fn from_elf(elf: &[u8], chip: Chip) -> Result<Vec<u8>, String> {
    // Every number in it has the lowest byte first. What is not there reads as 0.
    let number = |at: usize, bytes: usize| {
        elf.iter().skip(at).take(bytes).rev().fold(0, |number, byte| number << 8 | usize::from(*byte))
    };
    let (list, length, count) = (number(28, 4), number(42, 2), number(44, 2));
    let mut image = Vec::new();
    for piece in (0..count).map(|index| list + index * length) {
        const LOAD: usize = 1;
        let (from, size) = (number(piece + 4, 4), number(piece + 16, 4));
        if number(piece, 4) != LOAD || size == 0 {
            continue;
        }
        // The flash of a CH32 begins at 0x0800_0000 and also at 0.
        let place = number(piece + 12, 4) & !0x0800_0000;
        if place + size > chip.end() {
            return Err(String::from("this is no firmware for this chip: it does not fit into the flash"));
        }
        let bytes = match elf.get(from..from + size) {
            Some(bytes) => bytes,
            None => return Err(String::from("the end of this file is missing")),
        };
        if image.len() < place + size {
            image.resize(place + size, EMPTY);
        }
        image[place..place + size].copy_from_slice(bytes);
    }
    match image.is_empty() {
        true => Err(String::from("there is no firmware in this file")),
        false => Ok(image),
    }
}
