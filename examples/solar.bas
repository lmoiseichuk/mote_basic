' A solar charger's monitor: energy per day, and the load is switched off before the battery is empty.
'$names: 'names.txt'
declare function millivolts (channel, divider)
const panel = 0, cell = 1, current = 2, load = &hC4
const full = 4150, low = 3400, recovered = 3650
best = 0
do
  p = millivolts(panel, 11)
  c = millivolts(cell, 2)
  i = (millivolts(current, 1) - 1650) * 10
  if abs(i) < 5 then i = 0
  if i > 0 then charged = charged + i \ 6 else drawn = drawn - i \ 6
  if c < low then
    pin.write load, 0
    if off = 0 then radio.send "load off", c
    off = 1
  elseif c > recovered and off = 1 then
    pin.write load, 1
    radio.send "load on", c
    off = 0
  end if
  if p > best then best = p
  if p < 3000 then dark = dark + 1 else dark = 0
  if dark = 6 then
    days = days + 1
    radio.send "day", days
    radio.send "charged", charged \ 10
    radio.send "drawn", drawn \ 10
    radio.send "best panel", best
    charged = 0 : drawn = 0 : best = 0
  end if
  count = count + 1
  if count mod 6 = 0 then
    radio.send "panel", p
    radio.send "cell", c
    radio.send "current", i
    if c >= full then radio.send "full", 1
  end if
  sleep 600
loop

function millivolts (channel, divider)
  for n = 1 to 16
    sum = sum + adc.read(channel)
  next
  reference = adc.read(8)
  if reference = 0 then reference = 1490
  millivolts = (sum \ 16) * 1200 * divider \ reference
end function
