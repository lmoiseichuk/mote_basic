' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' How much water is in a tank? A pressure sensor at its bottom, and a table from the tank's drawing.
'
' Nine readings are sorted, and the one in the middle counts: a single wrong one does no harm. The litres are reported
' when they have changed, and at least once an hour. A lamp tells when the tank is almost empty.
'
' Try it: tools/linux64/mote run examples/tank.bas adc.read.2=1500,1504,1498,4000,1502 --sleeps 3

'$names: 'names.txt'
const sensor = 2                ' ADC channel
const lamp = &hC4
const samples = 9, points = 6
const report.every = 3600, check.every = 60     ' seconds
const change = 20               ' litres, and so are the next two
const much = 100
const almost.empty = 50

declare function litres.for (x)
dim sample(samples - 1)
dim shared reading(points - 1), litres(points - 1)

for i = 0 to points - 1
  read reading(i), litres(i)
next
last = -1000                    ' so the first result counts as a change

do
  for i = 0 to samples - 1
    sample(i) = adc.read(sensor)
    time.pause 20
  next

  ' Sort: take one after the other, and put it in front of all that are larger.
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
  if abs(volume - last) >= change or waited >= report.every then
    radio.send "litres", volume
    radio.send "spread", spread
    if volume < last - much then radio.send "used", last - volume
    last = volume
    waited = 0
  end if

  if volume < almost.empty then
    pin.write lamp, 1
  else
    pin.write lamp, 0
  end if
  sleep check.every
loop

' Readings of the ADC and the litres that belong to them. The tank is not equally wide everywhere.
data 410, 0
data 700, 120
data 1100, 400
data 1800, 1000
data 2600, 1650
data 3300, 2000

' Between two points of the table the litres grow evenly.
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
