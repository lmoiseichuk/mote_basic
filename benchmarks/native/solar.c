// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/solar.bas as native code.
#include "device.h"

#define PANEL 0
#define CELL 1
#define CURRENT 2
#define LOAD 0xc4
#define FULL 4150
#define LOW 3400
#define RECOVERED 3650

static int32_t millivolts(int32_t channel, int32_t divider)
{
    int32_t sum = 0;
    for (int n = 1; n <= 16; n++)
        sum += adc_read(channel);
    int32_t reference = adc_read(8);
    if (reference == 0)
        reference = 1490;
    return sum / 16 * 1200 * divider / reference;
}

void program(void)
{
    int32_t best = 0, charged = 0, drawn = 0, off = 0, dark = 0, days = 0, count = 0;
    for (;;) {
        int32_t p = millivolts(PANEL, 11);
        int32_t c = millivolts(CELL, 2);
        int32_t i = (millivolts(CURRENT, 1) - 1650) * 10;
        if (i > -5 && i < 5)
            i = 0;
        if (i > 0)
            charged += i / 6;
        else
            drawn -= i / 6;
        if (c < LOW) {
            pin_write(LOAD, 0);
            if (off == 0)
                radio_send(TEXT("load off"), c);
            off = 1;
        } else if (c > RECOVERED && off == 1) {
            pin_write(LOAD, 1);
            radio_send(TEXT("load on"), c);
            off = 0;
        }
        if (p > best)
            best = p;
        if (p < 3000)
            dark++;
        else
            dark = 0;
        if (dark == 6) {
            days++;
            radio_send(TEXT("day"), days);
            radio_send(TEXT("charged"), charged / 10);
            radio_send(TEXT("drawn"), drawn / 10);
            radio_send(TEXT("best panel"), best);
            charged = 0;
            drawn = 0;
            best = 0;
        }
        count++;
        if (count % 6 == 0) {
            radio_send(TEXT("panel"), p);
            radio_send(TEXT("cell"), c);
            radio_send(TEXT("current"), i);
            if (c >= FULL)
                radio_send(TEXT("full"), 1);
        }
        sleep(600);
    }
}
