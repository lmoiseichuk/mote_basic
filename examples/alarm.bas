' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' An alarm for a shed.
'
' A key switch turns it on. Then there is time to go out, and a door that stays open is reported. Whoever comes in later
' has time to reach the switch. After that the siren sounds for three minutes, and the shed is watched again.
'
' Try it: tools/linux64/mote run examples/alarm.bas pin.read.C3=0 pin.read.C2=0 pin.read.C1=0,0,0,1 --seconds 60

'$names: 'names.txt'
const door = &hC1               ' a contact: 1 while the door is open
const motion = &hC2             ' a motion sensor: 1 while something moves
const key = &hC3                ' a key switch to ground: 0 while the shed has to be watched
const lamp = &hC4
const siren = &hD4
const reference = 8             ' this ADC channel is always at 1.2 volts

' What the alarm is doing.
const idle = 0, leaving = 1, armed = 2, entering = 3, alarm = 4

' Seconds. The program looks at everything once a second.
const exit.time = 30, entry.time = 20, siren.time = 180
const report.every = 3600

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
    if locked then
      state = leaving
      countdown = exit.time
      events = 0
    end if

  case leaving                  ' the lamp blinks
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
      hits = hits + 1           ' a mouse is no burglar: something has to move for three seconds
      if hits >= 3 then
        state = alarm
        countdown = siren.time
      end if
    else
      hits = 0
    end if

  case entering
    countdown = countdown - 1
    if countdown <= 0 then
      state = alarm
      countdown = siren.time
    end if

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
  if seconds = report.every then
    seconds = 0
    radio.send "state", state
    radio.send "battery", 1200& * 4096 \ adc.read(reference)   ' millivolts
  end if
  sleep 1
loop
