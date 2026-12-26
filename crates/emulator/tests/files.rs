//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The files of a sensor, on the flash of every chip, and what happens to them when the power fails.

use mote_emulator::board::{Board, Style};
use mote_emulator::change::change;
use mote_emulator::files::{chip_by_name, empty, list, most, recognise, with_wishes};
use mote_emulator::flash::{Chip, Memory, CHIPS};
use mote_emulator::image::{together, used, with_chip};
use mote_emulator::run::{run_files, Limits, Stop};
use mote_machine::function;
use mote_machine::interpreter::Device;
use mote_machine::program::{checksum, Program};
use mote_modules::esp32::length_of_files;
use mote_modules::files::{Files, Flash, CHANGE, SUPERBLOCKS};
use mote_modules::programs::{name, Name, OnlyMain, Programs, Store};
use mote_translator::translate;
use std::collections::BTreeMap;

const CELLS: usize = 1024;

/// The chip with this name.
fn named(name: &str) -> Chip {
    chip_by_name(name).unwrap()
}

/// Random numbers without a library, as in `random_programs.rs`.
struct Random(u32);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % limit
    }
}

fn program(text: &str) -> Vec<u8> {
    match translate("test.bas", text, &|_| Some(String::from("0 a\n1 boot"))) {
        Ok(translation) => translation.bytes,
        Err(complaint) => panic!("{complaint}\n{text}"),
    }
}

/// A flash with this boot, written as a cable would do it.
fn with_boot(chip: Chip, boot: &[u8]) -> Memory {
    let mut files = Files::new(Memory::new(chip), CELLS);
    assert!(files.save(name(b"boot"), 0, boot));
    // Only what the program does to the pages is counted.
    Memory::with(chip, files.flash().bytes().to_vec())
}

/// All files with their pages and their bytes. On the way this sees that no two of them share a page.
fn contents(files: &Files<Memory>) -> BTreeMap<String, (usize, Vec<u8>)> {
    let mut all = BTreeMap::new();
    let mut taken = vec![false; files.flash().bytes().len() / files.flash().page_size()];
    taken[..SUPERBLOCKS].fill(true);
    for entry in files.entries() {
        let file = files.file(entry);
        if file.exists() {
            for page in &mut taken[file.first_page()..file.first_page() + file.pages()] {
                assert!(!*page, "two files in one page");
                *page = true;
            }
            let letters = files.name(entry).to_le_bytes().to_vec();
            all.insert(
                String::from_utf8(letters).unwrap(),
                (file.pages(), files.from(file.first_page())[..file.length()].to_vec()),
            );
        }
    }
    all
}

/// Do one of the things that a program can do. `number` says which one, and with what.
fn act(files: &mut Files<Memory>, programs: &[Vec<u8>], number: usize) {
    let mut random = Random(number as u32 + 1);
    random.below(10);
    let names: [&[u8]; 4] = [b"data", b"log", b"main", b"change"];
    let any = name(names[random.below(4)]);
    let new = &programs[random.below(programs.len())];
    match random.below(8) {
        0 => drop(files.create(any, random.below(200) as i32)),
        1 => drop(files.delete(any)),
        2 | 3 => drop(files.write(any, random.below(60) as i32 - 2, random.below(1000) as i32)),
        4 => drop(files.save(name(b"main"), random.below(5), new)),
        5 => drop(files.save(name(b"change"), 0, new)),
        6 => {
            // A change from the main that is there to another one.
            let main = files.find(name(b"main"));
            if main.exists() {
                let old = files.from(main.first_page()).get(..main.length()).unwrap_or(&[]).to_vec();
                if Program::open(&old).is_ok() {
                    let change = change(&old, new);
                    files.save(name(b"change"), 0, &change);
                }
            }
        }
        _ => drop(files.update(name(b"main"), name(b"change"))),
    }
}

/// At every step of every change the power fails once. After it the files are the old ones or the new ones, and nothing in
/// between, also if the power fails a second time while the first failure is repaired.
#[test]
fn the_power_can_fail_at_every_step() {
    let programs: Vec<Vec<u8>> = (1..=6)
        .map(|size| {
            let lines: String = (0..size * 7).map(|line| format!("x = x + {} : print x\n", line * size)).collect();
            program(&format!("for i = 1 to {size}\n{lines}next"))
        })
        .collect();
    let boot = program("do : sleep 60 : loop");
    // One thread for each chip.
    std::thread::scope(|scope| {
        for chip in CHIPS {
            let (programs, boot) = (&programs, &boot);
            scope.spawn(move || failures(*chip, programs, boot));
        }
    });
}

