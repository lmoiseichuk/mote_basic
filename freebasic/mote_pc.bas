' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' What the device functions do in FreeBASIC. They print the same as `mote run --plain`. What a program reads goes up
' and down by itself, so that it has something to do. crates/emulator/tests/programs.rs gives the same readings.
declare function digits (value) as string
declare function by.chance (number, channel)
declare sub called (lines)

' A program for a sensor never ends by itself, so it ends here: when the device functions have printed 20,000 lines,
' or after 400,000 calls.
sub called (lines)
  static calls, printed
  calls = calls + 1 : printed = printed + lines
  if calls = 400000 or printed = 20000 then end
end sub

function digits (value) as string
  digits = ltrim$(str$(value))
end function

' A number from 0 to 4095. It looks like chance, but for the same two numbers it is always the same.
function by.chance (number, channel)
  x = (number * 7919 + channel * 3571 + 4321) mod 46337
  by.chance = (x * x + x) mod 46337 mod 4096
end function

' Every channel goes from one number to the next, the odd ones in 16 steps and the even ones in 256.
function adc.read (channel)
  static taken(255)
  n = taken(channel) : taken(channel) = n + 1
  if channel mod 2 = 0 then steps = 256 else steps = 16
  first = by.chance(n \ steps, channel) : second = by.chance(n \ steps + 1, channel)
  adc.read = first + (second - first) * (n mod steps) \ steps
  called 0
end function

' Every pin stays as it is for 8 or for 64 readings.
function pin.read (number)
  static taken(255)
  n = taken(number) : taken(number) = n + 1
  steps = 64
  if by.chance(n \ 64, number + 256) mod 2 then steps = 8
  pin.read = by.chance(n \ steps, number) mod 2
  called 0
end function

sub sleep (seconds)
  print "sleep "; digits(seconds)
  called 1
end sub

sub time.pause (milliseconds)
  called 0
end sub

sub pin.write (number, level)
  print "pin.write "; digits(number); ", "; digits(level)
  called 1
end sub

sub pin.high (number)
  pin.write number, 1
end sub

sub pin.low (number)
  pin.write number, 0
end sub

sub dac.write (channel, value)
  print "dac.write "; digits(channel); ", "; digits(value)
  called 1
end sub

sub radio.send (what as string, value)
  print "radio.send "; chr$(34); what; chr$(34); ", "; digits(value)
  called 1
end sub

sub screen.clear ()
  print "screen.clear"
  called 1
end sub

sub screen.show ()
  print "screen.show"
  called 1
end sub

sub screen.text (x, y, what as string)
  print "screen.text "; digits(x); ", "; digits(y); ", "; chr$(34); what; chr$(34)
  called 1
end sub

sub screen.number (x, y, value)
  print "screen.number "; digits(x); ", "; digits(y); ", "; digits(value)
  called 1
end sub

sub screen.box (x, y, wide, high)
  print "screen.box "; digits(x); ", "; digits(y); ", "; digits(wide); ", "; digits(high)
  called 1
end sub

sub tone.play (frequency, milliseconds)
  print "tone.play "; digits(frequency); ", "; digits(milliseconds)
  called 1
end sub
