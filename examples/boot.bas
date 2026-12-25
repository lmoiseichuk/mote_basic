' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Boot: starts main, and puts a new main in its place when one has arrived.
'
' It comes back when main has ended, or when the chip has started again. A main that never says that it works gets three
' chances. After that boot stays in charge and waits for the next one.
'
' Try it: tools/linux64/mote files sensor.files --chip ch32v003 boot=examples/boot.bas main=examples/meter.bas
'         tools/linux64/mote run sensor.files pin.read.C1=0,1,1,1,1 --names examples/names.txt --seconds 7300

'$names: 'names.txt'
const starts = 0                ' this number of the file `data` counts the starts of main
const most = 3                  ' so often main may start without saying that it works

file.create "data", 15

do
  ' A new main gets all of its chances again.
  if file.update("main", "change") then file.write "data", starts, 0

  tries = file.read("data", starts)
  if tries < most then
    file.write "data", starts, tries + 1
    run "main"                  ' if there is no good main, boot goes on here
  end if

  radio.send "boot", tries
  sleep 600
loop