fn failures(chip: Chip, programs: &[Vec<u8>], boot: &[u8]) {
    let (mut changes, mut cuts) = (0, 0);
    let mut flash = with_boot(chip, boot);
    // The large pages take their time. There, all other files lie behind a large one, so that their pages have numbers that
    // need two bytes.
    let is_large = chip.page_size > 1000;
    if is_large {
        let mut files = Files::new(flash, CELLS);
        assert!(files.create(name(b"large"), 300 * 1024));
        flash = files.into_flash();
    }
    let rounds = if is_large { 60 } else { 300 };
    for number in 0..rounds {
        let mut files = Files::new(flash.clone(), CELLS);
        let before = contents(&files);
        act(&mut files, programs, number);
        let after = contents(&files);
        changes += usize::from(before != after);
        let whole = files.into_flash();
        for step in 1.. {
            let mut files = Files::new(flash.clone().with_power(Some(step)), CELLS);
            act(&mut files, programs, number);
            let broken = files.into_flash();
            if !broken.has_failed() {
                break;
            }
            cuts += 1;
            for second in [None, Some(1), Some(2), Some(3), Some(4)] {
                let repaired = Files::new(broken.clone().with_power(second), CELLS).into_flash();
                let files = Files::new(repaired.with_power(None), CELLS);
                let found = contents(&files);
                assert!(found == before || found == after, "{} {number}, step {step}, {second:?}", chip.name);
                assert_eq!(found["boot\0\0\0\0"].1, boot, "boot has changed");
                // And now both superblocks are good again, so either of them can be lost.
                for page in [0, 1] {
                    let mut bytes = files.flash().bytes().to_vec();
                    bytes[page * chip.page_size + 5] ^= 1;
                    assert_eq!(contents(&Files::new(Memory::with(chip, bytes), CELLS)), found);
                }
            }
        }
        flash = whole;
    }
    assert!(changes > rounds / 4 && cuts > changes * 4, "{changes} changes, {cuts} failures");
}

/// What a superblock is made of, byte by byte.
#[test]
fn the_bytes_of_a_superblock() {
    let chip = named("ch32v003");
    let mut files = Files::new(with_boot(chip, &program("sleep 60")), CELLS);
    assert!(files.create(name(b"data"), 20));
    assert!(files.write(name(b"data"), 1, 0x1234_5678));
    let bytes = files.flash().bytes();
    let mut expected = vec![0xf1, 1, 128, 0];
    expected.extend(b"boot\0\0\0\0");
    expected.extend([2, 1, 14, 0]);
    expected.extend(b"data\0\0\0\0");
    expected.extend([5, 2, 8, 0]);
    // Two more entries, both of them free, and the rest up to the checksum.
    expected.extend([0; 2 * 12 + 8]);
    expected.extend(checksum(&expected).to_le_bytes());
    assert_eq!(bytes[..64], expected);
    assert_eq!(bytes[64..128], expected);
    assert_eq!(bytes[5 * 64..5 * 64 + 9], [0, 0, 0, 0, 0x78, 0x56, 0x34, 0x12, 0xff]);
    assert_eq!(recognise(bytes).unwrap().chip, chip);
    // Those of another version are not taken, even though the checksum is right.
    let mut other = bytes.to_vec();
    for start in [0, 64] {
        other[start] = 0xf2;
        let sum = checksum(&other[start..start + 60]);
        other[start + 60..start + 64].copy_from_slice(&sum.to_le_bytes());
    }
    assert!(recognise(&other).is_none());
    assert_eq!(files.entries().count(), 4);
    assert_eq!(
        list(&files),
        "ch32v003: 128 pages of 64 bytes
file      first page  pages  bytes used
(list)             0      2           0  the superblock and its backup
boot               2      1          14  program 06ce94ad
data               5      2           8  numbers 0 305419896
(free)                  123
"
    );
}

/// With large pages the list has the whole page, and longer entries.
#[test]
fn the_bytes_of_a_large_superblock() {
    let chip = named("esp32c6");
    let mut files = Files::new(with_boot(chip, &program("sleep 60")), CELLS);
    // 300,000 numbers are 1,200,000 bytes, so 293 pages. The next file begins behind them, in page 296.
    assert!(files.save(name(b"data"), 0, &vec![5; 1_200_000]));
    assert!(files.create(name(b"log"), 20));
    let mut expected = vec![0xf1, 64, 0x80, 0x03];
    expected.extend(b"boot\0\0\0\0");
    expected.extend([2, 0, 1, 0, 14, 0, 0, 0]);
    expected.extend(b"data\0\0\0\0");
    expected.extend([3, 0, 0x25, 0x01, 0x80, 0x4f, 0x12, 0x00]);
    expected.extend(b"log\0\0\0\0\0");
    expected.extend([0x28, 0x01, 1, 0, 0, 0, 0, 0]);
    // The other 252 entries are free, and 8 bytes are left for nothing.
    expected.extend([0; 252 * 16 + 8]);
    expected.extend(checksum(&expected).to_le_bytes());
    assert_eq!(expected.len(), 4096);
    let bytes = files.flash().bytes();
    assert_eq!(bytes[..4096], expected);
    assert_eq!(bytes[4096..8192], expected);
    assert_eq!(recognise(bytes).unwrap().chip, chip);
    // A number in this file, far behind the first 64 KB. The file moves to other pages with it.
    assert!(files.write(name(b"data"), 299_999, 77));
    let numbers = [0, 299_998, 299_999, 300_000].map(|index| files.read(name(b"data"), index));
    assert_eq!(numbers, [0x0505_0505, 0x0505_0505, 77, 0]);
    assert_eq!(files.find(name(b"data")).first_page(), 297);
    assert_eq!(files.find(name(b"data")).length(), 1_200_000);
}

