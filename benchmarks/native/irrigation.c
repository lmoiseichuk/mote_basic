// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/irrigation.bas as native code.
#include "device.h"

#define BEDS 4
#define PUMP 0xc0
#define LIGHT 6
#define BATTERY 7
#define NIGHT_LEVEL 600
#define LONGEST 900
#define DAILY_LIMIT 2400

static const struct {
    uint8_t channel, valve;
    int16_t dry, wet;
} bed[BEDS] = {{0, 0xc1, 1500, 2100}, {1, 0xc2, 1500, 2100}, {2, 0xc3, 1200, 1900}, {5, 0xc5, 1700, 2200}};
static int32_t used[BEDS];

static int32_t average(int32_t channel)
{
    int32_t total = 0;
    for (int i = 1; i <= 8; i++) {
        total += adc_read(channel);
        time_pause(10);
    }
    return total / 8;
}

void program(void)
{
    int32_t was_dark = 0;
    for (int b = 0; b < BEDS; b++)
        pin_write(bed[b].valve, 0);
    pin_write(PUMP, 0);
    for (;;) {
        int32_t dark = adc_read(LIGHT) < NIGHT_LEVEL;
        if (dark && !was_dark) {
            for (int b = 0; b < BEDS; b++)
                used[b] = 0;
            radio_send(TEXT("night"), 1);
        }
        was_dark = dark;
        int32_t volts = adc_read(BATTERY) * 990 / 4096;
        for (int b = 0; b < BEDS; b++) {
            int32_t moisture = average(bed[b].channel);
            radio_send(TEXT("bed"), b);
            radio_send(TEXT("moisture"), moisture);
            if (dark && volts > 118 && moisture < bed[b].dry && used[b] < DAILY_LIMIT) {
                pin_write(bed[b].valve, 1);
                time_pause(500);
                pin_write(PUMP, 1);
                int32_t seconds = 0;
                do {
                    sleep(5);
                    seconds += 5;
                    moisture = average(bed[b].channel);
                } while (moisture < bed[b].wet && seconds < LONGEST);
                pin_write(PUMP, 0);
                time_pause(500);
                pin_write(bed[b].valve, 0);
                used[b] += seconds;
                radio_send(TEXT("watered"), seconds);
                if (seconds >= LONGEST && moisture < bed[b].dry)
                    radio_send(TEXT("leak?"), b);
            }
        }
        radio_send(TEXT("battery"), volts);
        sleep(600);
    }
}
