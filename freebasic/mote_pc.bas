' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' What the device functions do in FreeBASIC. It prints the same as `mote run --plain`, answers with the
' same readings as crates/emulator/tests/programs.rs, and ends the program at the third sleep.
declare function digits (value) as string

function digits (value) as string
  digits = ltrim$(str$(value))
end function

sub sleep (seconds)
  static naps
  naps = naps + 1
  print "sleep "; digits(seconds)
  if naps = 3 then end
end sub

sub time.pause (milliseconds)
end sub

function pin.read (number)
  pin.read = number mod 2
end function

sub pin.write (number, level)
  print "pin.write "; digits(number); ", "; digits(level)
end sub

function adc.read (channel)
  adc.read = 500 + channel * 10
end function

sub dac.write (channel, value)
  print "dac.write "; digits(channel); ", "; digits(value)
end sub

sub radio.send (what as string, value)
  print "radio.send "; chr$(34); what; chr$(34); ", "; digits(value)
end sub
