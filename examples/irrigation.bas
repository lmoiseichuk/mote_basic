' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Four beds, each with a probe and a valve, and one pump for all of them.
'
' At night, every bed that is too dry gets water until it is wet enough. There is a limit for each time and one for each
' night. If a bed stays dry although the pump ran for so long, a hose is probably broken, and that is reported.
'
' Try it: tools/linux64/mote run examples/irrigation.bas adc.read.0=1400,1500 adc.read.6=200 adc.read.7=520 --sleeps 3

'$stub: adc.read 2000
'$names: 'names.txt'
const beds = 4
const light = 6, battery = 7    ' ADC channels
const pump = &hC0
const night.level = 600         ' darker than this is night
const good.battery = 118        ' tenths of a volt
const longest = 900             ' seconds for one bed in one go
const daily.limit = 2400

declare function average (channel)
dim valve(beds - 1), channel(beds - 1), dry(beds - 1), wet(beds - 1), used(beds - 1)

for bed = 0 to beds - 1
  read channel(bed), valve(bed), dry(bed), wet(bed)
  pin.write valve(bed), 0
next
pin.write pump, 0

do
  ' A new night begins with nothing used.
  dark = adc.read(light) < night.level
  if dark and not was.dark then
    for bed = 0 to beds - 1
      used(bed) = 0
    next
    radio.send "night", 1
  end if
  was.dark = dark

  volts = adc.read(battery) * 990 \ 4096

  for bed = 0 to beds - 1
    moisture = average(channel(bed))
    radio.send "bed", bed
    radio.send "moisture", moisture

    if dark and volts > good.battery and moisture < dry(bed) and used(bed) < daily.limit then
      ' The valve opens before the pump starts and closes after it: a pump against a closed valve bursts a hose.
      pin.write valve(bed), 1
      time.pause 500
      pin.write pump, 1

      seconds = 0
      do
        sleep 5
        seconds = seconds + 5
        moisture = average(channel(bed))
      loop until moisture >= wet(bed) or seconds >= longest

      pin.write pump, 0
      time.pause 500
      pin.write valve(bed), 0

      used(bed) = used(bed) + seconds
      radio.send "watered", seconds
      if seconds >= longest and moisture < dry(bed) then radio.send "leak?", bed
    end if
  next

  radio.send "battery", volts
  sleep 600
loop

' For each bed: the ADC channel of its probe, the pin of its valve, and when it is too dry and wet enough.
data 0, &hC1, 1500, 2100
data 1, &hC2, 1500, 2100
data 2, &hC3, 1200, 1900
data 5, &hC5, 1700, 2200

' Eight readings, 10 ms apart.
function average (channel)
  for i = 1 to 8
    total = total + adc.read(channel)
    time.pause 10
  next
  average = total \ 8
end function
