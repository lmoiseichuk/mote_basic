//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Programs from BASIC to their output.
//!
//! `tests/expected` holds what FreeBASIC prints for the examples, the tests and the benchmarks; see
//! `tools/compare_with_freebasic.sh`. The emulator has to print the same.

mod bench;

use bench::Bench;
use mote_emulator::board::{time, Board, Style};
use mote_emulator::command::execute;
use mote_emulator::listing;
use mote_emulator::load::{load, Loaded};
use mote_emulator::run::{run, Limits, Outcome, Stop};
use mote_machine::interpreter::Machine;
use mote_machine::program::Program;
use mote_translator::{translate, translate_as_written, Translation};
use std::fs;
use std::path::{Path, PathBuf};

/// The top folder of the repository. Cargo tells the folder of this crate, `crates/emulator`.
fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// All BASIC programs of the repository.
fn programs() -> Vec<PathBuf> {
    let mut programs = Vec::new();
    for folder in ["benchmarks", "examples", "tests"] {
        for entry in fs::read_dir(repository().join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|ending| ending == "bas") {
                programs.push(path);
            }
        }
    }
    assert!(programs.len() >= 25);
    programs
}

fn open(bytes: &[u8]) -> Program<'_> {
    match Program::open(bytes) {
        Ok(program) => program,
        Err(fault) => panic!("{fault:?}"),
    }
}

/// The form in which the expected output is kept: the first 100 lines, and for a longer one the checksum of the whole.
/// It is the one of the command `cksum`, because `tools/compare_with_freebasic.sh` writes these files.
fn shortened(output: &str) -> String {
    let lines = output.matches('\n').count();
    if lines <= 100 {
        return String::from(output);
    }
    let mut sum = 0_u32;
    // Behind the text itself, `cksum` also counts its length, the low byte first, up to the last byte that is not 0.
    let length = output.len().to_le_bytes();
    let used = length.iter().rposition(|byte| *byte != 0).map_or(0, |last| last + 1);
    for byte in output.bytes().chain(length[..used].iter().copied()) {
        sum ^= u32::from(byte) << 24;
        for _ in 0..8 {
            let highest = sum >> 31;
            sum <<= 1;
            if highest != 0 {
                sum ^= 0x04c1_1db7;
            }
        }
    }
    let first: String = output.split_inclusive('\n').take(100).collect();
    format!("{first}and so on: {lines} lines, checksum {}\n", !sum)
}

/// What a translated program prints on that board, with so much memory.
fn output(loaded: &Loaded, cells: usize) -> String {
    let mut output = Vec::new();
    let mut bench = Bench::new(&mut output);
    bench.board.radio_names = loaded.radio_names.clone();
    let mut cells = vec![0; cells];
    let mut machine = Machine::new(open(&loaded.bytes), &mut cells).ok().unwrap();
    while !bench.is_over() && machine.step(&mut bench) {}
    String::from_utf8(output).unwrap()
}

fn output_with(bytes: &[u8], limits: &Limits, readings: &[&str]) -> (String, Outcome) {
    let mut output = Vec::new();
    let mut board = Board::new(&mut output);
    board.style = Style::Plain;
    for reading in readings {
        board.add_reading(reading).unwrap();
    }
    let outcome = run(&open(bytes), &mut board, limits).unwrap();
    (String::from_utf8(output).unwrap(), outcome)
}

/// A program without anything that is known about its source.
fn bare(translation: Translation) -> Loaded {
    Loaded { bytes: translation.bytes, ..Loaded::default() }
}

/// The output of a program that is written here in the test.
fn output_of(text: &str) -> String {
    match translate("test.bas", text, &|_| None) {
        Ok(translation) => output_with(&translation.bytes, &Limits::default(), &[]).0,
        Err(complaint) => panic!("{complaint}\n{text}"),
    }
}

#[test]
fn every_program_prints_what_freebasic_prints() {
    for path in programs() {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let expected = fs::read_to_string(repository().join(format!("tests/expected/{name}.txt"))).unwrap();
        let loaded = load(&path.to_string_lossy()).unwrap();
        // The benchmarks need the memory of a large chip, and this is what the ESP32-C6 gives a program.
        assert_eq!(shortened(&output(&loaded, 32_768)), expected, "{name}");
        // The memory that the program asks for is enough, unless a procedure calls itself. Nothing may
        // pile up on the stack either.
        let program = open(&loaded.bytes);
        if !loaded.recursive {
            assert_eq!(shortened(&output(&loaded, program.cells() + program.stack())), expected, "{name}");
        }
    }
}

