' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Plant sensor: measure, report, sleep for an hour.
'
' The moisture is the average of eight readings, because a single one can be far off.
'
' Try it: tools/linux64/mote run examples/plant.bas adc.read.2=521,530,518 --sleeps 2

'$stub: adc.read 999            ' the answer on hardware without an ADC
'$names: 'names.txt'            ' the numbers that stand for names on the radio
const probe = 2, battery = 3    ' ADC channels

do
  total = 0
  for i = 1 to 8
    total = total + adc.read(probe)
  next
  radio.send "moisture", total \ 8
  radio.send "battery", adc.read(battery)
  sleep 3600
loop
