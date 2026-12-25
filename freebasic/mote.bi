' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' The device functions for FreeBASIC, so that a program can be compared with the emulator:
'
'   fbc -lang qb -include mote.bi plant.bas mote_pc.bas
'
' tools/compare_with_freebasic.sh does this for all examples and tests.
deflng a-z
' FreeBASIC has a `sleep` of its own, which would really wait.
#undef sleep
declare sub sleep (seconds)
declare sub time.pause (milliseconds)
declare function pin.read (number)
declare sub pin.write (number, level)
declare sub pin.high (number)
declare sub pin.low (number)
declare function adc.read (channel)
declare sub dac.write (channel, value)
declare sub radio.send (what as string, value)
declare sub screen.clear ()
declare sub screen.show ()
declare sub screen.text (x, y, what as string)
declare sub screen.number (x, y, value)
declare sub screen.box (x, y, wide, high)
declare sub tone.play (frequency, milliseconds)
declare sub file.create (what as string, numbers)
declare sub file.delete (what as string)
declare sub file.write (what as string, index, value)
declare function file.read (what as string, index)
declare function file.size (what as string)
declare function file.update (what as string, change as string)
