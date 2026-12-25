/* mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License

   How the linker puts a program together. Nothing runs these files, they are only measured. */
ENTRY(program)

/* The functions of device.h stand so near that the short form of a call reaches them. That is the best case for
   native code: in a real firmware some of them are farther away, and then a call takes 4 bytes and not 2. */
print_text = 0x700;
print_number = 0x704;
print_end = 0x708;
adc_read = 0x70c;
pin_write = 0x710;
radio_send = 0x714;
time_pause = 0x718;
sleep = 0x71c;

SECTIONS
{
    .text 0x00000000 : { *(.text .text.*) *(.rodata .rodata.* .srodata*) }
    .bss 0x20000000 : { *(.bss .bss.* .sbss*) }
    /DISCARD/ : { *(.comment) *(.eh_frame*) }
}
