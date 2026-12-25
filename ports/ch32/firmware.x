/* mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
 *
 * What the linker has to know beyond the chip's own sizes, which it gets from the crate ch32-metapac.
 */

/* What the firmware leaves of the flash belongs to the BASIC programs and the files. They begin with the next page, because
 * a page is what the chip erases at once. `page_size` and `flash_length` come from the chip's own file, see src/program.rs.
 * `mote image` finds the same place on the PC, by the end of the firmware. The processor sees the flash at 0, but it can be
 * written only at 0x08000000. */
files_offset = (_data_lma + SIZEOF(.data) - ORIGIN(FLASH) + page_size - 1) / page_size * page_size;
files_begin = 0x08000000 + files_offset;
files_length = flash_length - files_offset;
ASSERT(flash_length == LENGTH(FLASH), "the chip's file has another FLASH_LENGTH than ch32-metapac")
ASSERT(files_offset + 1024 <= flash_length, "the firmware leaves less than 1 KB of the flash for a program")

/* The stack grows down from the end of the RAM. The interpreter takes about 100 bytes of it and a module less than that. */
ASSERT(ORIGIN(RAM) + LENGTH(RAM) - _ebss >= 512, "less than 512 bytes of RAM are left for the stack")

/* The letters of the module print_memory are at the very beginning of the RAM, where the probe finds them. */
SECTIONS
{
    .print ORIGIN(RAM) (NOLOAD) : { KEEP(*(.print)) } > RAM
}
INSERT BEFORE .data;
