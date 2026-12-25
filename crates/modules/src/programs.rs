//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Which program runs. Every sensor asks in the same way: for `boot`, and if there is no good one, for `main`.
//!
//! What differs is who answers. [`Files`](crate::files::Files) looks into its list. [`OnlyMain`] is for a sensor that
//! nobody updates: there main lies right behind the firmware, and the answer is always this place. The compiler knows
//! that too, so nothing of the question is left in the flash.

use mote_machine::function::{self, Function};
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

/// The name of a program or another file: its letters as one number, so that two names are compared at once.
pub type Name = u64;
/// So many letters fit into it. A shorter name has zeros behind it. The translator refuses a longer one.
pub const LETTERS: usize = function::FILE_NAME;

/// The letters of a name as one number, the first letter in the lowest byte.
pub fn name(text: &[u8]) -> Name {
    let mut name = 0;
    for at in (0..LETTERS).rev() {
        name = name << 8 | Name::from(text.get(at).copied().unwrap_or(0));
    }
    name
}

/// The two programs that every sensor asks for. In all else they are like any other.
const BOOT: Name = Name::from_le_bytes(*b"boot\0\0\0\0");
const MAIN: Name = Name::from_le_bytes(*b"main\0\0\0\0");

/// Who knows where the programs lie.
pub trait Store {
    /// `run "main"`: this program is next. Gives false if there is no good program with this name.
    fn run(&mut self, name: Name) -> bool;

    /// Whether `run` has found a program, and it has not started yet.
    fn is_next(&self) -> bool;

    /// Where the program begins that is next. It runs from now on, and after it none is next.
    fn take_next(&mut self) -> usize;

    /// What programs can ask for: `run`, and the functions for files.
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32>;

    /// Where the program begins that has to start now: the one that `run` asked for, or else boot, or else main.
    fn start(&mut self) -> usize {
        if !self.is_next() && !self.run(BOOT) {
            self.run(MAIN);
        }
        self.take_next()
    }
}

/// One program and nothing else. It is main, and it lies at the very beginning.
///
/// A program cannot ask this one for anything: `run "main"` gives 0 and goes on, like every function that a sensor does
/// not have. To read the names alone would take 250 bytes of flash.
pub struct OnlyMain;

impl Store for OnlyMain {
    fn run(&mut self, name: Name) -> bool {
        name == MAIN
    }

    fn is_next(&self) -> bool {
        false
    }

    fn take_next(&mut self) -> usize {
        0
    }

    fn call(&mut self, _: Function, _: &[i32], _: &Program) -> Option<i32> {
        None
    }
}

/// One program after the other. This is also a device, because a program can ask for another one.
pub struct Programs<S> {
    pub store: S,
    /// Whether the program that ran last was not started by another one.
    was_first: bool,
}

impl<S: Store> Programs<S> {
    pub fn new(store: S) -> Programs<S> {
        Programs { store, was_first: false }
    }

    /// Where the program begins that has to run now. After every program that another one has started, it is boot's
    /// turn again. `None` means that the first one has ended without starting another: there is nothing more to do.
    pub fn next_place(&mut self) -> Option<usize> {
        let is_first = !self.store.is_next();
        if is_first && self.was_first {
            return None;
        }
        self.was_first = is_first;
        Some(self.store.start())
    }
}

impl<S: Store> Device for Programs<S> {
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        self.store.call(function, arguments, program)
    }
}