/// The same firmware can be on a flash of any size, and the files get all that is there.
#[test]
fn every_size_of_an_esp32() {
    let chip = named("esp32c6");
    for (code, megabytes) in [1_usize, 2, 4, 8, 16].into_iter().enumerate() {
        // What espflash writes in front of the boot loader.
        let mut firmware = vec![0xff; 0x2_0000];
        firmware[..4].copy_from_slice(&[0xe9, 3, 2, (code as u8) << 4]);
        let (_, chip) = with_chip(&firmware, chip).unwrap();
        assert_eq!((chip.files_at, chip.end()), (0x8_0000, megabytes << 20));
        // One file takes all that is there, up to the last byte of the flash.
        let mut files = Files::new(Memory::new(chip), CELLS);
        let numbers = (chip.size - 2 * 4096) as i32 / 4;
        assert!(!files.create(name(b"all"), numbers + 1) && files.create(name(b"all"), numbers), "{megabytes} MB");
        assert!(files.delete(name(b"all")) && files.save(name(b"all"), 0, &vec![9; numbers as usize * 4]));
        assert_eq!(files.read(name(b"all"), numbers - 1), 0x0909_0909);
        assert_eq!(files.flash().bytes().last(), Some(&9));
        assert_eq!(recognise(files.flash().bytes()).unwrap().chip, chip);
        assert!(!files.create(name(b"more"), 1));
    }
    // More than the processor can see, no boot loader, and nothing.
    for beginning in [&[0xe9, 3, 2, 0x50][..], &[0xe8, 3, 2, 0x20], &[0xff; 4], &[0xe9, 3, 2], &[]] {
        assert_eq!(length_of_files(beginning), 0);
        assert!(with_chip(beginning, chip).is_err());
    }
}

/// Numbers that are not there are 0, and what does not fit changes nothing.
#[test]
fn numbers_in_files() {
    for chip in CHIPS {
        let mut files = Files::new(with_boot(*chip, &program("sleep 60")), CELLS);
        assert!(!files.write(name(b"data"), 0, 5));
        assert!(
            !files.create(name(b"data"), 0)
                && !files.create(name(b"data"), -1)
                && !files.create(name(b"data"), i32::MAX)
        );
        assert!(files.create(name(b"data"), 3) && files.create(name(b"longname"), 1));
        assert!(!files.create(name(b"data"), 100), "it is there already");
        let last = (files.find(name(b"data")).pages() * chip.page_size / 4) as i32 - 1;
        for index in [-1, last + 1, 0x0fff_ffff, 0x3fff_ffff, 0x4000_0000, i32::MIN, i32::MAX] {
            assert!(!files.write(name(b"data"), index, 5), "{index}");
            assert_eq!(files.read(name(b"data"), index), 0, "{index}");
        }
        assert!(
            files.write(name(b"data"), 2, -7)
                && files.write(name(b"data"), last, i32::MIN)
                && files.write(name(b"data"), 0, -1)
        );
        let numbers = [0, 1, 2, 3, last].map(|index| files.read(name(b"data"), index));
        assert_eq!(numbers, [-1, 0, -7, 0, i32::MIN]);
        assert_eq!(files.find(name(b"data")).length(), (last as usize + 1) * 4);
        // Nothing is written for a number that is there already. For a new one it is this page and both superblocks.
        let erased = |files: &Files<Memory>| files.flash().erased.iter().sum::<u32>();
        let before = erased(&files);
        assert!(files.write(name(b"data"), 2, -7));
        assert_eq!(erased(&files), before);
        // Boot looks for an update at every start. When there is none, this costs nothing either.
        assert!(!files.update(name(b"data"), name(b"change")) && !files.delete(name(b"change")));
        assert_eq!(erased(&files), before);
        assert!(files.write(name(b"data"), 2, -8));
        assert_eq!(erased(&files), before + 3);
        // Writing a 0 behind the last number makes the file longer, too.
        assert!(files.write(name(b"longname"), 1, 0));
        assert_eq!(files.find(name(b"longname")).length(), 8);
        assert!(files.delete(name(b"data")) && !files.delete(name(b"data")));
        assert_eq!(files.read(name(b"data"), 2), 0);
        // A new file does not show what was there before.
        assert!(files.create(name(b"data"), 3));
        assert_eq!([0, 1, 2].map(|index| files.read(name(b"data"), index)), [0; 3]);
        // More files than there are entries.
        let made = (0..300).filter(|number| files.create(name(format!("f{number}").as_bytes()), 1)).count();
        assert_eq!(made, files.entries().count().min(chip.size / chip.page_size - SUPERBLOCKS) - 3, "{}", chip.name);
    }
}

