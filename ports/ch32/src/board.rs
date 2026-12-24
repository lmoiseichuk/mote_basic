//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The board: the modules that this firmware was built with.
//!
//! A module is a [`Device`], just like the whole board: it answers the device functions that it knows and
//! gives `None` to all others. The board passes a call from one module to the next until one of them
//! answers. If none does, the program gets its own answer.
//!
//! A new module needs three things here: its place in the board, its start, and its turn in `call`.

use mote_machine::function::Function;
use mote_machine::interpreter::Device;
use mote_machine::program::Program;

pub struct Board {}

impl Board {
    /// Start all modules.
    pub fn new() -> Board {
        Board {}
    }
}

impl Device for Board {
    // Without any module nobody looks at the arguments.
    #[allow(unused_variables)]
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        None
    }
}
