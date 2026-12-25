' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Device functions in all forms, and names with dots.
'$names: 'names.txt'
print "Hello"; : print ", world" : print
print 5; -5; 0; "text"; 7; "text"
print "no space";-3;"end"
? "short"; 1
time.pause 5 : pin.write 4, 1 : pin.write(4, 0) : call pin.write(5, pin.read(3))
dac.write 1, adc.read(2) * 2
radio.send "sum", adc.read(2) + adc.read(3) : radio.send("in brackets", -1)
if pin.read(3) then print "three is on" else print "three is off"
if pin.read(4) = 0 then print "four is off"
soil.moisture = 5 : soil.moisture.raw = 6 : Soil_Moisture = 7
PRINT soil.moisture; Soil.Moisture.Raw; soil_moisture
print "a quote '"; : print " end" ' a comment
print "{""moisture"": "; 5; "}" : print """" : radio.send "a ""b""", 1
rem another one : print "hidden"
y = 1 : _
z = 2 : print y; z
sleep 1 : sleep(60)
sleep 24& * 60 * 60
