// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
// After for.wren, Copyright (c) 2013-2021 Robert Nystrom and Wren Contributors under MIT License
//
// list_build.bas as native code.
#include "device.h"

#define ELEMENTS 10000
#define SIZE 10000

static int32_t list[SIZE];

void program(void)
{
    int32_t sum = 0;
    for (int32_t first = 0; first < ELEMENTS; first += SIZE) {
        for (int i = 0; i < SIZE; i++)
            list[i] = first + i;
        for (int i = 0; i < SIZE; i++)
            sum += list[i];
    }
    print_number(sum);
    print_end();
}
