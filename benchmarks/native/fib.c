// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
// After fib.wren, Copyright (c) 2013-2021 Robert Nystrom and Wren Contributors under MIT License
//
// fib.bas as native code.
#include "device.h"

static int32_t fib(int32_t n)
{
    return n < 2 ? n : fib(n - 1) + fib(n - 2);
}

void program(void)
{
    for (int round = 1; round <= 5; round++) {
        print_number(fib(24));
        print_end();
    }
}