/// A firmware runs a program in pieces and looks after its watchdog in between.
#[test]
fn a_program_can_run_in_pieces() {
    let translation = match translate("test.bas", "for i = 1 to 9 : print i; : next", &|_| None) {
        Ok(translation) => translation,
        Err(complaint) => panic!("{complaint}"),
    };
    let program = open(&translation.bytes);
    let instructions = output_with(&translation.bytes, &Limits::default(), &[]).1.instructions;
    let mut output = Vec::new();
    let mut board = Board::new(&mut output);
    board.style = Style::Plain;
    let mut cells = [0; 10];
    let mut machine = Machine::new(program, &mut cells).ok().unwrap();
    let mut pieces = 0;
    while machine.run(&mut board, 5) {
        pieces += 1;
    }
    // The last piece found the end, and it stays the end.
    assert!(!machine.run(&mut board, 5));
    assert_eq!(pieces, instructions / 5);
    assert_eq!(String::from_utf8(output).unwrap(), " 1  2  3  4  5  6  7  8  9 ");
}

/// A listing with everything that the example on doc/bytecode.md does not have, with and without the source. It shows
/// the program as it is written, so it does not change whenever the optimizer learns something new.
#[test]
fn a_listing_shows_procedures_and_data() {
    let source = "dim shared list(3), marks(2)
read limit
for i = 1 to limit
  list(i) = twice(i)
next
marks(2) = marks(0) + 1
low = marks(2) : high = low * 2 : print high - low
restore again
show
data 2, 300, -100000
again: data -5
function twice (n)
  doubled = n * 2
  twice = doubled
end function
sub show
  print \"list\"; list(1)
end sub
";
    let translation = translate_as_written("test.bas", source, &|_| None).unwrap();
    let bare = Loaded { bytes: translation.bytes.clone(), ..Loaded::default() };
    let loaded = Loaded {
        bytes: translation.bytes,
        files: translation.files,
        lines: translation.lines,
        variables: translation.variables,
        procedures: translation.procedures,
        ..Loaded::default()
    };
    let program = open(&loaded.bytes);
    assert_eq!(listing::list(&program, &loaded), include_str!("listing.txt"));
    assert_eq!(listing::list(&program, &bare), include_str!("listing_without_source.txt"));

    // An instruction holds the number of its array twice, plus one to store into it.
    let bytes =
        translate("test.bas", "dim a(1), b(1), c(1) : read a(0), b(0), c(0) : print a(1); b(1); c(1)\ndata 1", &|_| {
            None
        });
    let text = listing::list(&open(&bytes.unwrap().bytes), &Loaded::default());
    for words in
        ["store element of array 0", "store element of array 1", "store element of array 2", "load element of array 2"]
    {
        assert!(text.contains(words), "{words}\n{text}");
    }
}

/// A sensor knows its program by the checksum, so the same text always has to give the same bytes. Rust's hash tables
/// have another order in every run, and the translator uses them.
#[test]
fn the_same_text_gives_the_same_bytes() {
    for path in programs() {
        let first = load(&path.to_string_lossy()).unwrap().bytes;
        for _ in 0..5 {
            assert_eq!(load(&path.to_string_lossy()).unwrap().bytes, first, "{}", path.display());
        }
    }
}

/// The folders `bytecode` keep what the translator makes of the examples and the benchmarks. So whoever changes the
/// translator sees which programs become different, and how.
#[test]
fn the_stored_bytecode_is_that_of_today() {
    let help = "tools/write_bytecode.sh writes these files anew, and git shows what has changed";
    let mut stored = 0;
    for source in programs() {
        let folder = source.parent().unwrap().join("bytecode");
        let name = source.file_stem().unwrap().to_string_lossy().into_owned();
        if source.parent().unwrap().ends_with("tests") {
            continue;
        }
        let loaded = load(&source.to_string_lossy()).unwrap();
        let bytes = fs::read(folder.join(format!("{name}.mote"))).unwrap_or_default();
        assert!(bytes == loaded.bytes, "{name}.mote: {help}");
        // The listing has the places as they are seen from the top folder.
        let top = format!("{}/", repository().display());
        let listing = listing::list(&open(&loaded.bytes), &loaded).replace(&top, "");
        let text = fs::read_to_string(folder.join(format!("{name}.txt"))).unwrap_or_default();
        assert_eq!(text, listing, "{name}.txt: {help}");
        stored += 2;
    }
    // Nothing is left of a program that does not exist any more.
    let files = |folder: &str| fs::read_dir(repository().join(folder)).unwrap().count();
    assert_eq!(files("benchmarks/bytecode") + files("examples/bytecode"), stored);
}

