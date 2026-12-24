//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Dividing, for chips that have no instruction for it.
//!
//! Wherever the firmware divides, the compiler calls a function with a fixed name, such as `__divsi3`. It
//! brings its own, and a firmware may have others with the same names. These take about half the flash. They
//! are no slower either, because most results on a sensor are small numbers.

/// Divide as on paper, only with the digits 0 and 1. Gives the quotient and the rest.
///
/// It takes as many rounds as the quotient has digits, so small results are quick. Nobody calls it with
/// `right` = 0, because Rust looks at that before it divides. It would still come back.
#[inline(never)]
pub fn divide(left: u32, right: u32) -> (u32, u32) {
    let (mut quotient, mut rest) = (0, left);
    // Write the right number under the left one, and move it to the left as far as it goes.
    let (mut part, mut digit) = (right, 1_u32);
    while part < rest && part >> 31 == 0 && digit != 0 {
        part <<= 1;
        digit <<= 1;
    }
    // On the way back, take it away wherever it fits, and note a 1 there.
    while digit != 0 {
        if rest >= part {
            rest -= part;
            quotient |= digit;
        }
        part >>= 1;
        digit >>= 1;
    }
    (quotient, rest)
}

/// The same with signs: the fraction is cut off, and the rest has the sign of the left number.
#[inline(never)]
pub fn divide_with_signs(left: i32, right: i32) -> (i32, i32) {
    // `unsigned_abs` is the number without its sign, also for the smallest one, which has no positive
    // counterpart among the numbers with a sign.
    let (quotient, rest) = divide(left.unsigned_abs(), right.unsigned_abs());
    let (quotient, rest) = (quotient as i32, rest as i32);
    // `^` compares the bits of two numbers. The highest one is the sign, and here it is set if the signs
    // are different.
    let quotient = if left ^ right < 0 { quotient.wrapping_neg() } else { quotient };
    let rest = if left < 0 { rest.wrapping_neg() } else { rest };
    (quotient, rest)
}

/// The names that the compiler calls. On a PC, where the tests run, it needs none of them.
#[cfg(target_arch = "riscv32")]
mod names {
    use super::{divide, divide_with_signs};

    // `no_mangle` keeps the name as it is written here. Rust usually makes a longer one of it.
    #[no_mangle]
    extern "C" fn __divsi3(left: i32, right: i32) -> i32 {
        divide_with_signs(left, right).0
    }

    #[no_mangle]
    extern "C" fn __modsi3(left: i32, right: i32) -> i32 {
        divide_with_signs(left, right).1
    }

    #[no_mangle]
    extern "C" fn __udivsi3(left: u32, right: u32) -> u32 {
        divide(left, right).0
    }

    #[no_mangle]
    extern "C" fn __umodsi3(left: u32, right: u32) -> u32 {
        divide(left, right).1
    }
}
