// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/greenhouse.bas as native code.
#include "device.h"

#define INSIDE 1
#define OUTSIDE 2
#define HUMIDITY 3
#define HEATER 0
#define FAN 0xc5
#define MIST 0xc6
#define TARGET 220
#define TOO_HOT 280
#define TOO_DRY 500
#define KP 12
#define KI 1
#define MOST 4095

// An LM35 gives 10 mV for each degree.
static int32_t degrees(int32_t channel)
{
    static int32_t smooth[2];
    int32_t *kept = &smooth[channel - INSIDE];
    int32_t value = adc_read(channel) * 3300 / 4096;
    if (*kept == 0)
        *kept = value * 8;
    *kept += value - *kept / 8;
    return *kept / 8;
}

void program(void)
{
    int32_t sum = 0, fan_on = 0, misted = 0, passed = 0;
    for (;;) {
        int32_t t = degrees(INSIDE);
        int32_t o = degrees(OUTSIDE);
        int32_t h = adc_read(HUMIDITY) * 1000 / 4096;
        int32_t deviation = TARGET - t;
        if (deviation > -50 && deviation < 50)
            sum += deviation;
        if (sum > 3000)
            sum = 3000;
        if (sum < 0)
            sum = 0;
        int32_t power = KP * deviation + KI * sum;
        if (power < 0)
            power = 0;
        if (power > MOST)
            power = MOST;
        dac_write(HEATER, power);
        if (t > TOO_HOT && o < t)
            fan_on = 1;
        else if (t < TOO_HOT - 20)
            fan_on = 0;
        pin_write(FAN, fan_on);
        if (h < TOO_DRY && misted > 300) {
            pin_write(MIST, 1);
            time_pause(3000);
            pin_write(MIST, 0);
            misted = 0;
        } else {
            misted += 5;
        }
        if (power == 0) {
            print_text(TEXT("off"));
        } else {
            print_text(TEXT("heating"));
            print_number(power * 100 / MOST);
            print_text(TEXT("%"));
        }
        print_text(TEXT(" inside"));
        print_number(t);
        print_text(TEXT("outside"));
        print_number(o);
        print_text(TEXT("humidity"));
        print_number(h);
        print_end();
        passed += 5;
        if (passed >= 900) {
            passed = 0;
            radio_send(TEXT("inside"), t);
            radio_send(TEXT("outside"), o);
            radio_send(TEXT("humidity"), h);
            radio_send(TEXT("power"), power);
        }
        sleep(5);
    }
}
