// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/pump.bas as native code.
#include "device.h"

#define PROBE 2
#define BATTERY 3
#define EMPTY 115
#define PUMP 4
#define LAMP 5
#define TOO_DRY 400
#define WET_ENOUGH 600
#define LONGEST_RUN 300
#define PAUSE_AFTER 3600

static int32_t average(int32_t channel)
{
    int32_t total = 0;
    for (int i = 1; i <= 8; i++) {
        total += adc_read(channel);
        time_pause(5);
    }
    return total / 8;
}

void program(void)
{
    int32_t moisture = 0, running = 0, seconds = 0, rest = 0;
    for (;;) {
        int32_t volts = adc_read(BATTERY) * 990 / 4096;
        if (volts < EMPTY) {
            pin_write(PUMP, 0);
            pin_write(LAMP, 1);
            running = 0;
        } else {
            pin_write(LAMP, 0);
            moisture = average(PROBE);
            if (running == 0 && moisture < TOO_DRY && rest == 0) {
                running = 1;
                seconds = 0;
                pin_write(PUMP, 1);
            }
            if (running == 1) {
                seconds++;
                if (moisture > WET_ENOUGH || seconds > LONGEST_RUN) {
                    running = 0;
                    pin_write(PUMP, 0);
                    rest = PAUSE_AFTER;
                }
            }
            if (rest > 0)
                rest--;
        }
        radio_send(name("moisture"), moisture);
        radio_send(name("battery"), volts);
        radio_send(name("pump"), running);
        sleep(1);
    }
}
