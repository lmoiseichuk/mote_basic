// mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//
// examples/game.bas as native code.
#include "device.h"

#define KEY_LEFT 0xc1
#define KEY_RIGHT 0xc2
#define PADDLE_WIDTH 24

void program(void)
{
    int32_t x = 64, y = 10, paddle = 60, dx = 1, dy = 2, lives = 3, score = 0, seed = 0;
    for (;;) {
        if (pin_read(KEY_LEFT) == 0 && paddle > 0)
            paddle -= 3;
        if (pin_read(KEY_RIGHT) == 0 && paddle < 128 - PADDLE_WIDTH)
            paddle += 3;
        x += dx;
        y += dy;
        if (x < 1 || x > 125) {
            dx = -dx;
            tone_play(800, 10);
        }
        if (y < 9) {
            dy = -dy;
            tone_play(800, 10);
        }
        if (y > 120) {
            if (x >= paddle && x < paddle + PADDLE_WIDTH) {
                dy = -dy;
                score++;
                tone_play(1200, 20);
                if (score % 5 == 0 && dy > -6)
                    dy--;
            } else {
                lives--;
                tone_play(200, 300);
                seed = (seed * 75 + 74) % 65537;
                x = seed % 100 + 10;
                y = 10;
                dy = 2;
                if (lives == 0) {
                    screen_text(30, 60, TEXT("GAME OVER"));
                    screen_number(50, 70, score);
                    screen_show();
                    time_pause(3000);
                    score = 0;
                    lives = 3;
                }
            }
        }
        screen_clear();
        screen_number(0, 0, score);
        screen_number(110, 0, lives);
        screen_box(x, y, 3, 3);
        screen_box(paddle, 124, PADDLE_WIDTH, 3);
        screen_show();
        time_pause(20);
    }
}