/// A change makes exactly the new program, on every chip, and a damaged one makes nothing at all.
#[test]
fn updates() {
    let mut random = Random(7);
    let text = |random: &mut Random, lines: &mut Vec<String>| {
        for _ in 0..=random.below(3) {
            let line = format!("x = x + {} : print x", random.below(400));
            match (random.below(3), lines.len()) {
                (0, 4..) => drop(lines.remove(random.below(lines.len()))),
                (1, 1..) => {
                    let at = random.below(lines.len());
                    lines[at] = line;
                }
                (_, length) => lines.insert(random.below(length + 1), line),
            }
        }
        program(&format!("do\n{}\nsleep 5 : loop", lines.join("\n")))
    };
    for chip in CHIPS {
        // Long enough that a change copies more than 255 bytes at once.
        let mut lines: Vec<String> = (0..150).map(|line| format!("print {}", line * line)).collect();
        let mut old = text(&mut random, &mut lines);
        let mut files = Files::new(with_boot(*chip, &program("sleep 60")), CELLS);
        assert!(files.save(name(b"main"), 3000_usize.div_ceil(chip.page_size), &old));
        let (mut sent, mut whole) = (0, 0);
        for round in 0..60 {
            let new = text(&mut random, &mut lines);
            let difference = change(&old, &new);
            assert!(difference.len() <= new.len());
            // One wrong bit somewhere in it.
            let mut damaged = difference.clone();
            let at = random.below(damaged.len());
            damaged[at] ^= 1 << random.below(8);
            assert!(files.save(name(b"change"), 0, &damaged));
            let before = contents(&files);
            if files.update(name(b"main"), name(b"change")) {
                // It hit a byte that does not matter, or all of the old program was copied, with its checksum.
                let main = &contents(&files)["main\0\0\0\0"].1;
                assert!([&old, &new].contains(&main), "a damaged change was taken");
                assert!(files.save(name(b"main"), 3000_usize.div_ceil(chip.page_size), &new));
            } else {
                let after = contents(&files);
                assert_eq!(after["main\0\0\0\0"], before["main\0\0\0\0"]);
                assert_eq!(after.len(), 2, "boot would try this one again and again");
                assert!(files.save(name(b"change"), 0, &difference));
                assert!(files.update(name(b"main"), name(b"change")), "{} {round}", chip.name);
            }
            let after = contents(&files);
            assert_eq!(after["main\0\0\0\0"], (after["main\0\0\0\0"].0, new.clone()));
            assert!(after["main\0\0\0\0"].0 == 3000_usize.div_ceil(chip.page_size), "it keeps its room");
            assert_eq!(after.len(), 2, "the change is used up");
            sent += difference.len();
            whole += new.len();
            old = new;
        }
        assert!(sent * 2 < whole, "{sent} bytes instead of {whole}");
    }
}

/// Boot comes first. Without one, or with a damaged one, main starts by itself.
#[test]
fn without_boot() {
    for chip in CHIPS {
        let page = |files: &mut Files<Memory>| files.start() / chip.page_size;
        assert_eq!(page(&mut Files::new(Memory::new(*chip), CELLS)), 0, "there is nothing to start");
        let mut files = Files::new(Memory::new(*chip), CELLS);
        // As `mote run` has it for a single program: the files work.
        assert!(files.create(name(b"data"), 3) && files.write(name(b"data"), 0, 5));
        assert_eq!(files.read(name(b"data"), 0), 5);
        assert!(files.save(name(b"main"), 0, &program("print 5")));
        let main = files.find(name(b"main")).first_page();
        assert_eq!(page(&mut files), main);
        // Boot is a file like any other, so a program that runs can also write a new one.
        assert!(files.save(name(b"change"), 0, &program("print 6")) && files.update(name(b"boot"), name(b"change")));
        let boot = files.find(name(b"boot")).first_page();
        assert_eq!(page(&mut files), boot);
        assert!(!files.delete(name(b"boot")), "now it runs itself");
        // Now one bit of it is wrong.
        let mut bytes = files.into_flash().bytes().to_vec();
        bytes[boot * chip.page_size + 8] ^= 1;
        let mut files = Files::new(Memory::with(*chip, bytes), CELLS);
        assert_eq!(page(&mut files), main);
        assert!(files.delete(name(b"boot")));
        assert_eq!(page(&mut files), main);
    }
}

