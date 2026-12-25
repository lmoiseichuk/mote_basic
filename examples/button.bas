' One button: short, long and double presses set a lamp and a timer.
'$names: 'names.txt'
const button = &hC1, lamp = 0, buzzer = &hC5
declare function wait.for.press
declare sub show
declare sub chirp (length)
dim shared level, minutes, press
do
  press = wait.for.press
  select case press
  case 1
    level = level + 1
    if level > 4 then level = 0
    call show
  case 2
    if level = 0 then level = 4 else level = 0
    call show
  case 3
    minutes = minutes + 15
    if minutes > 60 then minutes = 0
    for i = 1 to minutes \ 15
      call chirp(100)
    next
    print "timer"; minutes
    radio.send "timer", minutes
  end select
  if press = 0 and minutes > 0 then
    seconds = seconds + 1
    if seconds >= 60 then
      seconds = 0
      minutes = minutes - 1
      if minutes = 0 then level = 0 : call show : call chirp(1000)
    end if
  end if
loop

sub show
  dac.write lamp, level * level * 255
  print "level"; level
  radio.send "level", level
  radio.send "press", press
end sub

sub chirp (length)
  pin.write buzzer, 1
  time.pause length
  pin.write buzzer, 0
  time.pause 100
end sub

' 0 nothing for a second, 1 short, 2 long, 3 double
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
    if held = 40 then wait.for.press = 2 : pin.write buzzer, 1
  loop
  pin.write buzzer, 0
  if held >= 40 then exit function
  for i = 1 to 15
    time.pause 20
    if pin.read(button) = 0 then
      do while pin.read(button) = 0 : time.pause 20 : loop
      wait.for.press = 3
      exit function
    end if
  next
  wait.for.press = 1
end function
