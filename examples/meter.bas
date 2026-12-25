' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' A water meter with a contact that closes once per litre.
'
' The total is saved once an hour, so it survives an empty battery. Every hour this program also tells boot that it
' works, by setting the number of its starts back to 0: see boot.bas.
'
' Try it: tools/linux64/mote run examples/meter.bas pin.read.C1=0,1,1,1,1 --seconds 7300

'$names: 'names.txt'
const contact = &hC1            ' to ground: 0 while it is closed
const starts = 0, litres = 1    ' numbers of the file `data`; boot counts the starts of main
const tenths = 36000            ' an hour, in tenths of a second

file.create "data", 15
total = file.read("data", litres)

do
  for i = 1 to tenths
    level = pin.read(contact)
    if level < last then total = total + 1
    last = level
    time.pause 100
  next

  radio.send "litres", total
  file.write "data", litres, total
  file.write "data", starts, 0  ' this main works, so boot goes on starting it
loop