/// Every example and every benchmark tells how it can be tried. The commands have to work, and the command for Linux in
/// the folder `tools` has to do the same as the one that was built just now.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn the_command_in_tools_is_that_of_today() {
    const COMMAND: &str = "tools/linux64/mote ";
    let mut lines = vec![String::from("help")];
    for source in programs() {
        let folder = source.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        let place = format!("{folder}/{}", source.file_name().unwrap().to_string_lossy());
        lines.push(format!("list {place}"));
        let text = fs::read_to_string(&source).unwrap();
        // They stand in the comment at the beginning, which ends with the first empty line.
        let head = text.split("\n\n").next().unwrap();
        let commands: Vec<&str> = head.lines().filter_map(|line| Some(line.split_once(COMMAND)?.1)).collect();
        assert!(!commands.is_empty() || folder == "tests", "{place} does not tell how to try it");
        assert!(commands.iter().all(|line| line.contains(&place) || line.starts_with("run sensor.files")), "{place}");
        lines.extend(commands.into_iter().map(String::from));
    }
    // Both work in a folder of their own, because one of the commands writes a file. It has the same folders inside.
    let work = std::env::temp_dir().join(format!("mote_basic_command_{}", std::process::id()));
    let output = |command: &Path, line: &str, folder: &str| {
        let folder = work.join(folder);
        if fs::create_dir_all(&folder).is_ok() && !folder.join("tests").exists() {
            for name in ["benchmarks", "examples", "tests"] {
                let top = fs::canonicalize(repository()).unwrap();
                std::os::unix::fs::symlink(top.join(name), folder.join(name)).unwrap();
            }
        }
        let result = std::process::Command::new(command).args(line.split(' ')).current_dir(folder).output().unwrap();
        assert!(result.status.success(), "{line}: {}", String::from_utf8_lossy(&result.stderr));
        [result.stdout, result.stderr].concat()
    };
    let in_tools = fs::canonicalize(repository().join(COMMAND.trim_end())).unwrap();
    for line in lines {
        let today = output(Path::new(env!("CARGO_BIN_EXE_mote")), &line, "today");
        let stored = output(&in_tools, &line, "stored");
        assert!(stored == today, "{line}: tools/build_linux64.sh brings the command in `tools` up to date");
    }
    // These are only the links and the file of the sensor.
    fs::remove_dir_all(&work).unwrap();
}

/// A listing without its comments is the program itself, with and without the source.
#[test]
fn a_listing_has_every_byte() {
    for path in programs() {
        let loaded = load(&path.to_string_lossy()).unwrap();
        let program = open(&loaded.bytes);
        let bare = Loaded { bytes: loaded.bytes.clone(), ..Loaded::default() };
        for text in [listing::list(&program, &loaded), listing::list(&program, &bare)] {
            assert!(!text.contains("no such instruction"), "{text}");
            let mut bytes = Vec::new();
            for line in text.lines() {
                // What stands in front of the first `'`, or the whole line if there is none.
                let numbers = line.split('\'').next().unwrap();
                bytes.extend(numbers.split_whitespace().map(|number| u8::from_str_radix(number, 16).unwrap()));
            }
            assert_eq!(bytes, loaded.bytes, "{text}");
        }
    }
}

/// The missing hardware answers with the stub, and the program goes on.
#[test]
fn a_missing_function_gives_the_stub() {
    let text = "print adc.read(2) : pin.write 4, 1 : print pin.read(3)";
    assert_eq!(output_of(text), " 0 \npin.write 4, 1\n 0 \n");
    let with_stub = format!("'$stub: adc.read 999\n'$stub: pin.read -1\n{text}");
    assert_eq!(output_of(&with_stub), " 999 \npin.write 4, 1\n-1 \n");
}

