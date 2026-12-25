' Four beds, each with a probe and a valve, and one pump for all of them.
'$stub: adc.read 2000
'$names: 'names.txt'
declare function average (channel)
const beds = 4, pump = &hC0, light = 6, battery = 7
const night.level = 600, longest = 900, daily.limit = 2400
dim valve(beds - 1), channel(beds - 1), dry(beds - 1), wet(beds - 1), used(beds - 1)
for bed = 0 to beds - 1
  read channel(bed), valve(bed), dry(bed), wet(bed)
  pin.write valve(bed), 0
next
pin.write pump, 0
do
  dark = adc.read(light) < night.level
  if dark and not was.dark then
    for bed = 0 to beds - 1 : used(bed) = 0 : next
    radio.send "night", 1
  end if
  was.dark = dark
  volts = adc.read(battery) * 990 \ 4096
  for bed = 0 to beds - 1
    moisture = average(channel(bed))
    radio.send "bed", bed
    radio.send "moisture", moisture
    if dark and volts > 118 and moisture < dry(bed) and used(bed) < daily.limit then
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
data 0, &hC1, 1500, 2100
data 1, &hC2, 1500, 2100
data 2, &hC3, 1200, 1900
data 5, &hC5, 1700, 2200

function average (channel)
  for i = 1 to 8
    total = total + adc.read(channel)
    time.pause 10
  next
  average = total \ 8
end function
