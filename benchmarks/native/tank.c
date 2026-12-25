// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/tank.bas as native code.
#include "device.h"

#define SENSOR 2
#define SAMPLES 9
#define POINTS 6
#define REPORT_EVERY 3600
#define CHECK_EVERY 60
#define ALARM 0xc4

static const int16_t reading[POINTS] = {410, 700, 1100, 1800, 2600, 3300};
static const int16_t litres[POINTS] = {0, 120, 400, 1000, 1650, 2000};

static int32_t litres_for(int32_t x)
{
    if (x <= reading[0])
        return 0;
    for (int i = 1; i < POINTS; i++) {
        if (x < reading[i]) {
            int32_t span = reading[i] - reading[i - 1];
            return litres[i - 1] + (litres[i] - litres[i - 1]) * (x - reading[i - 1]) / span;
        }
    }
    return litres[POINTS - 1];
}

void program(void)
{
    int32_t last = -1000, waited = 0;
    for (;;) {
        int32_t sample[SAMPLES];
        for (int i = 0; i < SAMPLES; i++) {
            sample[i] = adc_read(SENSOR);
            time_pause(20);
        }
        // Sort by insertion.
        for (int i = 1; i < SAMPLES; i++) {
            int32_t value = sample[i];
            int j = i - 1;
            while (j >= 0 && sample[j] > value) {
                sample[j + 1] = sample[j];
                j--;
            }
            sample[j + 1] = value;
        }
        int32_t spread = sample[SAMPLES - 2] - sample[1];
        int32_t volume = litres_for(sample[SAMPLES / 2]);
        waited += CHECK_EVERY;
        int32_t change = volume - last;
        if (change >= 20 || change <= -20 || waited >= REPORT_EVERY) {
            radio_send(name("litres"), volume);
            radio_send(name("spread"), spread);
            if (volume < last - 100)
                radio_send(name("used"), last - volume);
            last = volume;
            waited = 0;
        }
        pin_write(ALARM, volume < 50);
        sleep(CHECK_EVERY);
    }
}