/// What stops a program elsewhere does not stop it here.
#[test]
fn nothing_stops_a_program() {
    assert_eq!(output_of("print 5 \\ zero; 5 mod zero; 7"), " 0  0  7 \n");
    let smallest = "x = -2147483647 - 1 : y = -1 : print x \\ y; x mod y; -x; abs(x)";
    assert_eq!(output_of(smallest), "-2147483648  0 -2147483648 -2147483648 \n");
    // Outside of an array: nothing is stored there, and 0 is read.
    let outside = "dim list(3), other(3) : for i = -5 to 9 : list(i) = i + 1 : next
                   for i = -5 to 9 : print list(i); : next : print other(0); other(3)";
    assert_eq!(output_of(outside), " 0  0  0  0  0  1  2  3  4  0  0  0  0  0  0  0  0 \n");
    // Behind the last `data` value there are only zeros, until `restore`.
    let data = "for i = 1 to 30 : read x : print x; : next : restore : read x : print x\ndata 7, 8";
    assert_eq!(output_of(data), format!(" 7  8 {} 7 \n", " 0 ".repeat(28)));
    let labels = "data 7, 8\nhere: data 9\nread a, b, c : restore : read d : restore here : read e : print c; d; e";
    assert_eq!(output_of(labels), " 9  7  9 \n");
    // `return` without `gosub` does nothing, however often.
    assert_eq!(output_of("for i = 1 to 20 : return : next : print i"), " 21 \n");
}

/// The first variables and arrays have shorter instructions than the others, and all of them work.
#[test]
fn many_variables_and_arrays() {
    let numbers = 0..15;
    let each = |line: &dyn Fn(usize) -> String| numbers.clone().map(line).collect::<Vec<_>>().join("\n");
    let text = [
        each(&|number| format!("dim list{number}(2)")),
        each(&|number| format!("read v{number} : list{number}(1) = v{number} * 3 : list{number}(2) = {number}")),
        each(&|number| format!("for i{number} = 1 to v{number} : v{number} = v{number} + 1 : next")),
        each(&|number| format!("print v{number}; i{number}; list{number}(0); list{number}(1); list{number}(2)")),
        String::from("data 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15"),
    ];
    // The end of a `for` is worked out once, before the first round.
    let expected = each(&|number| {
        let first = number + 1;
        format!(" {}  {}  0  {}  {number} ", 2 * first, first + 1, 3 * first)
    });
    assert_eq!(output_of(&text.join("\n")), expected + "\n");
}

/// More procedures inside each other than the memory holds: the innermost call gives 0.
#[test]
fn a_procedure_that_calls_itself_for_ever_comes_back() {
    let endless = "print depth(1) : print \"on it goes\"
                   function depth (n)
                     depth = depth(n + 1) + 1
                   end function";
    let text = output_of(endless);
    let (depth, rest) = text.split_once('\n').unwrap();
    // 1024 cells, and every call takes a handful of them.
    assert!((150..350).contains(&depth.trim().parse::<i32>().unwrap()), "{depth}");
    assert_eq!(rest, "on it goes\n");
}

/// The same with numbers that can be counted: a call that finds no memory leaves everything else on the
/// stack as it was.
#[test]
fn a_procedure_without_memory_is_passed_over() {
    let output = |text: &str, cells: Option<usize>| {
        // The optimizer calculates `deep(n + 1) + 1`, and that needs one cell less.
        let translation = translate_as_written("test.bas", text, &|_| None).unwrap();
        let program = open(&translation.bytes);
        let cells = cells.unwrap_or(program.cells() + program.stack());
        output_with(&translation.bytes, &Limits { cells, ..Limits::default() }, &[]).0
    };
    // The first call needs 6 cells: the argument, two for the way back, and 3 to calculate
    // `1 + deep(n + 1)`. Every further call begins 4 cells higher.
    let deep = "print deep(0)\nfunction deep (n)\ndeep = 1 + deep(n + 1)\nend function";
    assert_eq!(output(deep, Some(6 + 18 * 4)), " 19 \n");
    assert_eq!(output(deep, Some(6 + 18 * 4 - 1)), " 18 \n");
    // There is memory for one call, and the hundred others are passed over.
    let show = "show 1\nsub show (n)\nfor i = 1 to 100 : show n + 1 : next\nprint n; i * 2 + 1\nend sub";
    assert_eq!(output(show, None), " 1  203 \n");
    // A `sub` that was passed over leaves nothing behind: the four cells of the call are free again.
    let again = "show 1\nsub show (n)\nshow n + 1\nprint 1 + (2 + (3 + n))\nend sub";
    assert_eq!(output(again, None), " 7 \n");
}

