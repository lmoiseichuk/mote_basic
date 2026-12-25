// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/thermostat.bas as native code.
#include "device.h"

#define SENSOR 1
#define KNOB 2
#define LIGHT 6
#define HEATER 0xc4
#define LED 0xd2
#define HYSTERESIS 3
#define NIGHT_DROP 40

// ADC value and temperature, from cold to hot.
static const int16_t table[][2] = {{3354, -100}, {2965, 0},   {2475, 100}, {1949, 200},
                                   {1466, 300},  {1072, 400}, {774, 500}};

static int32_t temperature(int32_t x)
{
    if (x > 3354 || x < 774)
        return -1000;
    const int16_t(*p)[2] = table;
    do
        p++;
    while (x < p[0][0]);
    return p[-1][1] + (p[0][1] - p[-1][1]) * (p[-1][0] - x) / (p[-1][0] - p[0][0]);
}

void program(void)
{
    int32_t burning = 0, heating = 0, ticks = 0;
    for (;;) {
        int32_t t = temperature(adc_read(SENSOR));
        if (t == -1000) {
            pin_write(HEATER, 0);
            radio_send(name("sensor broken"), 1);
            sleep(60);
            continue;
        }
        int32_t target = 150 + adc_read(KNOB) * 100 / 4096;
        if (adc_read(LIGHT) < 300)
            target -= NIGHT_DROP;
        if (t < target - HYSTERESIS)
            burning = 1;
        if (t > target + HYSTERESIS)
            burning = 0;
        pin_write(HEATER, burning);
        pin_write(LED, burning);
        if (burning)
            heating++;
        ticks++;
        if (ticks >= 30) {
            radio_send(name("temperature"), t);
            radio_send(name("target"), target);
            radio_send(name("heating"), heating * 100 / ticks);
            ticks = 0;
            heating = 0;
        }
        sleep(10);
    }
}