/// Which program comes next: the same question with files and with one program alone.
#[test]
fn one_program_alone_is_main() {
    let mut files = Files::new(Memory::new(named("ch32v003")), CELLS);
    assert!(files.save(name(b"main"), 0, &program("print 5")));
    let mut with_files = Programs::new(files);
    let mut alone = Programs::new(OnlyMain);
    // It starts, and when it has ended there is nothing more to do.
    assert_eq!((with_files.next_place(), with_files.next_place()), (Some(2 * named("ch32v003").page_size), None));
    assert_eq!((alone.next_place(), alone.next_place()), (Some(0), None));
    // With files it can ask for itself, and then it gets one more turn at the end.
    assert!(with_files.store.run(name(b"main")) && !with_files.store.run(name(b"boot")));
    assert!(
        with_files.next_place().is_some() && with_files.next_place().is_some() && with_files.next_place().is_none()
    );
    // Alone it has nothing to ask for: the program gets its own answers.
    let text = program("print 1");
    for function in [function::RUN, function::FILE_READ, function::FILE_WRITE, function::PRINT_LINE] {
        assert_eq!(alone.call(function, &[0, 0, 0], &Program::open(&text).unwrap()), None);
    }
}

/// A superblock that has worn out takes no new files, but the old ones are still there.
#[test]
fn a_worn_out_superblock() {
    for page in [0, 1] {
        let mut files = Files::new(with_boot(named("ch32v003"), &program("sleep 60")), CELLS);
        assert!(files.create(name(b"log"), 3) && files.write(name(b"log"), 0, 77));
        assert!(files.create(name(b"data"), 3) && files.write(name(b"data"), 0, 5));
        let mut flash = files.into_flash();
        flash.worn_out = Some(page);
        for _ in 0..5 {
            let mut files = Files::new(flash, CELLS);
            assert_eq!((files.read(name(b"data"), 0), files.read(name(b"log"), 0)), (5, 77));
            for value in 6..20 {
                assert!(!files.write(name(b"data"), 0, value) && !files.write(name(b"log"), 0, value));
            }
            flash = files.into_flash();
        }
    }
}

/// Neither the program that runs nor boot can be taken away.
#[test]
fn a_running_program_stays() {
    let main = program("do : sleep 5 : loop");
    let other = program("do : sleep 6 : loop");
    let mut files = Files::new(with_boot(named("ch32v002"), &program("sleep 60")), CELLS);
    assert_eq!(files.start(), files.find(name(b"boot")).first_page() * 256);
    assert!(!files.run(name(b"main")) && !files.is_next());
    assert!(files.save(name(b"main"), 0, &main));
    assert!(files.save(name(b"change"), 0, &other));
    assert!(files.run(name(b"main")) && files.is_next());
    assert_eq!(files.start(), files.find(name(b"main")).first_page() * 256);
    let before = contents(&files);
    assert!(
        !files.delete(name(b"main"))
            && !files.write(name(b"main"), 0, 5)
            && !files.update(name(b"main"), name(b"change"))
    );
    assert!(!files.save(name(b"main"), 0, &[0; 4]));
    assert_eq!(contents(&files), before);
    // It has ended, and boot is back.
    assert_eq!(files.start(), files.find(name(b"boot")).first_page() * 256);
    assert!(files.update(name(b"main"), name(b"change")));
    // A program that needs more memory than there is does not start, and does not take the place of a good one.
    let large = program("dim list(2000) : list(5) = adc.read(1) : print list(adc.read(1))");
    assert!(files.save(name(b"change"), 0, &large));
    assert!(!files.update(name(b"main"), name(b"change")));
    assert!(files.save(name(b"large"), 0, &large));
    assert!(!files.run(name(b"large")) && files.run(name(b"main")));
}

