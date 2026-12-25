//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Several devices together: who answers, and who is not even asked.

use mote_machine::function::{self, Function};
use mote_machine::interpreter::{Device, NoDevice};
use mote_machine::program::{checksum, Program, FIRST};

/// A device that has a single function. It counts how often it was asked for any.
struct Only {
    function: Function,
    answer: Option<i32>,
    asked: u32,
}

impl Only {
    fn new(function: Function, answer: i32) -> Only {
        Only { function, answer: Some(answer), asked: 0 }
    }
}

impl Device for Only {
    fn call(&mut self, function: Function, _: &[i32], _: &Program) -> Option<i32> {
        self.asked += 1;
        match function == self.function {
            true => self.answer,
            false => None,
        }
    }
}

/// A program file that is as good as empty. The devices here do not look at it, but `call` wants one.
fn with_program(test: impl FnOnce(&Program)) {
    let mut bytes = Vec::from([FIRST, 11, 0, 0, 0, 0, 0]);
    bytes.extend(checksum(&bytes).to_le_bytes());
    match Program::open(&bytes) {
        Ok(program) => test(&program),
        Err(fault) => panic!("this program cannot be opened: {fault:?}"),
    }
}

#[test]
fn no_device_has_no_function() {
    with_program(|program| {
        assert_eq!(NoDevice.call(function::ADC_READ, &[0], program), None);
        assert_eq!(NoDevice.call(function::PRINT_LINE, &[], program), None);
    });
}

#[test]
fn a_pair_has_what_one_of_the_two_has() {
    with_program(|program| {
        let mut pair = (Only::new(function::ADC_READ, 7), Only::new(function::PIN_READ, 8));
        assert_eq!(pair.call(function::ADC_READ, &[0], program), Some(7));
        assert_eq!(pair.1.asked, 0, "the first one had it, so the second is not asked");
        assert_eq!(pair.call(function::PIN_READ, &[0], program), Some(8));
        assert_eq!(pair.call(function::TIME_SLEEP, &[1], program), None);
        assert_eq!((pair.0.asked, pair.1.asked), (3, 2));
    });
}

#[test]
fn the_first_answer_counts() {
    with_program(|program| {
        let mut pair = (Only::new(function::ADC_READ, 7), Only::new(function::ADC_READ, 8));
        assert_eq!(pair.call(function::ADC_READ, &[0], program), Some(7));
    });
}

#[test]
fn pairs_of_pairs() {
    with_program(|program| {
        let first = (NoDevice, Only::new(function::ADC_READ, 1));
        let second = (Only::new(function::PIN_READ, 2), Only::new(function::TIME_SLEEP, 0));
        let mut all = (first, second);
        assert_eq!(all.call(function::ADC_READ, &[0], program), Some(1));
        assert_eq!(all.call(function::PIN_READ, &[0], program), Some(2));
        assert_eq!(all.call(function::TIME_SLEEP, &[5], program), Some(0));
        assert_eq!(all.call(function::PIN_WRITE, &[0, 1], program), None);
    });
}
