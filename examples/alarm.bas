' A shed: a door contact, a motion sensor, a key switch, a siren and a lamp.
'$names: 'names.txt'
const door = &hC1, motion = &hC2, key = &hC3, siren = &hD4, lamp = &hC4
const idle = 0, leaving = 1, armed = 2, entering = 3, alarm = 4
const exit.time = 30, entry.time = 20, siren.time = 180
state = idle
do
  open.door = pin.read(door)
  moved = pin.read(motion)
  locked = (pin.read(key) = 0)
  if not locked and state <> idle then
    state = idle
    radio.send "off", events
  end if
  select case state
  case idle
    pin.write siren, 0
    pin.write lamp, 0
    if locked then state = leaving : countdown = exit.time : events = 0
  case leaving
    countdown = countdown - 1
    blink = 1 - blink
    pin.write lamp, blink
    if countdown = 0 then
      if open.door then
        radio.send "door open", 1
        countdown = exit.time
      else
        state = armed
        pin.write lamp, 0
        radio.send "on", 1
      end if
    end if
  case armed
    if open.door then
      state = entering
      countdown = entry.time
    elseif moved then
      hits = hits + 1
      if hits >= 3 then state = alarm : countdown = siren.time
    else
      hits = 0
    end if
  case entering
    countdown = countdown - 1
    if countdown <= 0 then state = alarm : countdown = siren.time
  case alarm
    if countdown = siren.time then
      events = events + 1
      radio.send "alarm", events
    end if
    pin.write siren, 1
    pin.write lamp, 1
    countdown = countdown - 1
    if countdown = 0 then
      pin.write siren, 0
      hits = 0
      state = armed
    end if
  end select
  seconds = seconds + 1
  if seconds = 3600 then
    seconds = 0
    radio.send "state", state
    radio.send "battery", 1200& * 4096 \ adc.read(8)
  end if
  sleep 1
loop
