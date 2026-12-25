' Plant sensor: measure, report, sleep for an hour.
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
