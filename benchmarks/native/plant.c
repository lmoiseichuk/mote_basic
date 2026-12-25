// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/plant.bas as native code.
#include "device.h"

#define PROBE 2
#define BATTERY 3

void program(void)
{
    for (;;) {
        int32_t total = 0;
        for (int i = 1; i <= 8; i++)
            total += adc_read(PROBE);
        radio_send(TEXT("moisture"), total / 8);
        radio_send(TEXT("battery"), adc_read(BATTERY));
        sleep(3600);
    }
}
