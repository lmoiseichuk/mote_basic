// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/alarm.bas as native code.
#include "device.h"

#define DOOR 0xc1
#define MOTION 0xc2
#define KEY 0xc3
#define SIREN 0xd4
#define LAMP 0xc4
#define EXIT_TIME 30
#define ENTRY_TIME 20
#define SIREN_TIME 180

enum { IDLE, LEAVING, ARMED, ENTERING, ALARM };

void program(void)
{
    int32_t state = IDLE, countdown = 0, events = 0, hits = 0, blink = 0, seconds = 0;
    for (;;) {
        int32_t open_door = pin_read(DOOR);
        int32_t moved = pin_read(MOTION);
        int32_t locked = pin_read(KEY) == 0;
        if (!locked && state != IDLE) {
            state = IDLE;
            radio_send(name("off"), events);
        }
        switch (state) {
        case IDLE:
            pin_write(SIREN, 0);
            pin_write(LAMP, 0);
            if (locked) {
                state = LEAVING;
                countdown = EXIT_TIME;
                events = 0;
            }
            break;
        case LEAVING:
            countdown--;
            blink = 1 - blink;
            pin_write(LAMP, blink);
            if (countdown == 0) {
                if (open_door) {
                    radio_send(name("door open"), 1);
                    countdown = EXIT_TIME;
                } else {
                    state = ARMED;
                    pin_write(LAMP, 0);
                    radio_send(name("on"), 1);
                }
            }
            break;
        case ARMED:
            if (open_door) {
                state = ENTERING;
                countdown = ENTRY_TIME;
            } else if (moved) {
                hits++;
                if (hits >= 3) {
                    state = ALARM;
                    countdown = SIREN_TIME;
                }
            } else {
                hits = 0;
            }
            break;
        case ENTERING:
            countdown--;
            if (countdown <= 0) {
                state = ALARM;
                countdown = SIREN_TIME;
            }
            break;
        case ALARM:
            if (countdown == SIREN_TIME) {
                events++;
                radio_send(name("alarm"), events);
            }
            pin_write(SIREN, 1);
            pin_write(LAMP, 1);
            countdown--;
            if (countdown == 0) {
                pin_write(SIREN, 0);
                hits = 0;
                state = ARMED;
            }
            break;
        }
        seconds++;
        if (seconds == 3600) {
            seconds = 0;
            radio_send(name("state"), state);
            radio_send(name("battery"), 1200 * 4096 / adc_read(8));
        }
        sleep(1);
    }
}
