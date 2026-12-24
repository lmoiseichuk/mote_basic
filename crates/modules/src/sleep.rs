//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! A long sleep, made of the periods that a chip's wake-up unit can count.
//!
//! In deep sleep a CH32 keeps only its slow clock, which runs at about 128,000 ticks a second. The
//! wake-up unit divides it by one of 15 numbers and wakes the chip after 1 to 64 of the divided ticks. Its
//! longest period is half a minute, so an hour takes about 118 of them. In between the chip is awake for a
//! few microseconds.

/// What the wake-up unit is set to for one period.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Period {
    /// The divider, as its register wants it: 1 to 15.
    pub divider: u8,
    /// The number of divided ticks: 1 to 64.
    pub count: u8,
}

/// The smallest divider that is worth a sleep, 128 ticks or about a millisecond. What remains of a sleep
/// below that is left out.
const SMALLEST: u8 = 8;
const LARGEST: u8 = 15;

/// How many ticks of the slow clock make one tick behind this divider.
fn ticks(divider: u8) -> u32 {
    match divider {
        15 => 61_440,
        14 => 10_240,
        // 1, 2, 4 and so on up to 4,096: a 1 that moves up by one bit each time.
        _ => 1 << (divider - 1),
    }
}

/// The longest period that fits into the ticks of the slow clock that are left. Its length is taken off
/// them. `None` means that the sleep is over.
pub fn next_period(left: &mut u32) -> Option<Period> {
    let mut divider = LARGEST;
    while ticks(divider) > *left {
        if divider == SMALLEST {
            return None;
        }
        divider -= 1;
    }
    let count = (*left / ticks(divider)).min(64);
    *left -= count * ticks(divider);
    Some(Period { divider, count: count as u8 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// All periods of a sleep, and the ticks that were left out at its end.
    fn periods(ticks: u32) -> (Vec<Period>, u32) {
        let mut left = ticks;
        let mut periods = Vec::new();
        while let Some(period) = next_period(&mut left) {
            periods.push(period);
        }
        (periods, left)
    }

    /// The numbers from the manual, for the dividers that are used.
    #[test]
    fn the_dividers_of_the_chip() {
        let ticks: Vec<u32> = (SMALLEST..=LARGEST).map(ticks).collect();
        assert_eq!(ticks, [128, 256, 512, 1024, 2048, 4096, 10_240, 61_440]);
    }

    #[test]
    fn an_hour() {
        let (periods, left) = periods(3600 * 128_000);
        assert_eq!(periods[0], Period { divider: 15, count: 64 });
        assert_eq!((periods.len(), left), (118, 0));
    }

    /// Whatever the length, the periods make it up except for less than a millisecond, and every one of
    /// them is something the chip can be set to.
    #[test]
    fn nothing_is_lost() {
        for length in (0..2_000_000).step_by(997).chain([127, 128, u32::MAX]) {
            let (periods, left) = periods(length);
            let mut sum = 0;
            for period in &periods {
                assert!((SMALLEST..=LARGEST).contains(&period.divider) && (1..=64).contains(&period.count));
                sum += u32::from(period.count) * ticks(period.divider);
            }
            assert_eq!(sum + left, length);
            assert!(left < 128, "{left} left of {length}");
        }
    }
}