/// Files may include others, but not without end, and as many as they like one after the other.
#[test]
fn many_included_files() {
    let text = format!("{}print x", "'$include: 'more.bas'\n".repeat(20));
    let translation = translate("test.bas", &text, &|_| Some(String::from("x = x + 1"))).unwrap();
    assert_eq!(output(&bare(translation), 1024), " 20 \n");
    // The end of a file is the end of a line, even if `_` says that the line goes on.
    let half = translate("test.bas", "'$include: 'half.bas'\nprint x", &|_| Some(String::from("x = 5 _"))).unwrap();
    assert_eq!(output(&bare(half), 1024), " 5 \n");
    // Eight files inside each other are the limit, and the program itself is the first.
    let chain = |last: usize| {
        translate("1", "'$include: '2'", &|name| match name.parse::<usize>() {
            Ok(number) if number < last => Some(format!("'$include: '{}'", number + 1)),
            _ => Some(String::from("print 5")),
        })
    };
    assert_eq!(output(&bare(chain(8).unwrap()), 1024), " 5 \n");
    assert_eq!(chain(9).err().unwrap(), "8:1: `9` is included by itself, over and over");
}

/// The largest and the smallest answer that fits into the program file.
#[test]
fn the_limits_of_a_stub() {
    assert_eq!(output_of("'$stub: adc.read 32767\nprint adc.read(1)"), " 32767 \n");
    assert_eq!(output_of("'$stub: adc.read -32768\nprint adc.read(1)"), "-32768 \n");
}

/// Eight `gosub`s can wait. The ninth pushes the oldest one out, and nothing else happens.
#[test]
fn too_many_gosubs_lose_the_oldest() {
    let text = |depth: i32| {
        format!("gosub deeper : print \"back\"; n : end\ndeeper: n = n + 1 : if n < {depth} then gosub deeper\nreturn")
    };
    assert_eq!(output_of(&text(8)), "back 8 \n");
    // The way back to the main program is lost, so the last `return` goes on behind itself, where
    // the program is over.
    assert_eq!(output_of(&text(9)), "");
    // Subroutines left with `goto`, again and again.
    let left = "again: n = n + 1 : gosub away\naway: if n < 1000 then goto again\nprint n";
    assert_eq!(output_of(left), " 1000 \n");
}

/// Variables beyond the first 12 and slots beyond the first 4, which need a byte of their own, and all
/// their instructions.
#[test]
fn many_variables() {
    let mut text = String::new();
    for number in 0..120 {
        text.push_str(&format!("v{number} = {number} : v{number} = v{number} + 1\n"));
    }
    for number in 0..120 {
        text.push_str(&format!("sum = sum * 3 + v{number}\n"));
    }
    // Loops with a variable and with limits that need the long way to their place.
    text.push_str("v119 = 0 : v118 = 3 : for v117 = 1 to v118 : v119 = v119 * 10 + v117 : next : print sum; v119\n");
    text.push_str("print many(1)\nfunction many (a)\n");
    for number in 0..30 {
        text.push_str(&format!("w{number} = a + {number}\n"));
    }
    text.push_str("w29 = 0 : for w28 = 1 to 3 : w29 = w29 * 10 + w28 : next\n");
    for number in 0..30 {
        text.push_str(&format!("total = total * 3 + w{number}\n"));
    }
    text.push_str("many = total\nend function\n");
    let mut sum = 0_i32;
    for number in 0..120 {
        sum = sum.wrapping_mul(3).wrapping_add(number + 1);
    }
    let mut total = 0_i32;
    for number in 0..30 {
        let value = match number {
            28 => 4,
            29 => 123,
            _ => 1 + number,
        };
        total = total.wrapping_mul(3).wrapping_add(value);
    }
    let sign = |value: i32| if value < 0 { "" } else { " " };
    assert_eq!(output_of(&text), format!("{}{sum}  123 \n{}{total} \n", sign(sum), sign(total)));
}

