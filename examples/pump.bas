' Pump controller: water when the soil is dry, and protect the battery.
'$names: 'names.txt'
declare function average (channel)

const probe = 2, battery = 3          ' ADC channels
const empty = 115                     ' 11.5 volts
const pump = 4, lamp = 5              ' pins
const too.dry = 400, wet.enough = 600
const longest.run = 300, pause.after = 3600   ' seconds

do
  ' Tenths of a volt. 4096 would be the supply of 3.3 volts, behind a divider by 30.
  volts = adc.read(battery) * 990 \ 4096
  if volts < empty then
    pin.write pump, 0 : pin.write lamp, 1 : running = 0
  else
    pin.write lamp, 0
    moisture = average(probe)
    if running = 0 and moisture < too.dry and rest = 0 then
      running = 1 : seconds = 0 : pin.write pump, 1
    end if
    if running = 1 then
      seconds = seconds + 1
      if moisture > wet.enough or seconds > longest.run then
        running = 0 : pin.write pump, 0 : rest = pause.after
      end if
    end if
    if rest > 0 then rest = rest - 1
  end if
  radio.send "moisture", moisture
  radio.send "battery", volts
  radio.send "pump", running
  sleep 1
loop

' Eight readings, 5 ms apart.
function average (channel)
  for i = 1 to 8
    total = total + adc.read(channel)
    time.pause 5
  next
  average = total \ 8
end function