/// Whatever is in the flash, nothing goes wrong: no crash, and nothing outside of the files.
#[test]
fn any_bytes() {
    let mut random = Random(99);
    let programs = [program("sleep 5"), program("print 1 : sleep 5")];
    // Small pages, and sometimes large ones with less flash, because there are so many bytes in it.
    let large = named("esp32c6").with_size(0x8_0000).unwrap();
    for round in 0..400 {
        let chip = if round % 8 == 7 { large } else { [named("ch32v002"), named("ch32v003")][round % 2] };
        let entry_length = if chip == large { 16 } else { 12 };
        let mut bytes: Vec<u8> = (0..chip.size).map(|_| random.below(256) as u8).collect();
        // Most of them have a superblock with any entries and the right checksum.
        if round % 8 > 1 {
            bytes[..3].copy_from_slice(&[0xf1, (chip.page_size / 64) as u8, (chip.size / chip.page_size) as u8]);
            let length = chip.page_size - 4;
            for name in [&b"data\0\0\0\0"[..], b"main\0\0\0\0", b"change\0\0"].iter().enumerate() {
                bytes[4 + name.0 * entry_length..][..8].copy_from_slice(name.1);
            }
            let sum = checksum(&bytes[..length]).to_le_bytes();
            bytes[length..length + 4].copy_from_slice(&sum);
            let change = 256 * usize::from(bytes[4 + 2 * entry_length + 8]) % chip.size;
            bytes[change] = CHANGE;
        }
        let mut files = Files::new(Memory::with(chip, bytes), CELLS);
        files.start();
        for number in 0..20 {
            act(&mut files, &programs, round * 20 + number);
            files.run(name(b"main"));
            files.start();
        }
        list(&files);
    }
}

fn output(flash: Memory, sleeps: u32) -> (String, Memory, Stop) {
    let mut output = Vec::new();
    let mut board = Board::new(&mut output);
    board.style = Style::Plain;
    board.programs = Programs::new(Files::new(flash, CELLS));
    let stop = run_files(&mut board, &Limits { sleeps, busy: 100_000, ..Limits::default() }).unwrap().stop;
    let flash = board.programs.store.flash().clone();
    (String::from_utf8(output).unwrap(), flash, stop)
}

/// The boot of the examples with a main that works, with one that does not, and with a new one that comes in between.
#[test]
fn boot_and_main() {
    let boot = program(include_str!("../../../examples/boot.bas"));
    for chip in CHIPS {
        let save = |flash: Memory, file: Name, bytes: &[u8]| {
            let mut files = Files::new(flash, CELLS);
            assert!(files.save(file, 0, bytes));
            files.into_flash()
        };
        let lines = |text: &str| text.lines().map(String::from).collect::<Vec<_>>();
        // Without a main, boot tries it three times, and then it only reports.
        let (text, flash, _) = output(with_boot(*chip, &boot), 4);
        assert_eq!(
            lines(&text)[..4],
            ["file.create \"data\", 15", "file.write \"data\", 0, 1", "radio.send 1, 0", "sleep 600"]
        );
        assert_eq!(lines(&text)[lines(&text).len() - 2..], ["radio.send 1, 3", "sleep 600"]);
        // The first main arrives whole. It ends at once, every time.
        let bad = program("print \"bad\"");
        let (text, flash, stop) = output(save(flash, name(b"change"), &bad), 1);
        assert_eq!(text.matches("bad\n").count(), 3, "{text}");
        assert!(
            text.starts_with("file.update \"main\", \"change\"\nfile.write \"data\", 0, 0\n") && stop == Stop::Sleeps
        );
        // A better one comes as a change, and says that it works.
        let good = program("do : print \"good\" : sleep 5 : file.write \"data\", 0, 0 : loop");
        let mut flash = save(flash, name(b"change"), &change(&bad, &good));
        for _ in 0..5 {
            let (text, next, stop) = output(flash, 3);
            assert_eq!((text.matches("good\n").count(), stop), (3, Stop::Sleeps), "{text}");
            flash = next;
        }
        // A program that ends and starts again for ever is found out, too.
        let forever = program("do : run \"main\" : sleep 1 : loop");
        let (_, _, stop) = output(save(with_boot(*chip, &forever), name(b"main"), &bad), 1);
        assert_eq!(stop, Stop::Busy);
    }
}

/// These bytes, and empty flash up to this length.
fn with_nothing(bytes: &[u8], length: usize) -> Vec<u8> {
    let mut all = bytes.to_vec();
    all.resize(length, 0xff);
    all
}

/// A firmware as a compiler writes it: the head, a list of three pieces, and their bytes.
fn elf(firmware: &[u8], place: usize) -> Vec<u8> {
    let word = |number: usize| (number as u32).to_le_bytes();
    let mut elf = b"\x7fELF".to_vec();
    elf.resize(28, 0);
    elf.extend(word(52));
    elf.resize(42, 0);
    elf.extend([32, 0, 3, 0]);
    elf.resize(52, 0);
    // The third one is for the RAM and has no bytes in the file.
    let pieces = [(148, place, 150), (298, place + 150, firmware.len() - 150), (0, 0x2000_0000, 0)];
    for (from, place, size) in pieces {
        elf.extend([1, from, 0, place, size, size, 0, 0].iter().flat_map(|number| word(*number)));
    }
    elf.extend(firmware);
    elf
}

