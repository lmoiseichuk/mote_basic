' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' One button for a lamp and a timer.
'
'   a short press    the next level of the lamp, 0 to 4
'   a long press     the lamp on or off
'   a double press   15 minutes more on the timer, and a beep for each quarter of an hour
'
' When the timer has run out, the lamp goes off and the buzzer sounds.
'
' Try it: tools/linux64/mote run examples/button.bas pin.read.C1=1,1,1,1,1,0,0,1,1,1,1,1,1,1,1,1,1,1,1,1 --seconds 5

'$names: 'names.txt'
const button = &hC1             ' to ground: 0 while it is pressed
const buzzer = &hC5
const lamp = 0                  ' an analogue output
const highest = 4               ' levels of the lamp
const quarter = 15              ' minutes

' What the button can say. Without a press for a second it is nothing.
const nothing = 0, short.press = 1, long.press = 2, double.press = 3

declare function wait.for.press
declare sub show
declare sub chirp (length)
dim shared level, minutes, press

do
  press = wait.for.press

  select case press
  case short.press
    level = level + 1
    if level > highest then level = 0
    call show
  case long.press
    if level = 0 then level = highest else level = 0
    call show
  case double.press
    minutes = minutes + quarter
    if minutes > 60 then minutes = 0
    for i = 1 to minutes \ quarter
      call chirp(100)
    next
    print "timer"; minutes
    radio.send "timer", minutes
  end select

  if press = nothing and minutes > 0 then
    seconds = seconds + 1
    if seconds >= 60 then
      seconds = 0
      minutes = minutes - 1
      if minutes = 0 then
        level = 0
        call show
        call chirp(1000)
      end if
    end if
  end if
loop

' The eye sees small differences better in the dark, so the brightness grows with the square of the level.
sub show
  dac.write lamp, level * level * 255
  print "level"; level
  radio.send "level", level
  radio.send "press", press
end sub

' A tone of so many milliseconds.
sub chirp (length)
  pin.write buzzer, 1
  time.pause length
  pin.write buzzer, 0
  time.pause 100
end sub

' What happens to the button within a second.
function wait.for.press
  for i = 1 to 50
    if pin.read(button) = 0 then exit for
    time.pause 20
  next
  if i > 50 then exit function

  held = 0
  do while pin.read(button) = 0
    time.pause 20
    held = held + 1
    if held = 40 then           ' 0.8 seconds: say that this is long enough
      wait.for.press = long.press
      pin.write buzzer, 1
    end if
  loop
  pin.write buzzer, 0
  if held >= 40 then exit function

  ' A second press within 0.3 seconds makes it a double one.
  for i = 1 to 15
    time.pause 20
    if pin.read(button) = 0 then
      do while pin.read(button) = 0
        time.pause 20
      loop
      wait.for.press = double.press
      exit function
    end if
  next
  wait.for.press = short.press
end function
