' A water meter with a contact that closes once per litre. The total survives a dead battery.
'$names: 'names.txt'
const contact = &hC1
const starts = 0, litres = 1    ' numbers of the file `data`; boot counts the starts of main

file.create "data", 15
total = file.read("data", litres)
do
  for i = 1 to 36000            ' an hour, in tenths of a second
    level = pin.read(contact)
    if level < last then total = total + 1
    last = level
    time.pause 100
  next
  radio.send "litres", total
  file.write "data", litres, total
  file.write "data", starts, 0  ' this main works, so boot goes on starting it
loop
