// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/meter.bas as native code.
#include "device.h"

#define CONTACT 0xc1
#define STARTS 0
#define LITRES 1

void program(void)
{
    file_create(TEXT("data"), 15);
    int32_t total = file_read(TEXT("data"), LITRES), last = 0;
    for (;;) {
        for (int i = 0; i < 36000; i++) {
            int32_t level = pin_read(CONTACT);
            if (level < last)
                total++;
            last = level;
            time_pause(100);
        }
        radio_send(name("litres"), total);
        file_write(TEXT("data"), LITRES, total);
        file_write(TEXT("data"), STARTS, 0);
    }
}
