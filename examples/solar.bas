' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' A monitor for a small solar system: a panel, a lithium cell and a load.
'
' The load is switched off before the cell is empty, and on again when it has recovered. Every hour the program reports
' voltages and current, and at the end of a day how much charge went in and out.
'
' Try it: tools/linux64/mote run examples/solar.bas adc.read.0=600 adc.read.1=2450 adc.read.2=2110 adc.read.8=1490

'$names: 'names.txt'
const panel = 0, cell = 1       ' ADC channels, both behind dividers
const current = 2               ' a sensor that gives 1650 mV without current, and 1 mV more for every 10 mA
const reference = 8             ' this ADC channel is always at 1.2 volts
const load = &hC4

' Millivolts of the cell.
const full = 4150, low = 3400, recovered = 3650
const dark.panel = 3000         ' the panel gives less than this at night

declare function millivolts (channel, divider)

best = 0

do
  p = millivolts(panel, 11)
  c = millivolts(cell, 2)
  i = (millivolts(current, 1) - 1650) * 10
  if abs(i) < 5 then i = 0

  ' Ten minutes are a sixth of an hour, so these are milliampere hours.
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

  ' An hour without light is the end of the day.
  if p > best then best = p
  if p < dark.panel then dark = dark + 1 else dark = 0
  if dark = 6 then
    days = days + 1
    radio.send "day", days
    radio.send "charged", charged \ 10          ' in steps of 10 milliampere hours
    radio.send "drawn", drawn \ 10
    radio.send "best panel", best
    charged = 0
    drawn = 0
    best = 0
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

' The voltage in front of a divider. The reference tells how much a step of the ADC is, whatever the supply is now.
function millivolts (channel, divider)
  for n = 1 to 16
    sum = sum + adc.read(channel)
  next
  reading = adc.read(reference)
  if reading = 0 then reading = 1490
  millivolts = (sum \ 16) * 1200 * divider \ reading
end function
