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
void pin_write(int32_t pin, int32_t level);
void radio_send(const char *name, int length, int32_t value);
void time_pause(int32_t milliseconds);
void sleep(int32_t seconds);

// A text and its length, without the 0 that C puts behind it.
#define TEXT(text) text, sizeof(text) - 1
