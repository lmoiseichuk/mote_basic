//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What the modules `pin` of all chips have in common.

use mote_machine::function::{self, Function};

/// Which pin a program sets, and whether it goes high. `None` if it calls something else.
///
/// `pin.write` says it with a number, `pin.high` and `pin.low` with their names.
pub fn written(function: Function, arguments: &[i32]) -> Option<(i32, bool)> {
    match (function, arguments) {
        (function::PIN_WRITE, [pin, level]) => Some((*pin, *level != 0)),
        (function::PIN_HIGH, [pin]) => Some((*pin, true)),
        (function::PIN_LOW, [pin]) => Some((*pin, false)),
        _ => None,
    }
}

/// The port, counted from 0 for port A, and the pin within the port. `None` if it is no such number.
///
/// Many chips give their pins a letter and a number, such as PC4. A program writes them as they stand on the
/// board: `pin.write &hC4, 1`. `&h` begins a number with sixteen digits, 0 to 9 and A to F, so the letter of
/// the pin is a digit itself.
pub fn port_and_pin(number: i32) -> Option<(usize, usize)> {
    // As a number without a sign, a negative one is very large, and no port is found below.
    let number = number as u32;
    let (port, pin) = match number {
        // One digit for the letter, one for the pin: `&hC4`.
        0..=0xff => (number >> 4, number & 0x0f),
        // Pins from 16 on have two digits: `&hA10` is PA16.
        _ => (number >> 8, number & 0xff),
    };
    match port {
        0x0a..=0x0f => Some((port as usize - 0x0a, pin as usize)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_ways_to_set_a_pin() {
        assert_eq!(written(function::PIN_WRITE, &[4, 0]), Some((4, false)));
        assert_eq!(written(function::PIN_WRITE, &[4, -1]), Some((4, true)));
        assert_eq!(written(function::PIN_HIGH, &[5]), Some((5, true)));
        assert_eq!(written(function::PIN_LOW, &[6]), Some((6, false)));
        // Reading is something else, and so is a call without its numbers.
        assert_eq!(written(function::PIN_READ, &[4]), None);
        assert_eq!(written(function::PIN_WRITE, &[4]), None);
    }

    #[test]
    fn the_letter_is_a_digit() {
        assert_eq!(port_and_pin(0xa0), Some((0, 0)));
        assert_eq!(port_and_pin(0xc4), Some((2, 4)));
        assert_eq!(port_and_pin(0xdf), Some((3, 15)));
        assert_eq!(port_and_pin(0xa10), Some((0, 16)));
        assert_eq!(port_and_pin(0xf17), Some((5, 23)));
        for wrong in [0, 4, 0x9f, 0x100, 0x9ff, 0x1000, 0xa000, -1, i32::MIN] {
            assert_eq!(port_and_pin(wrong), None, "{wrong}");
        }
    }
}
