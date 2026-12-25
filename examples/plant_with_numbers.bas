10 ' The plant sensor in the old style. A number is only a label.
15 '$names: 'names.txt'
20 total = 0
30 for i = 1 to 8
40 total = total + adc.read(2)
50 next
60 radio.send "moisture", total \ 8
70 sleep 3600
80 goto 20
