//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! A number as decimal text, without Rust's own formatting, which would cost a small chip several
//! kilobytes.

/// The longest number is -2147483648: a sign and ten digits.
pub const LONGEST: usize = 11;

/// Write `value` in decimal into the end of `buffer`, and give the part that is used.
///
/// `'a` is a lifetime: it tells the compiler that the text returned lies inside the caller's buffer
/// and cannot outlive it.
pub fn decimal<'a>(value: i32, buffer: &'a mut [u8; LONGEST]) -> &'a [u8] {
    // The digits come out last one first, so the buffer is filled from its end. `unsigned_abs`
    // also works for -2147483648, whose positive counterpart does not fit into an `i32`.
    let mut rest = value.unsigned_abs();
    let mut start = LONGEST;
    loop {
        start = start.saturating_sub(1);
        put(buffer, start, b'0' + (rest % 10) as u8);
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    if value < 0 {
        start = start.saturating_sub(1);
        put(buffer, start, b'-');
    }
    match buffer.get(start..) {
        Some(text) => text,
        None => &[],
    }
}

/// Store a byte, if its place exists. `get_mut` gives `None` outside the buffer, where `buffer[index]`
/// would stop the whole firmware.
fn put(buffer: &mut [u8; LONGEST], index: usize, byte: u8) {
    if let Some(place) = buffer.get_mut(index) {
        *place = byte;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;

    #[test]
    fn numbers_come_out_as_rust_writes_them() {
        for value in [0, 7, -7, 10, 521, -40000, i32::MAX, i32::MIN] {
            let mut buffer = [0; LONGEST];
            assert_eq!(decimal(value, &mut buffer), value.to_string().as_bytes());
        }
    }
}
