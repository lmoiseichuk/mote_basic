' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
' After method_call.wren, Copyright (c) 2013-2021 Robert Nystrom and Wren Contributors under MIT License
'
' Calls, and little else: two switches are pressed 30,000 times each. The first one changes with every press, and
' the second one with every third.
'
' In Wren a switch is an object with methods, and the second one is derived from the first. BASIC has no objects:
' here a switch is a number, its values stand in arrays, and the methods are functions that get this number.
'
' Try it: tools/linux64/mote run benchmarks/method_call.bas

const presses = 10000
const simple = 0, nth = 1       ' the two switches

declare function value (switch)
declare function toggle (switch)
declare function toggle.nth (switch)
dim shared state(1), count(1), count.max(1)

state(simple) = -1
for i = 1 to presses
  last = value(toggle(simple))
  last = value(toggle(simple))
  last = value(toggle(simple))
next
print last; value(simple)

state(nth) = -1
count.max(nth) = 3
for i = 1 to presses
  last = value(toggle.nth(nth))
  last = value(toggle.nth(nth))
  last = value(toggle.nth(nth))
next
print last; value(nth)

function value (switch)
  value = state(switch)
end function

function toggle (switch)
  state(switch) = not state(switch)
  toggle = switch
end function

function toggle.nth (switch)
  count(switch) = count(switch) + 1
  if count(switch) >= count.max(switch) then
    toggle.nth = toggle(switch)
    count(switch) = 0
  else
    toggle.nth = switch
  end if
end function
