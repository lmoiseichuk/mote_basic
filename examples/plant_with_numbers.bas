' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' The plant sensor in the old style: with line numbers and `goto`.
'
' A line number is only a label, and only 20 is used here. Compare it with plant.bas.
'
' Try it: tools/linux64/mote run examples/plant_with_numbers.bas adc.read.2=521,530,518 --sleeps 2

10 '$names: 'names.txt'
20 total = 0
30 for i = 1 to 8
40 total = total + adc.read(2)
50 next
60 radio.send "moisture", total \ 8
70 sleep 3600
80 goto 20
