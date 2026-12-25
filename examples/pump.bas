' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Pump controller: water when the soil is dry, and protect the battery.
'
' The pump stops when the soil is wet enough, or after five minutes. Then it rests for an hour, so that the water can
' spread. With an empty battery there is no water at all, and a lamp tells why.
'
' Try it: tools/linux64/mote run examples/pump.bas adc.read.2=380 adc.read.3=520 --sleeps 3

'$names: 'names.txt'
const probe = 2, battery = 3    ' ADC channels
const pump = 4, lamp = 5        ' pins
const empty = 115               ' tenths of a volt
const too.dry = 400, wet.enough = 600
const longest.run = 300         ' seconds, and so is the next one
const pause.after = 3600

declare function average (channel)

do
  ' Tenths of a volt. 4096 would be the supply of 3.3 volts, behind a divider by 30.
  volts = adc.read(battery) * 990 \ 4096

  if volts < empty then
    pin.write pump, 0
    pin.write lamp, 1
    running = 0
  else
    pin.write lamp, 0
    moisture = average(probe)

    if running = 0 and moisture < too.dry and rest = 0 then
      running = 1
      seconds = 0
      pin.write pump, 1
    end if

    if running = 1 then
      seconds = seconds + 1
      if moisture > wet.enough or seconds > longest.run then
        running = 0
        pin.write pump, 0
        rest = pause.after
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
