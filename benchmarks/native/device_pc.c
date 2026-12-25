// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// The device functions on a PC, with the same readings and the same end as freebasic/mote_pc.bas. So a native
// version has to print the same as the BASIC program; sizes.sh checks it.
#include "device.h"
#include <stdio.h>
#include <stdlib.h>

void program(void);

static void called(int lines)
{
    static int calls, printed;
    calls++;
    printed += lines;
    if (calls == 400000 || printed == 20000)
        exit(0);
}

static int32_t by_chance(int32_t number, int32_t channel)
{
    int32_t x = (number * 7919 + channel * 3571 + 4321) % 46337;
    return (x * x + x) % 46337 % 4096;
}

int32_t adc_read(int32_t channel)
{
    static int32_t taken[256];
    int32_t n = taken[channel]++, steps = channel % 2 == 0 ? 256 : 16;
    int32_t first = by_chance(n / steps, channel), second = by_chance(n / steps + 1, channel);
    called(0);
    return first + (second - first) * (n % steps) / steps;
}

int32_t pin_read(int32_t pin)
{
    static int32_t taken[256];
    int32_t n = taken[pin]++, steps = by_chance(n / 64, pin + 256) % 2 ? 8 : 64;
    called(0);
    return by_chance(n / steps, pin) % 2;
}

// What all others do is one line of text.
#define REPORT(...) printf(__VA_ARGS__), putchar('\n'), called(1)

void print_text(const char *text, int length) { printf("%.*s", length, text); }
void print_number(int32_t number) { printf(number < 0 ? "%d " : " %d ", number); }
void print_end(void) { putchar('\n'); }
void time_pause(int32_t milliseconds) { (void)milliseconds, called(0); }
void sleep(int32_t seconds) { REPORT("sleep %d", seconds); }
void pin_write(int32_t pin, int32_t level) { REPORT("pin.write %d, %d", pin, level); }
void dac_write(int32_t channel, int32_t value) { REPORT("dac.write %d, %d", channel, value); }
void radio_send(int32_t name, int32_t value)
{
    static const char *names[256] = {
#define NAME(number, text) [number] = text,
#include "names.h"
    };
    REPORT("radio.send \"%s\", %d", names[name], value);
}
void screen_clear(void) { REPORT("screen.clear"); }
void screen_show(void) { REPORT("screen.show"); }
void screen_text(int32_t x, int32_t y, const char *text, int length)
{
    REPORT("screen.text %d, %d, \"%.*s\"", x, y, length, text);
}
void screen_number(int32_t x, int32_t y, int32_t value) { REPORT("screen.number %d, %d, %d", x, y, value); }
void screen_box(int32_t x, int32_t y, int32_t width, int32_t height)
{
    REPORT("screen.box %d, %d, %d, %d", x, y, width, height);
}
void tone_play(int32_t frequency, int32_t milliseconds) { REPORT("tone.play %d, %d", frequency, milliseconds); }

// One file is enough here, and it always has room.
static int32_t numbers[64];
void file_create(const char *file, int length, int32_t count) { REPORT("file.create \"%.*s\", %d", length, file, count); }
void file_write(const char *file, int length, int32_t index, int32_t value)
{
    numbers[index] = value;
    REPORT("file.write \"%.*s\", %d, %d", length, file, index, value);
}
int32_t file_read(const char *file, int length, int32_t index)
{
    (void)file, (void)length, called(0);
    return numbers[index];
}

int main(void)
{
    program();
    return 0;
}
