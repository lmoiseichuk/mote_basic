// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
// After binary_trees.wren, Copyright (c) 2013-2021 Robert Nystrom and Wren Contributors under MIT License
//
// binary_trees.bas as native code.
#include "device.h"

#define MIN_DEPTH 4
#define MAX_DEPTH 9
#define STRETCH_DEPTH (MAX_DEPTH + 1)
#define NODES 2047

static int32_t items[NODES + 1], left[NODES + 1], right[NODES + 1], used;

static int32_t tree(int32_t item, int32_t depth)
{
    int32_t node = ++used;
    items[node] = item;
    left[node] = 0;
    if (depth > 0) {
        left[node] = tree(item * 2 - 1, depth - 1);
        right[node] = tree(item * 2, depth - 1);
    }
    return node;
}

static int32_t check(int32_t node)
{
    if (left[node] == 0)
        return items[node];
    return items[node] + check(left[node]) - check(right[node]);
}

void program(void)
{
    print_text(TEXT("stretch tree of depth"));
    print_number(STRETCH_DEPTH);
    print_text(TEXT("check:"));
    print_number(check(tree(0, STRETCH_DEPTH)));
    print_end();
    used = 0;

    int32_t long_lived = tree(0, MAX_DEPTH);
    int32_t kept = used;

    int32_t iterations = 1;
    for (int d = 1; d <= MAX_DEPTH; d++)
        iterations *= 2;

    for (int32_t depth = MIN_DEPTH; depth <= MAX_DEPTH; depth += 2) {
        int32_t sum = 0;
        for (int32_t i = 1; i <= iterations; i++) {
            sum += check(tree(i, depth));
            used = kept;
            sum += check(tree(-i, depth));
            used = kept;
        }
        print_number(iterations * 2);
        print_text(TEXT("trees of depth"));
        print_number(depth);
        print_text(TEXT("check:"));
        print_number(sum);
        print_end();
        iterations /= 4;
    }

    print_text(TEXT("long lived tree of depth"));
    print_number(MAX_DEPTH);
    print_text(TEXT("check:"));
    print_number(check(long_lived));
    print_end();
}
