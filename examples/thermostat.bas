' A heater with an NTC resistor. Temperatures are in tenths of a degree.
'$names: 'names.txt'
declare function temperature (x)
const sensor = 1, knob = 2, light = 6, heater = &hC4, led = &hD2
const hysteresis = 3, night.drop = 40
do
  t = temperature(adc.read(sensor))
  if t = -1000 then
    pin.write heater, 0
    radio.send "sensor broken", 1
    sleep 60
  else
    target = 150 + adc.read(knob) * 100 \ 4096
    if adc.read(light) < 300 then target = target - night.drop
    if t < target - hysteresis then burning = 1
    if t > target + hysteresis then burning = 0
    pin.write heater, burning
    pin.write led, burning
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
' ADC value and temperature, from cold to hot.
data 3354, -100, 2965, 0, 2475, 100, 1949, 200, 1466, 300, 1072, 400, 774, 500, 0, 0

function temperature (x)
  restore
  read x1, t1
  if x > x1 or x < 774 then
    temperature = -1000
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
