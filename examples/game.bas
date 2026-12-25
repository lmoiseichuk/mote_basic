' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' A ball, a paddle and three lives, on a screen with 128 x 128 dots.
'
' Every fifth hit makes the ball faster.
'
' Try it: tools/linux64/mote run examples/game.bas pin.read.C1=1 pin.read.C2=1,1,0 --seconds 1

const key.left = &hC1, key.right = &hC2      ' two buttons to ground
const paddle.width = 24

x = 64
y = 10
paddle = 60
dx = 1                          ' dots for every picture
dy = 2
lives = 3

do
  ' The paddle.
  if pin.read(key.left) = 0 and paddle > 0 then paddle = paddle - 3
  if pin.read(key.right) = 0 and paddle < 128 - paddle.width then paddle = paddle + 3

  ' The ball, and the walls that send it back.
  x = x + dx
  y = y + dy
  if x < 1 or x > 125 then
    dx = -dx
    tone.play 800, 10
  end if
  if y < 9 then
    dy = -dy
    tone.play 800, 10
  end if

  if y > 120 then
    if x >= paddle and x < paddle + paddle.width then
      dy = -dy
      score = score + 1
      tone.play 1200, 20
      if score mod 5 = 0 and dy > -6 then dy = dy - 1
    else
      lives = lives - 1
      tone.play 200, 300
      ' The next ball comes from another place. This makes numbers that look like chance.
      seed = (seed * 75 + 74) mod 65537
      x = seed mod 100 + 10
      y = 10
      dy = 2
      if lives = 0 then
        screen.text 30, 60, "GAME OVER"
        screen.number 50, 70, score
        screen.show
        time.pause 3000
        score = 0
        lives = 3
      end if
    end if
  end if

  ' The picture.
  screen.clear
  screen.number 0, 0, score
  screen.number 110, 0, lives
  screen.box x, y, 3, 3
  screen.box paddle, 124, paddle.width, 3
  screen.show
  time.pause 20
loop
