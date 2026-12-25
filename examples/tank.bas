' Water level in a tank: a pressure sensor, the median of nine readings, and a table from the tank's drawing.
'$names: 'names.txt'
declare function litres.for (x)
const sensor = 2, samples = 9, points = 6
const report.every = 3600, check.every = 60
dim sample(samples - 1)
dim shared reading(points - 1), litres(points - 1)
for i = 0 to points - 1 : read reading(i), litres(i) : next
last = -1000
do
  for i = 0 to samples - 1
    sample(i) = adc.read(sensor)
    time.pause 20
  next
  ' Sort by insertion.
  for i = 1 to samples - 1
    value = sample(i)
    j = i - 1
    do while j >= 0
      if sample(j) <= value then exit do
      sample(j + 1) = sample(j)
      j = j - 1
    loop
    sample(j + 1) = value
  next
  median = sample(samples \ 2)
  spread = sample(samples - 2) - sample(1)
  volume = litres.for(median)
  waited = waited + check.every
  if abs(volume - last) >= 20 or waited >= report.every then
    radio.send "litres", volume
    radio.send "spread", spread
    if volume < last - 100 then radio.send "used", last - volume
    last = volume
    waited = 0
  end if
  if volume < 50 then
    pin.write &hC4, 1
  else
    pin.write &hC4, 0
  end if
  sleep check.every
loop
data 410, 0
data 700, 120
data 1100, 400
data 1800, 1000
data 2600, 1650
data 3300, 2000

function litres.for (x)
  if x <= reading(0) then exit function
  for i = 1 to points - 1
    if x < reading(i) then
      span = reading(i) - reading(i - 1)
      litres.for = litres(i - 1) + (litres(i) - litres(i - 1)) * (x - reading(i - 1)) \ span
      exit function
    end if
  next
  litres.for = litres(points - 1)
end function
