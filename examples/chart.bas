' A thermometer with a chart of its last 64 readings. The sensor is a TMP36: 500 mV at 0 degrees, and 10 mV more
' for each degree. Temperatures are in tenths of a degree.
const sensor = 1
dim history(63)
low = 9999 : high = -9999
do
  t = adc.read(sensor) * 3300 \ 4096 - 500
  if t < low then low = t
  if t > high then high = t
  history(n) = t
  n = (n + 1) mod 64
  screen.clear
  screen.text 0, 0, "now" : screen.number 40, 0, t
  screen.text 0, 8, "min" : screen.number 40, 8, low
  screen.text 0, 16, "max" : screen.number 40, 16, high
  range = high - low
  if range < 10 then range = 10
  for i = 0 to 63
    height = (history((n + i) mod 64) - low) * 40 \ range
    if height > 0 then screen.box i * 2, 64 - height, 1, height
  next
  screen.show
  time.pause 1000
loop