/// Loops and conditions around more than 127 bytes of program.
#[test]
fn long_jumps() {
    let filler = "x = x + 1000\n".repeat(60);
    let text = format!(
        "for i = 1 to 3\n{filler}if i = 2 then\n{filler}else\nprint i;\n{filler}end if\nnext\nprint x\n\
         limit = 2 : for i = 1 to limit\n{filler}next\nprint i; x\n\
         do\n{filler}n = n + 1\nif n = 2 then exit do\n{filler}loop while n < 5\nprint n; x\n\
         gosub 100 : print x : end\n{filler}\n100 x = 1 : return"
    );
    assert_eq!(output_of(&text), " 1  3  360000 \n 3  480000 \n 2  660000 \n 1 \n");
    // The end of the `for` is the only one that grows here, and the way to the subroutine grows with it.
    let text = format!("gosub 100\nfor i = 1 to 3\n{filler}{filler}next\nprint i; x : end\n100 x = 1 : return");
    assert_eq!(output_of(&text), " 4  360001 \n");
}

/// A variable that nothing reads has a place of its own all the same.
#[test]
fn a_variable_that_is_only_written() {
    assert_eq!(output_of("a = 5 : b = 7 : print a"), " 5 \n");
}

#[test]
fn a_run_ends() {
    let outcome = |text: &str, limits: &Limits| match translate("test.bas", text, &|_| None) {
        Ok(translation) => output_with(&translation.bytes, limits, &[]).1,
        Err(complaint) => panic!("{complaint}"),
    };
    let one_second = Limits { clock: 1000, ..Limits::default() };
    assert_eq!(outcome("do : time.pause 300 : loop", &one_second).stop, Stop::Clock);
    assert_eq!(outcome("time.pause 900", &one_second).stop, Stop::Ended);
    let limits = Limits { sleeps: 2, busy: 1000, ..Limits::default() };
    assert_eq!(outcome("print 1", &limits).stop, Stop::Ended);
    assert_eq!(outcome("do : sleep 1 : loop", &limits).stop, Stop::Sleeps);
    assert_eq!(outcome("do : x = x + 1 : loop while x > 0", &limits).stop, Stop::Busy);
    // Many instructions are fine as long as a `sleep` comes in between.
    let limits = Limits { sleeps: 100, ..limits };
    let working = outcome("do : for i = 1 to 100 : x = x + i : next : sleep 1 : loop", &limits);
    assert_eq!(working.stop, Stop::Sleeps);
    assert!(working.instructions > 10_000);
}

#[test]
fn a_program_that_is_too_large_does_not_start() {
    let bytes = match translate("test.bas", "dim list(99) : read i, list(i)", &|_| None) {
        Ok(translation) => translation.bytes,
        Err(complaint) => panic!("{complaint}"),
    };
    let mut output = Vec::new();
    let mut board = Board::new(&mut output);
    // 100 elements, the variable, and two cells to calculate: the value and the index.
    let answer = |cells, board: &mut Board| run(&open(&bytes), board, &Limits { cells, ..Limits::default() }).err();
    let complaint = "the program needs 412 bytes of memory, and there are 408";
    assert_eq!(answer(102, &mut board).as_deref(), Some(complaint));
    assert_eq!(answer(103, &mut board), None);
}

/// Readings are used in turn. Those for one channel come before those for all.
#[test]
fn readings() {
    let bytes = match translate("test.bas", "for i = 1 to 3 : print adc.read(2); adc.read(3); : next", &|_| None) {
        Ok(translation) => translation.bytes,
        Err(complaint) => panic!("{complaint}"),
    };
    let limits = Limits::default();
    assert_eq!(output_with(&bytes, &limits, &["adc.read.2=5,-6", "adc.read=1"]).0, " 5  1 -6  1  5  1 ");
    assert_eq!(output_with(&bytes, &limits, &["adc.read=1,2,3,4"]).0, " 1  2  3  4  1  2 ");
    let mut output = Vec::new();
    let mut board = Board::new(&mut output);
    let wrong = ["adc.read", "adc.read=", "adc.read=five", "adc=5", "pin.write=5", "--plan", "adc.read.C1=5"];
    for wrong in wrong.into_iter().chain(["pin.read.=1", "pin.read.G1=1", "pin.read.1.2=1", "pin.reader=1"]) {
        assert!(board.add_reading(wrong).is_err(), "{wrong}");
    }
}

