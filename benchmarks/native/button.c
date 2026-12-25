// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/button.bas as native code.
#include "device.h"

#define BUTTON 0xc1
#define LAMP 0
#define BUZZER 0xc5

static int32_t level, minutes, press;

static void show(void)
{
    dac_write(LAMP, level * level * 255);
    print_text(TEXT("level"));
    print_number(level);
    print_end();
    radio_send(TEXT("level"), level);
    radio_send(TEXT("press"), press);
}

static void chirp(int32_t length)
{
    pin_write(BUZZER, 1);
    time_pause(length);
    pin_write(BUZZER, 0);
    time_pause(100);
}

// 0 nothing for a second, 1 short, 2 long, 3 double
static int32_t wait_for_press(void)
{
    int32_t kind = 0, held = 0, i;
    for (i = 1; i <= 50; i++) {
        if (pin_read(BUTTON) == 0)
            break;
        time_pause(20);
    }
    if (i > 50)
        return 0;
    while (pin_read(BUTTON) == 0) {
        time_pause(20);
        held++;
        if (held == 40) {
            kind = 2;
            pin_write(BUZZER, 1);
        }
    }
    pin_write(BUZZER, 0);
    if (held >= 40)
        return kind;
    for (i = 1; i <= 15; i++) {
        time_pause(20);
        if (pin_read(BUTTON) == 0) {
            while (pin_read(BUTTON) == 0)
                time_pause(20);
            return 3;
        }
    }
    return 1;
}

void program(void)
{
    int32_t seconds = 0;
    for (;;) {
        press = wait_for_press();
        switch (press) {
        case 1:
            level++;
            if (level > 4)
                level = 0;
            show();
            break;
        case 2:
            level = level == 0 ? 4 : 0;
            show();
            break;
        case 3:
            minutes += 15;
            if (minutes > 60)
                minutes = 0;
            for (int32_t i = minutes / 15; i > 0; i--)
                chirp(100);
            print_text(TEXT("timer"));
            print_number(minutes);
            print_end();
            radio_send(TEXT("timer"), minutes);
            break;
        }
        if (press == 0 && minutes > 0) {
            seconds++;
            if (seconds >= 60) {
                seconds = 0;
                minutes--;
                if (minutes == 0) {
                    level = 0;
                    show();
                    chirp(1000);
                }
            }
        }
    }
}
