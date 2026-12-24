//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The division of the firmware for chips that cannot divide, compared with the one of the PC's processor.

// The file belongs to the firmware, and `path` makes it a part of this test as well.
#[path = "../../../ports/ch32/src/division.rs"]
mod division;

use division::{divide, divide_with_signs};

/// The ends of the range, the numbers around every power of two, and a few others.
fn numbers() -> Vec<u32> {
    let mut numbers = vec![0, 3, 7, 10, 100, 1000, 123_456_789, u32::MAX - 1];
    for bit in 0..32 {
        let power = 1_u32 << bit;
        numbers.extend([power - 1, power, power + 1]);
    }
    numbers
}

#[test]
fn it_divides_like_the_processor() {
    let numbers = numbers();
    for &left in &numbers {
        for &right in &numbers {
            // Whatever the program divides by 0 never gets here. It comes back all the same.
            if right == 0 {
                divide(left, right);
                continue;
            }
            assert_eq!(divide(left, right), (left / right, left % right), "{left} / {right}");
            // The same bits as numbers with a sign. `wrapping` is for the smallest number divided by -1.
            let (left, right) = (left as i32, right as i32);
            let wanted = (left.wrapping_div(right), left.wrapping_rem(right));
            assert_eq!(divide_with_signs(left, right), wanted, "{left} / {right}");
        }
    }
}
