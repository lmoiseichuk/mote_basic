// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
// After method_call.wren, Copyright (c) 2013-2021 Robert Nystrom and Wren Contributors under MIT License
//
// method_call.bas as native code. It is about calls, so the compiler has to leave them in.
#include "device.h"

#define PRESSES 10000
#define CALL __attribute__((noinline)) static

enum { SIMPLE, NTH };
static int32_t state[2], count[2], count_max[2];

CALL int32_t value(int button)
{
    return state[button];
}

CALL int toggle(int button)
{
    state[button] = ~state[button];
    return button;
}

CALL int toggle_nth(int button)
{
    count[button]++;
    if (count[button] >= count_max[button]) {
        toggle(button);
        count[button] = 0;
    }
    return button;
}

void program(void)
{
    int32_t last = 0;

    state[SIMPLE] = -1;
    for (int i = 0; i < PRESSES; i++) {
        last = value(toggle(SIMPLE));
        last = value(toggle(SIMPLE));
        last = value(toggle(SIMPLE));
    }
    print_number(last);
    print_number(value(SIMPLE));
    print_end();

    state[NTH] = -1;
    count_max[NTH] = 3;
    for (int i = 0; i < PRESSES; i++) {
        last = value(toggle_nth(NTH));
        last = value(toggle_nth(NTH));
        last = value(toggle_nth(NTH));
    }
    print_number(last);
    print_number(value(NTH));
    print_end();
}
