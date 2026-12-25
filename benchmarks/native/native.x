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
dac_write = 0x720;
pin_read = 0x724;
screen_clear = 0x728;
screen_show = 0x72c;
screen_text = 0x730;
screen_number = 0x734;
screen_box = 0x738;
tone_play = 0x73c;

/* The compiler's own functions, for chips that cannot multiply or divide. A firmware has each of them once, for itself
   and for all programs, so they are not counted either. */
__mulsi3 = 0x740;
__divsi3 = 0x744;
__modsi3 = 0x748;
__udivsi3 = 0x74c;
__umodsi3 = 0x750;

SECTIONS
{
    .text 0x00000000 : { *(.text .text.*) *(.rodata .rodata.* .srodata*) }
    .bss 0x20000000 : { *(.bss .bss.* .sbss*) }
    /DISCARD/ : { *(.comment) *(.eh_frame*) }
}
