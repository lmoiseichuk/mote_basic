' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' A thermometer with a chart of its last 64 readings, on a screen with 128 x 64 dots.
'
' The sensor is a TMP36: 500 mV at 0 degrees, and 10 mV more for each degree. So a millivolt is a tenth of a degree.
'
' Try it: tools/linux64/mote run examples/chart.bas adc.read.1=900,905,912,908 --seconds 2

const sensor = 1                ' ADC channel
const last = 63                 ' the readings are numbered from 0 to 63
const supply = 3300             ' millivolts
const column = 40               ' where the numbers stand, behind their names

dim history(last)

low = 9999
high = -9999

do
  t = adc.read(sensor) * supply \ 4096 - 500
  if t < low then low = t
  if t > high then high = t

  ' The newest reading takes the place of the oldest one, and n is the oldest one now.
  history(n) = t
  n = (n + 1) mod 64

  screen.clear
  screen.text 0, 0, "now"
  screen.number column, 0, t
  screen.text 0, 8, "min"
  screen.number column, 8, low
  screen.text 0, 16, "max"
  screen.number column, 16, high

  ' A bar for each reading, up to 40 dots high. The chart covers at least one degree, so small changes look small.
  range = high - low
  if range < 10 then range = 10
  for i = 0 to last
    height = (history((n + i) mod 64) - low) * 40 \ range
    if height > 0 then screen.box i * 2, 64 - height, 1, height
  next

  screen.show
  time.pause 1000
loop
