' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' A thermostat with an NTC resistor, a knob and a light sensor. In the dark it keeps the room 4 degrees cooler.
'
' If the sensor is broken or not connected, the heater stays off. All temperatures are in tenths of a degree.
'
' Try it: tools/linux64/mote run examples/thermostat.bas adc.read.1=2100,1850 adc.read.2=2048 adc.read.6=900 --sleeps 30

'$names: 'names.txt'
const sensor = 1, knob = 2, light = 6           ' ADC channels
const heater = &hC4, led = &hD2
const hysteresis = 3            ' the heater starts so far below the target, and stops so far above it
const night.drop = 40
const lowest = 150              ' the knob goes from 15 to 25 degrees
const dark = 300
const broken = -1000            ' stands for no temperature at all

declare function temperature (x)

do
  t = temperature(adc.read(sensor))

  if t = broken then
    pin.write heater, 0
    radio.send "sensor broken", 1
    sleep 60
  else
    target = lowest + adc.read(knob) * 100 \ 4096
    if adc.read(light) < dark then target = target - night.drop

    if t < target - hysteresis then burning = 1
    if t > target + hysteresis then burning = 0
    pin.write heater, burning
    pin.write led, burning

    ' Every five minutes: for how much of the time did it heat?
    if burning then heating = heating + 1
    ticks = ticks + 1
    if ticks >= 30 then
      radio.send "temperature", t
      radio.send "target", target
      radio.send "heating", heating * 100 \ ticks
      ticks = 0
      heating = 0
    end if
    sleep 10
  end if
loop

' Readings of the ADC and their temperatures, from cold to hot.
data 3354, -100, 2965, 0, 2475, 100, 1949, 200, 1466, 300, 1072, 400, 774, 500, 0, 0

' Between two points of the table the temperature changes evenly.
function temperature (x)
  restore
  read x1, t1
  if x > x1 or x < 774 then
    temperature = broken
    exit function
  end if

  do
    read x2, t2
    if x >= x2 then
      temperature = t1 + (t2 - t1) * (x1 - x) \ (x1 - x2)
      exit function
    end if
    x1 = x2
    t1 = t2
  loop
end function
