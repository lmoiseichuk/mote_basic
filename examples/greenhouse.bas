' A greenhouse: a heater with a proportional and integral controller, a fan, and a mist valve.
'$names: 'names.txt'
declare function degrees (channel)
const inside = 1, outside = 2, humidity = 3, heater = 0, fan = &hC5, mist = &hC6
const target = 220, too.hot = 280, too.dry = 500
const kp = 12, ki = 1, most = 4095
do
  t = degrees(inside)
  o = degrees(outside)
  h = adc.read(humidity) * 1000 \ 4096
  deviation = target - t
  if abs(deviation) < 50 then sum = sum + deviation
  if sum > 3000 then sum = 3000
  if sum < 0 then sum = 0
  power = kp * deviation + ki * sum
  if power < 0 then power = 0
  if power > most then power = most
  dac.write heater, power
  if t > too.hot and o < t then
    fan.on = 1
  elseif t < too.hot - 20 then
    fan.on = 0
  end if
  pin.write fan, fan.on
  if h < too.dry and misted > 300 then
    pin.write mist, 1
    time.pause 3000
    pin.write mist, 0
    misted = 0
  else
    misted = misted + 5
  end if
  if power = 0 then print "off"; else print "heating"; power * 100 \ most; "%";
  print " inside"; t; "outside"; o; "humidity"; h
  passed = passed + 5
  if passed >= 900 then
    passed = 0
    radio.send "inside", t
    radio.send "outside", o
    radio.send "humidity", h
    radio.send "power", power
  end if
  sleep 5
loop

' An LM35 gives 10 mV for each degree.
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