/// A pin has the name that stands on the board, on the command line and in the output.
#[test]
fn pins_have_their_names() {
    let text =
        "print pin.read(&hC1); pin.read(8) : pin.write &hD4, 1 : pin.write 4, 0 : dac.write 200, 1 : x = pin.read(&hC2)
                print x";
    let bytes = translate("test.bas", text, &|_| None).unwrap().bytes;
    let mut output = Vec::new();
    let mut board = Board::new(&mut output);
    for reading in ["pin.read.C1=5", "pin.read.8=6"] {
        board.add_reading(reading).unwrap();
    }
    run(&open(&bytes), &mut board, &Limits::default()).unwrap();
    assert_eq!(board.missing_functions(), ["pin.read.C2"]);
    let expected = "  0:00:00 |  5  6 
  0:00:00   pin.write &hD4, 1
  0:00:00   pin.write 4, 0
  0:00:00   dac.write 200, 1
  0:00:00 |  0 
";
    assert_eq!(String::from_utf8(output).unwrap(), expected);
    // For FreeBASIC a pin is a number like any other.
    assert_eq!(output_with(&bytes, &Limits::default(), &["pin.read.193=5"]).0.lines().nth(1), Some("pin.write 212, 1"));
}

/// The clock moves only while the program sleeps or waits.
#[test]
fn time_passes_while_the_program_sleeps() {
    let text = "'$names: 'names.txt'
print \"a\"; : time.pause 1500 : print \"b\" : print : sleep 3600 : print \"c\"; : radio.send \"d\", -5
time.pause -5 : sleep 0 : sleep -5";
    let bytes = match translate("test.bas", text, &|_| Some(String::from("7 d"))) {
        Ok(translation) => translation.bytes,
        Err(complaint) => panic!("{complaint}"),
    };
    let mut output = Vec::new();
    let mut board = Board::new(&mut output);
    run(&open(&bytes), &mut board, &Limits::default()).unwrap();
    assert_eq!(board.clock, 3_601_500);
    // The board was not told the names, as with a translated file. So it shows the number.
    let expected = "  0:00:00 | ab
  0:00:01 | 
  0:00:01   sleep 3600
  1:00:01 | c
  1:00:01   radio.send 7, -5
  1:00:01   sleep 0
  1:00:01   sleep -5
";
    assert_eq!(String::from_utf8(output).unwrap(), expected);
    assert_eq!(time(((25 * 60 + 47) * 60 + 9) * 1000 + 999), "25:47:09");
}

/// `mote translate` writes a file that `mote run` and `mote list` take like the source.
#[test]
fn a_translated_file_is_the_same_program() {
    let folder = std::env::temp_dir().join(format!("mote_basic_test_{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let source = repository().join("examples/pump.bas").to_string_lossy().into_owned();
    let file = folder.join("pump.mote").to_string_lossy().into_owned();
    // `map` and `collect` turn the short texts into the `String`s that a command line consists of.
    let command = |words: &[&str]| execute(&words.iter().map(|word| String::from(*word)).collect::<Vec<_>>());
    let list = folder.join("pump.txt").to_string_lossy().into_owned();
    command(&["translate", &source, &file, "--list", &list]).unwrap();
    let loaded = load(&file).unwrap();
    let from_source = load(&source).unwrap();
    assert_eq!(fs::read_to_string(&list).unwrap(), listing::list(&open(&loaded.bytes), &from_source));
    fs::remove_file(&list).unwrap();
    assert_eq!(loaded.bytes, from_source.bytes);
    // Exactly the memory that the program asks for, and one number less.
    let program = open(&loaded.bytes);
    let memory = 4 * (program.cells() + program.stack());
    let run = |memory: usize| command(&["run", &file, "--sleeps", "1", "--memory", &memory.to_string()]);
    assert!(run(memory).is_ok());
    assert!(run(memory - 4).is_err());
    // A folder cannot be written like a file.
    assert!(command(&["translate", &source, &folder.to_string_lossy()]).is_err());
    assert!(command(&["translate", &source, &file, "--list", &folder.to_string_lossy()]).is_err());
    fs::remove_file(&file).unwrap();
    fs::remove_dir(&folder).unwrap();

    for wrong in [vec!["run"], vec!["fly", &source], vec!["run", "nowhere.bas"], vec!["run", &source, "--sleeps"]] {
        assert!(command(&wrong).is_err(), "{wrong:?}");
    }
}
