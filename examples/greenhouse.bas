' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' A greenhouse: a heater, a fan and a mist valve.
'
' The heater gets more power the colder it is, and more over time while the temperature stays too low: a proportional and
' integral controller. The fan runs when it is too hot inside and cooler outside. Dry air gets three seconds of mist, at
' most every five minutes. Temperatures are in tenths of a degree, humidity in tenths of a percent.
'
' Try it: tools/linux64/mote run examples/greenhouse.bas adc.read.1=240,242,245 adc.read.2=110 adc.read.3=1900

'$names: 'names.txt'
const inside = 1, outside = 2   ' ADC channels of two LM35, which give 10 mV for each degree
const humidity = 3
const heater = 0                ' an analogue output
const fan = &hC5, mist = &hC6

const target = 220, too.hot = 280, too.dry = 500
const kp = 12, ki = 1           ' power for a tenth of a degree, and for every five seconds of it
const most = 4095               ' the full power
const period = 5                ' seconds
const report.every = 900

declare function degrees (channel)

do
  t = degrees(inside)
  o = degrees(outside)
  h = adc.read(humidity) * 1000 \ 4096

  ' The heater. Far away from the target the sum would only grow, and it has limits for the same reason.
  deviation = target - t
  if abs(deviation) < 50 then sum = sum + deviation
  if sum > 3000 then sum = 3000
  if sum < 0 then sum = 0
  power = kp * deviation + ki * sum
  if power < 0 then power = 0
  if power > most then power = most
  dac.write heater, power

  ' The fan. It stops 2 degrees below the temperature where it began, so that it does not start again at once.
  if t > too.hot and o < t then
    fan.on = 1
  elseif t < too.hot - 20 then
    fan.on = 0
  end if
  pin.write fan, fan.on

  ' The mist.
  if h < too.dry and misted > 300 then
    pin.write mist, 1
    time.pause 3000
    pin.write mist, 0
    misted = 0
  else
    misted = misted + period
  end if

  if power = 0 then print "off"; else print "heating"; power * 100 \ most; "%";
  print " inside"; t; "outside"; o; "humidity"; h

  passed = passed + period
  if passed >= report.every then
    passed = 0
    radio.send "inside", t
    radio.send "outside", o
    radio.send "humidity", h
    radio.send "power", power
  end if
  sleep period
loop

' A temperature, smoothed: every new reading counts for an eighth. The sums are eight times as large as the result, so
' nothing is lost by dividing.
function degrees (channel)
  static smooth.inside, smooth.outside

  value = adc.read(channel) * 3300 \ 4096
  if channel = inside then
    if smooth.inside = 0 then smooth.inside = value * 8
    smooth.inside = smooth.inside + value - smooth.inside \ 8
    degrees = smooth.inside \ 8
  else
    if smooth.outside = 0 then smooth.outside = value * 8
    smooth.outside = smooth.outside + value - smooth.outside \ 8
    degrees = smooth.outside \ 8
  end if
end function
