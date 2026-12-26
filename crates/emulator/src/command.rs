//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The command line: what `mote` understands, and what it does then.

use crate::board::{Board, Style};
use crate::change::change;
use crate::flash::Memory;
use crate::load::{load, Loaded};
use crate::run::{run, run_files, Limits, Outcome, Stop};
use crate::{board, files, image, listing};
use mote_machine::program::Program;
use mote_modules::files::Files;
use mote_modules::programs::Programs;
use mote_translator::{read_radio_names, RadioName};

const USAGE: &str = "\
mote translates BASIC programs for small sensors and tries them on the PC.

  mote run plant.bas [readings] [options]   run a program
  mote list plant.bas                       show its bytecode, with a comment behind every byte
  mote translate plant.bas [plant.mote] [--list plant.txt]
                                            write the file for a sensor, and the same with these comments

  mote image firmware sensor.bin --chip ch32v003 boot=boot.bas [main=plant.bas] [data=40]
                                            put the firmware and these files together, for the first flash of a sensor
  mote image firmware sensor.bin --chip ch32v003 plant.bas
                                            the same for a firmware without files, which has this one program
  mote files sensor.files [boot=boot.bas] [main=plant.bas] [data=40]
                                            the files alone, to try them on the PC
  mote run sensor.files [options]           run that sensor: boot, and what it starts
  mote change old.bas new.bas main.change   write only what is different, for an update
  mote chips                                show the chips and what each of them has

Everything works with a translated file (.mote) as well.

Readings are the answers of device functions, used in turn and then from the beginning again:
  adc.read.2=521,530     adc.read(2) gives 521, 530, 521, ...
  pin.read=1             pin.read gives 1 for every pin
  pin.read.C1=0,0,1      the pin PC1 of a CH32, which is &hC1 in the program
Without readings a function is missing, and the program gets its stub.

Options for run:
  --sleeps 10            stop after so many `sleep`s; 10 is the usual number
  --seconds 3600         stop after so many seconds on its clock instead
  --chip ch32v003        only as much memory as this chip has; a sensor.files knows its chip, but a ch32x035 looks like
                         a ch32v006 there
  --memory 4096          or so many bytes of memory for the program
  --plain                no times, only what the program does
  --names names.txt      the names that go over the radio, for a file that does not have them
  --power 7              the power fails when the flash is erased or written for the 7th time, and comes back

Options for files and image:
  --chip ch32v003        begin with the empty flash of this chip; without it, `files` takes a ch32v002
  main=plant.bas:1024    allocate so many bytes, for longer programs that may come later
  data=                  delete this file";

/// Do what the arguments ask for. An error is a text for the user.
pub fn execute(arguments: &[String]) -> Result<(), String> {
    // The list becomes one of texts that are only borrowed, which can be matched with a pattern.
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["run", file, options @ ..] => run_command(file, options),
        ["files", file, words @ ..] => files::command(file, words),
        ["image", firmware, output, words @ ..] => image::command(firmware, output, words),
        ["chips"] => {
            print!("{}", files::chips());
            Ok(())
        }
        ["change", old, new, output] => change_command(old, new, output),
        ["list", file] => list_command(file),
        ["translate", file] => translate_command(file, &with_ending(file, "mote"), None),
        ["translate", file, "--list", list] => translate_command(file, &with_ending(file, "mote"), Some(list)),
        ["translate", file, output] => translate_command(file, output, None),
        ["translate", file, output, "--list", list] => translate_command(file, output, Some(list)),
        [] | ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(format!("mote does not understand this.\n\n{USAGE}")),
    }
}

fn run_command(file: &str, options: &[&str]) -> Result<(), String> {
    // The flash of a sensor, or a single program.
    let flash = std::fs::read(file).ok().and_then(|bytes| files::recognise(&bytes));
    let loaded = match flash {
        Some(_) => Loaded::default(),
        None => open(file)?,
    };
    let mut output = std::io::stdout().lock();
    let mut board = Board::new(&mut output);
    board.radio_names = loaded.radio_names.clone();
    let mut limits = Limits::default();
    if let Some(flash) = &flash {
        limits.cells = flash.chip.numbers;
    }
    let mut power = None;
    let mut rest = options.iter();
    // `while let` and not `for`, because an option may take the word behind it from the list too.
    while let Some(option) = rest.next() {
        match *option {
            "--plain" => board.style = Style::Plain,
            "--sleeps" => limits.sleeps = number_behind(option, rest.next())?,
            "--seconds" => {
                limits.clock = u64::from(number_behind(option, rest.next())?) * 1000;
                limits.sleeps = u32::MAX;
            }
            "--chip" => limits.cells = files::chip_by_name(rest.next().unwrap_or(&""))?.numbers,
            "--memory" => limits.cells = number_behind(option, rest.next())? as usize / 4,
            "--power" => power = Some(number_behind(option, rest.next())?.max(1)),
            "--names" => board.radio_names = names(rest.next().unwrap_or(&""))?,
            reading => board.add_reading(reading)?,
        }
    }
    let is_sensor = flash.is_some();
    let outcome = match flash {
        Some(flash) => run_sensor(file, flash.with_power(power), &mut board, &limits)?,
        None => run(&program(&loaded)?, &mut board, &limits)?,
    };
    let clock = board::time(board.clock);
    let missing = board.missing_functions();

    // The summary goes to the error channel, so `mote run plant.bas > log.txt` keeps only the output.
    let reason = match outcome.stop {
        Stop::Ended => String::from("the program ended"),
        Stop::Sleeps => format!("stopped after {} sleeps", limits.sleeps),
        Stop::Clock => String::from("stopped"),
        Stop::PowerFailed => String::from("the power failed"),
        Stop::Busy => format!("stopped: {} instructions without a `sleep`", limits.busy),
    };
    eprintln!("\n{reason}, {clock} on its clock, {} instructions", outcome.instructions);
    if !is_sensor {
        eprintln!("{}", size(&program(&loaded)?, loaded.recursive));
    }
    if !missing.is_empty() {
        eprintln!("missing here, so the program got their stubs: {}", missing.join(", "));
    }
    Ok(())
}