/// The first flash of a CH32: the firmware as it is, and the files in the next page behind it.
#[test]
fn the_first_flash() {
    let main = program("print 5");
    for chip in CHIPS.iter().filter(|chip| chip.is_behind_firmware) {
        // The end of the firmware is one byte in front of a page, just there, and one behind.
        for (length, files_at) in [(2047, 2048), (2048, 2048), (2049, 2048 + chip.page_size)] {
            let firmware: Vec<u8> = (0..length).map(|byte| byte as u8 & 0x7f).collect();
            // The processor sees its flash at 0, too.
            for place in [0, 0x0800_0000] {
                let (image, chip) = with_chip(&elf(&firmware, place), *chip).unwrap();
                assert_eq!(image, firmware);
                assert_eq!(
                    (chip.files_at, chip.end()),
                    (files_at, CHIPS.iter().find(|c| c.name == chip.name).unwrap().end())
                );
                let mut files = Files::new(with_boot(chip, &program("run \"main\"")), CELLS);
                assert!(files.save(name(b"main"), 0, &main));
                let image = together(image, chip, used(files.flash())).unwrap();
                // Two superblocks, one page for boot and one for main.
                assert_eq!(image.len(), files_at + 4 * chip.page_size);
                assert_eq!(image[..files_at], with_nothing(&firmware, files_at));
                assert_eq!(image[files_at..], files.flash().bytes()[..4 * chip.page_size]);
                // The whole flash, as the sensor sees it.
                let flash = with_nothing(&image, chip.end())[files_at..].to_vec();
                let recognised = recognise(&flash).unwrap().chip;
                assert!(recognised.is_like(chip) && recognised.numbers <= chip.numbers, "{}", chip.name);
            }
        }
        // A firmware without files has one program in the same place, and nothing else is there.
        let firmware = vec![1; 3000];
        let (image, small) = with_chip(&elf(&firmware, 0), *chip).unwrap();
        let image = together(image, small, &main).unwrap();
        assert_eq!(image[small.files_at..], main);
        assert!(together(firmware.clone(), small, &vec![0; small.size + 1]).is_err());
        // 1 KB has to be left.
        assert!(with_chip(&elf(&vec![1; chip.end() - 1024], 0), *chip).is_ok());
        assert!(with_chip(&elf(&vec![1; chip.end() - 1023], 0), *chip).is_err());
        assert!(with_chip(&elf(&vec![1; chip.end() + 1], 0), *chip).is_err());
        // Bytes alone do not say where a firmware ends: there may be a program behind it.
        assert!(with_chip(&firmware, *chip).is_err());
        let elf = elf(&firmware, 0);
        assert!(with_chip(&elf[..elf.len() - 1], *chip).is_err(), "the end is missing");
        assert!(with_chip(&elf[..60], *chip).is_err(), "nothing is there");
        assert!(with_chip(&self::elf(&firmware, 0x4200_0000), *chip).is_err(), "this is no place in the flash");
    }
}

/// The first flash of an ESP32: the files always begin at the same place.
#[test]
fn the_first_flash_with_partitions() {
    for chip in CHIPS.iter().filter(|chip| !chip.is_behind_firmware) {
        let files = Files::new(with_boot(*chip, &program("run \"main\"")), CELLS);
        // The boot loader and the firmware end somewhere in front of the files.
        let mut whole = vec![0xff; chip.files_at - 100];
        whole[..200].fill(3);
        whole[..4].copy_from_slice(&[0xe9, 3, 2, 0x20]);
        let beginning = whole.clone();
        let (image, same) = with_chip(&whole, *chip).unwrap();
        assert_eq!(same, *chip);
        let image = together(image, *chip, used(files.flash())).unwrap();
        // Two superblocks and boot.
        assert_eq!(image.len(), chip.files_at + 3 * chip.page_size);
        assert_eq!(image[..beginning.len()], beginning);
        let flash = with_nothing(&image, chip.end())[chip.files_at..].to_vec();
        assert_eq!(recognise(&flash).unwrap().bytes(), files.flash().bytes());
        // Nothing may be where the files go.
        whole.resize(chip.files_at, 0xff);
        whole.push(0);
        assert!(together(whole, *chip, used(files.flash())).is_err());
        assert!(with_chip(&elf(&[1; 200], 0), *chip).is_err(), "the boot loader is missing");
    }
}

