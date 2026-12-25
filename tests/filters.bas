' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Included by include.bas. Alone it does nothing.
function median (a, b, c)
  if a > b then low = b : high = a else low = a : high = b
  median = c
  if c < low then median = low
  if c > high then median = high
end function

function clamp (value, lowest, highest)
  clamp = value
  if value < lowest then clamp = lowest
  if value > highest then clamp = highest
end function
