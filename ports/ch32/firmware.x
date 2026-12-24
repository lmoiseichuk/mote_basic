/* mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
 *
 * What the linker has to know beyond the chip's own sizes, which it gets from the crate ch32-metapac.
 */

/* The firmware has the first 8 KB of the flash, and the BASIC program lies behind them, see src/program.rs. */
ASSERT(_data_lma + SIZEOF(.data) <= ORIGIN(FLASH) + 0x2000, "the firmware has grown into the place of the program")

/* The stack grows down from the end of the RAM. The interpreter takes about 100 bytes of it and a module less than that. */
ASSERT(ORIGIN(RAM) + LENGTH(RAM) - _ebss >= 512, "less than 512 bytes of RAM are left for the stack")

/* The letters of the module print_memory are at the very beginning of the RAM, where the probe finds them. */
SECTIONS
{
    .print ORIGIN(RAM) (NOLOAD) : { KEEP(*(.print)) } > RAM
}
INSERT BEFORE .data;