/// Run a whole sensor, and keep what it has written into its flash.
fn run_sensor(file: &str, flash: Memory, board: &mut Board, limits: &Limits) -> Result<Outcome, String> {
    board.programs = Programs::new(Files::new(flash, limits.cells));
    let mut outcome = run_files(board, limits)?;
    if outcome.stop == Stop::PowerFailed {
        board.power_returns(limits.cells);
        let first = outcome.instructions;
        outcome = run_files(board, limits)?;
        outcome.instructions += first;
    }
    files::save(file, board.programs.store.flash())?;
    Ok(outcome)
}

fn names(file: &str) -> Result<Vec<RadioName>, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => read_radio_names(file, &text),
        Err(error) => Err(format!("{file}: {error}")),
    }
}

fn change_command(old: &str, new: &str, output: &str) -> Result<(), String> {
    let (old, new) = (open(old)?, open(new)?);
    let new = program(&new)?.bytes().to_vec();
    let change = change(program(&old)?.bytes(), &new);
    if let Err(error) = std::fs::write(output, &change) {
        return Err(format!("{output}: {error}"));
    }
    println!("{output}: {} bytes, and the whole program has {}", change.len(), new.len());
    Ok(())
}

fn list_command(file: &str) -> Result<(), String> {
    let loaded = open(file)?;
    print!("{}", listing::list(&program(&loaded)?, &loaded));
    Ok(())
}

fn translate_command(file: &str, output: &str, list: Option<&str>) -> Result<(), String> {
    let loaded = open(file)?;
    let program = program(&loaded)?;
    if let Err(error) = std::fs::write(output, &loaded.bytes) {
        return Err(format!("{output}: {error}"));
    }
    if let Some(list) = list {
        if let Err(error) = std::fs::write(list, listing::list(&program, &loaded)) {
            return Err(format!("{list}: {error}"));
        }
    }
    println!("{output}: {}", size(&program, loaded.recursive));
    Ok(())
}

/// Load a program and show the warnings about it.
fn open(file: &str) -> Result<Loaded, String> {
    let loaded = load(file)?;
    for warning in &loaded.warnings {
        eprintln!("{warning}");
    }
    Ok(loaded)
}

fn program(loaded: &Loaded) -> Result<Program<'_>, String> {
    match Program::open(&loaded.bytes) {
        Ok(program) => Ok(program),
        Err(fault) => Err(format!("this is not a program for this version of mote: {fault:?}")),
    }
}

/// Flash and memory in one line.
pub fn size(program: &Program, recursive: bool) -> String {
    let memory = (program.cells() + program.stack()) * 4;
    let more = if recursive { ", more when a procedure calls itself" } else { "" };
    format!("{} bytes of flash, {memory} bytes of memory{more}", program.length())
}

fn number_behind(option: &str, word: Option<&&str>) -> Result<u32, String> {
    let number = match word {
        Some(word) => word.parse(),
        None => return Err(format!("{option} needs a number behind it")),
    };
    match number {
        Ok(number) => Ok(number),
        Err(_) => Err(format!("{option} needs a number behind it")),
    }
}

/// The file's name with another ending.
fn with_ending(file: &str, ending: &str) -> String {
    std::path::Path::new(file).with_extension(ending).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The help tells the usual limits, and they are the real ones.
    #[test]
    fn the_help_is_right() {
        let usual = Limits::default();
        assert!(USAGE.contains(&format!("--sleeps {} ", usual.sleeps)));
        assert!(USAGE.contains(&format!("; {} is the usual number", usual.sleeps)));
        assert!(USAGE.contains(&format!("--memory {} ", usual.cells * 4)));
    }
}
