// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/rain.bas as native code.
#include "device.h"

#define CONTACT 0xc1
#define TIP 28 // hundredths of a millimetre for each tip

static int32_t hour[24];

static void report(int32_t now)
{
    int32_t total = 0, most = 0;
    for (int i = 0; i < 24; i++) {
        total += hour[i];
        if (hour[i] > most)
            most = hour[i];
    }
    radio_send(name("hour"), hour[now]);
    radio_send(name("day"), total);
    radio_send(name("strongest"), most);
}

void program(void)
{
    int32_t before = 0, now = 0, tips = 0, quiet = 0, fifths = 0, second = 0;
    for (;;) {
        int32_t level = pin_read(CONTACT);
        if (level != before) {
            time_pause(20);
            if (pin_read(CONTACT) == level) {
                before = level;
                if (level == 0) {
                    hour[now] += TIP;
                    tips++;
                    if (tips == 1)
                        radio_send(name("rain begins"), 1);
                    quiet = 0;
                }
            }
        }
        time_pause(200);
        fifths++;
        if (fifths == 5) {
            fifths = 0;
            second++;
            quiet++;
            if (quiet == 1800 && tips > 0) {
                radio_send(name("rain over"), tips * TIP);
                tips = 0;
            }
        }
        if (second == 3600) {
            second = 0;
            report(now);
            now = (now + 1) % 24;
            hour[now] = 0;
        }
    }
}
