// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/calibrate.bas as native code.
#include "device.h"

#define CHANNELS 9
#define ROUNDS 200

static int32_t smallest[CHANNELS], largest[CHANNELS], sum[CHANNELS], squares[CHANNELS];

// The whole number below the square root, by Newton.
static int32_t root(int32_t x)
{
    if (x <= 0)
        return 0;
    int32_t guess = x, better = (x + 1) / 2;
    while (better < guess) {
        guess = better;
        better = (guess + x / guess) / 2;
    }
    return guess;
}

void program(void)
{
    for (int c = 0; c < CHANNELS; c++)
        smallest[c] = 100000;
    for (int round = 0; round < ROUNDS; round++) {
        for (int c = 0; c < CHANNELS; c++) {
            int32_t x = adc_read(c);
            if (x < smallest[c])
                smallest[c] = x;
            if (x > largest[c])
                largest[c] = x;
            sum[c] += x;
        }
        time_pause(5);
    }
    for (int round = 0; round < ROUNDS; round++) {
        for (int c = 0; c < CHANNELS; c++) {
            int32_t d = adc_read(c) - sum[c] / ROUNDS;
            squares[c] += d * d;
        }
    }
    print_text(TEXT("channel, average, smallest, largest, deviation in tenths"));
    print_end();
    for (int c = 0; c < CHANNELS; c++) {
        int32_t average = sum[c] / ROUNDS;
        int32_t deviation = root(squares[c] * 100 / ROUNDS);
        print_number(c);
        print_number(average);
        print_number(smallest[c]);
        print_number(largest[c]);
        print_number(deviation);
        if (deviation > 100)
            print_text(TEXT("noisy"));
        if (average < 3)
            print_text(TEXT("at ground"));
        if (average > 4092)
            print_text(TEXT("at the supply"));
        print_end();
        radio_send(TEXT("channel"), c);
        radio_send(TEXT("average"), average);
        radio_send(TEXT("deviation"), deviation);
    }
    print_text(TEXT("supply"));
    print_number(1200 * 4096 / (sum[8] / ROUNDS));
    print_text(TEXT("mV"));
    print_end();
}
