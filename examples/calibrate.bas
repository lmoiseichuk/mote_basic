' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' How good are the readings of each ADC channel? This program runs once, prints a table and ends.
'
' For every channel it takes 200 readings and shows the average, the smallest and the largest one, and the standard
' deviation: about two of three readings are not further away from the average than that.
'
' Try it: tools/linux64/mote run examples/calibrate.bas adc.read=2048,2051,2047,2049 adc.read.3=0,900 adc.read.8=1490

'$names: 'names.txt'
const channels = 8              ' the last channel; the first one is 0
const rounds = 200
const reference = 8             ' this ADC channel is always at 1.2 volts

declare function root (x)
dim smallest(channels), largest(channels), sum(channels), squares(channels)

for c = 0 to channels
  smallest(c) = 100000
next

' First the average.
for round = 1 to rounds
  for c = 0 to channels
    x = adc.read(c)
    if x < smallest(c) then smallest(c) = x
    if x > largest(c) then largest(c) = x
    sum(c) = sum(c) + x
  next
  time.pause 5
next

' Then how far other readings are away from it.
for round = 1 to rounds
  for c = 0 to channels
    d = adc.read(c) - sum(c) \ rounds
    squares(c) = squares(c) + d * d
  next
next

print "channel, average, smallest, largest, deviation in tenths"
for c = 0 to channels
  average = sum(c) \ rounds
  deviation = root(squares(c) * 100 \ rounds)

  print c; average; smallest(c); largest(c); deviation;
  if deviation > 100 then print "noisy";
  if average < 3 then print "at ground";
  if average > 4092 then print "at the supply";
  print

  radio.send "channel", c
  radio.send "average", average
  radio.send "deviation", deviation
next
print "supply"; 1200& * 4096 \ (sum(reference) \ rounds); "mV"

' The whole number below the square root, in the way of Newton: each guess is better than the one before.
function root (x)
  if x <= 0 then exit function

  guess = x
  better = (x + 1) \ 2
  do while better < guess
    guess = better
    better = (guess + x \ guess) \ 2
  loop
  root = guess
end function
