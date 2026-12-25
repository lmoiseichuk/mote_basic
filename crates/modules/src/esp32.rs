//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What lies where in the flash of an ESP32-C6. The firmware has to know it, and so does `mote image`.
//!
//! The first 512 KB are for the native part: the boot loader, its table of partitions and the firmware. Everything behind
//! them belongs to the BASIC programs and files, up to the end of the flash. How large the flash is stands in front of the
//! boot loader, where `espflash save-image --flash-size` has written it. So one firmware is good for every size.

/// Here the files begin. The partition of the firmware ends here, see ports/esp32c6/partitions.csv.
pub const FILES_AT: usize = 0x8_0000;

/// How many bytes the files have, from the first four bytes of the flash. Without a boot loader they have none. The
/// processor cannot see more than 16 MB.
pub fn length_of_files(beginning: &[u8]) -> usize {
    match beginning {
        // The upper half of the fourth byte is 0 for 1 MB, 1 for 2 MB, 2 for 4 MB, 3 for 8 MB and 4 for 16 MB.
        [0xe9, _, _, size @ 0..=0x4f, ..] => (1 << 20 << (size >> 4)) - FILES_AT,
        _ => 0,
    }
}