/// The firmware of each chip has as much flash and memory as this list says, and pages of the same size.
#[test]
fn the_chips_are_as_in_their_firmware() {
    let ports = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports");
    let read = |file: String| std::fs::read_to_string(ports.join(file)).unwrap();
    // The number behind `name: usize = `, as Rust writes it.
    let constant = |text: &str, name: &str| {
        let (_, rest) = text.split_once(&format!("const {name}: usize = ")).unwrap();
        let number = rest.split_once(';').unwrap().0.replace('_', "");
        match number.strip_prefix("0x") {
            Some(digits) => usize::from_str_radix(digits, 16).unwrap(),
            None => number.parse().unwrap(),
        }
    };
    for chip in CHIPS {
        if chip.name == "esp32c6" {
            // The firmware ends where the files begin.
            let row = format!("firmware, app,  factory,   0x10000, {:#x}\n", chip.files_at - 0x1_0000);
            assert!(read(String::from("esp32c6/partitions.csv")).contains(&row), "{row}");
            assert_eq!(constant(&read(String::from("esp32c6/src/main.rs")), "NUMBERS"), chip.numbers);
            continue;
        }
        let mut text = read(format!("ch32/src/chips/{}.rs", chip.name));
        // Three of them have a file in common.
        if text.contains("mod ch32v00x;") {
            text.push_str(&read(String::from("ch32/src/chips/ch32v00x.rs")));
        }
        assert_eq!(constant(&text, "NUMBERS"), chip.numbers, "{}", chip.name);
        assert_eq!(constant(&text, "PAGE_SIZE"), chip.page_size, "{}", chip.name);
        assert_eq!(constant(&text, "FLASH_LENGTH"), chip.end(), "{}", chip.name);
    }
    assert_eq!(std::fs::read_dir(ports.join("ch32/chips")).unwrap().count() + 1, CHIPS.len());
}

/// `mote chips` tells how many files there can be. So many can really be put there, and not one more.
#[test]
fn so_many_files_and_not_more() {
    for chip in CHIPS {
        let names: Vec<String> = (0..=most(*chip)).map(|number| format!("f{number}")).collect();
        let wishes: Vec<_> = names.iter().map(|name| (name.as_str(), "1")).collect();
        let (last, others) = wishes.split_last().unwrap();
        let files = with_wishes(empty(*chip), others).unwrap();
        assert!(with_wishes(files, &[*last]).is_err(), "{}", chip.name);
    }
}

/// With `--chip` a program has the memory of this chip, and the flash of a sensor brings its own chip with it.
#[test]
fn a_program_has_the_memory_of_its_chip() {
    let folder = std::env::temp_dir().join(format!("mote_basic_chip_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = |name: &str| folder.join(name).to_string_lossy().into_owned();
    let mote = |words: &[&str]| {
        let result = std::process::Command::new(env!("CARGO_BIN_EXE_mote")).args(words).output().unwrap();
        // Everything that it says, wherever it says it.
        (result.status.success(), String::from_utf8([result.stdout, result.stderr].concat()).unwrap())
    };
    // 500 numbers are more than a CH32V003 has, and less than a CH32V002 has.
    std::fs::write(path("large.bas"), "dim list(499) : list(499) = 7 : print list(499)").unwrap();
    std::fs::write(path("boot.bas"), "sleep 1 : run \"main\"").unwrap();
    assert!(mote(&["run", &path("large.bas"), "--chip", "ch32v002"]).0);
    let (is_good, text) = mote(&["run", &path("large.bas"), "--chip", "ch32v003"]);
    assert!(!is_good && text.contains("and there are 1280"), "{text}");
    assert!(!mote(&["run", &path("large.bas"), "--chip", "ch32v001"]).0);
    for (chip, prints_it) in [("ch32v002", true), ("ch32v003", false)] {
        let (boot, main) = (format!("boot={}", path("boot.bas")), format!("main={}", path("large.bas")));
        assert!(mote(&["files", &path(chip), "--chip", chip, &boot, &main]).0);
        let (is_good, text) = mote(&["run", &path(chip)]);
        assert!(is_good && text.contains("|  7") == prints_it, "{chip}: {text}");
    }
    // Two chips have the same flash. Without `--chip` the program gets the memory of the smaller one.
    std::fs::write(path("larger.bas"), "dim list(1999) : list(1999) = 7 : print list(1999)").unwrap();
    let (boot, main) = (format!("boot={}", path("boot.bas")), format!("main={}", path("larger.bas")));
    let (is_good, text) = mote(&["files", &path("both"), "--chip", "ch32x035", &boot, &main]);
    assert!(is_good && text.starts_with("ch32v006 or ch32x035: 216 pages of 256 bytes\n"), "{text}");
    for (options, prints_it) in [(&[][..], false), (&["--chip", "ch32v006"], false), (&["--chip", "ch32x035"], true)] {
        let (is_good, text) = mote(&[&["run", &path("both")], options].concat());
        assert!(is_good && text.contains("|  7") == prints_it, "{options:?}: {text}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}
