// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/garden_light.bas as native code.
#include "device.h"

#define LIGHT 6
#define MOTION 0xd2
#define DIMMER 0
#define BATTERY 1
#define DUSK 250
#define DAWN 400
#define EVENING 14400
#define BRIGHT_TIME 45

static const int16_t curve[17] = {0,   3,   12,  30,  60,   107,  173,  262, 377,
                                  521, 697, 909, 1159, 1450, 1786, 2170, 4095};

static void fade(int32_t wanted)
{
    static int32_t level;
    while (level != wanted) {
        level += level < wanted ? 1 : -1;
        dac_write(DIMMER, curve[level]);
        time_pause(40);
    }
}

void program(void)
{
    int32_t l = 0, night = 0, lit = 0, visitors = 0, bright = 0;
    for (;;) {
        l = (l * 3 + adc_read(LIGHT)) / 4;
        if (night == 0 && l < DUSK) {
            night = 1;
            lit = EVENING;
            radio_send(name("dusk"), l);
        } else if (night == 1 && l > DAWN) {
            night = 0;
            lit = 0;
            radio_send(name("dawn"), visitors);
            visitors = 0;
        }
        if (night) {
            if (pin_read(MOTION)) {
                if (bright == 0)
                    visitors++;
                bright = BRIGHT_TIME;
            }
            int32_t wanted = 0;
            if (lit > 0) {
                lit--;
                wanted = 5;
            }
            if (bright > 0) {
                bright--;
                wanted = 16;
            }
            if (adc_read(BATTERY) < 1950)
                wanted /= 2;
            fade(wanted);
            if (wanted > 0)
                time_pause(1000);
            else
                sleep(1);
        } else {
            fade(0);
            sleep(60);
        }
    }
}
