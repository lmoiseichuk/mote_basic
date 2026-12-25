// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/chart.bas as native code.
#include "device.h"

#define SENSOR 1

static int16_t history[64];

void program(void)
{
    int32_t low = 9999, high = -9999, n = 0;
    for (;;) {
        int32_t t = adc_read(SENSOR) * 3300 / 4096 - 500;
        if (t < low)
            low = t;
        if (t > high)
            high = t;
        history[n] = t;
        n = (n + 1) % 64;
        screen_clear();
        screen_text(0, 0, TEXT("now"));
        screen_number(40, 0, t);
        screen_text(0, 8, TEXT("min"));
        screen_number(40, 8, low);
        screen_text(0, 16, TEXT("max"));
        screen_number(40, 16, high);
        int32_t range = high - low;
        if (range < 10)
            range = 10;
        for (int i = 0; i < 64; i++) {
            int32_t height = (history[(n + i) % 64] - low) * 40 / range;
            if (height > 0)
                screen_box(i * 2, 64 - height, 1, height);
        }
        screen_show();
        time_pause(1000);
    }
}
