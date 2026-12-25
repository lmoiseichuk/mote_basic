' Look at every channel for a while and tell how good the readings are. Runs once.
'$names: 'names.txt'
declare function root (x)
const channels = 8, rounds = 200
dim smallest(channels), largest(channels), sum(channels), squares(channels)
for c = 0 to channels
  smallest(c) = 100000
next
for round = 1 to rounds
  for c = 0 to channels
    x = adc.read(c)
    if x < smallest(c) then smallest(c) = x
    if x > largest(c) then largest(c) = x
    sum(c) = sum(c) + x
  next
  time.pause 5
next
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
print "supply"; 1200& * 4096 \ (sum(8) \ rounds); "mV"

' The whole number below the square root, by Newton.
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
