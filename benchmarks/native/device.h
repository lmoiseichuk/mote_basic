// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// What a program calls. In BASIC these are `print`, `sleep` and the device functions, and in a real firmware they
// are the same functions for both. So only their calls count here: they are declared and nowhere written, and
// native.x gives them addresses.
#include <stdint.h>

void print_text(const char *text, int length);
void print_number(int32_t number);
void print_end(void);
int32_t adc_read(int32_t channel);
void dac_write(int32_t channel, int32_t value);
int32_t pin_read(int32_t pin);
void pin_write(int32_t pin, int32_t level);
void radio_send(int32_t name, int32_t value);
void screen_clear(void);
void screen_show(void);
void screen_text(int32_t x, int32_t y, const char *text, int length);
void screen_number(int32_t x, int32_t y, int32_t value);
void screen_box(int32_t x, int32_t y, int32_t width, int32_t height);
void tone_play(int32_t frequency, int32_t milliseconds);
void time_pause(int32_t milliseconds);
void sleep(int32_t seconds);
void file_create(const char *file, int length, int32_t numbers);
void file_write(const char *file, int length, int32_t index, int32_t value);
int32_t file_read(const char *file, int length, int32_t index);

// A text and its length, without the 0 that C puts behind it.
#define TEXT(text) text, sizeof(text) - 1

// The number that stands for a name on the radio. sizes.sh writes names.h, with a line `NAME(1, "moisture")` for each
// one in examples/names.txt. All this happens while the compiler works, so of the names nothing is left in the program.
// One that is not in the list is an error.
void unknown_name(void) __attribute__((error("this name is not in examples/names.txt")));

__attribute__((always_inline)) static inline int32_t name(const char *wanted)
{
#define NAME(number, text) if (__builtin_strcmp(wanted, text) == 0) return number;
#include "names.h"
#undef NAME
    unknown_name();
    return 0;
}
