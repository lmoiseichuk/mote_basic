' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Procedures, arrays and data.
deflng a-z
declare function factorial (n)
declare function fibonacci (n)
declare function counter ()
declare function twice (x)
declare function largest (a, b as long, c) as long
declare function never.set ()
declare sub show (what, value)
declare sub change ()
declare sub kept ()
declare sub remember (value)
declare sub leave.early (value)
declare sub all.kept ()
declare sub countdown (n)
declare sub tree (n)
declare sub plain ()
declare function value.number (n)
declare sub from.labels ()
const size as long = 5
dim shared total, history(size), first as long
dim marks(-2 to 2) as long : dim as long other
print factorial(5); factorial(0); factorial(12); fibonacci(15)
print counter; counter; counter()
show 1, 2 : show (3), 4 : call show(5, 6) : show(7, 8)
show (1) + 1, twice(3) + twice(twice(4)) * 2
print largest(3, 9, 5); largest(largest(1, 2, 3), twice(1), -5); never.set
total = 10 : other = 7 : change : change : print total; other
fresh = 50 : kept : kept : call kept : all.kept : all.kept : print fresh
leave.early 1 : leave.early 5
countdown 4 : print
tree 3 : print
plain : plain
for i = 0 to 1
  if i then show(9, 10) else show(11, 12)
next
for i = 0 to size : history(i) = i * i : next
print history(5); history(0); history(i - 2); history(history(2))
remember 5 : remember 6 : print history(3); first
marks(-2) = 9 : marks(2) = 8 : marks(marks(0) + 1) = 7
for i = -2 to 2 : print marks(i); : next : print
i = 2 : history(i) = history(i) + 5 : print history(2)
restore second : read a, b : print a; b
restore : read a, b, c, d : print a; b; c; d
restore 500 : read a : print a
restore third : read history(1), marks(1) : print history(1); marks(1)
read a, b : print a; b
for i = 1 to 9 : read a : print a; : next : print
print value.number(2); value.number(4) : read a : print a : from.labels : read a : print a
end
data 1, +2, -3
second: data 40, 50
500 data 60
data 70
third:
print "never"
data 100000, -2147483648

function factorial (n)
  if n < 2 then
    factorial = 1
    exit function
  end if
  factorial = n * factorial(n - 1)
end function

function fibonacci (n)
  if n < 2 then fibonacci = n else fibonacci = fibonacci(n - 1) + fibonacci(n - 2)
end function

function counter static
  calls = calls + 1
  counter = calls
end function

function twice (x)
  twice = x * 2
end function

function largest (a as long, b, c) as long
  best = a
  if b > best then best = b
  if c > best then best = c
  largest = best
end function

function never.set
  if total = 1 then never.set = 5
end function

sub show (what, value)
  print "show"; what; value
end sub

sub change
  total = total + 1 : other = other + 1 : print "its own"; other
end sub

sub kept
  static calls, seen(3)
  calls = calls + 1 : fresh = fresh + 1
  seen(calls) = calls * 10
  print "kept"; calls; "fresh"; fresh; "seen"; seen(1); seen(2); seen(3)
end sub

sub all.kept static
  calls = calls + 1 : print "all kept"; calls
end sub

sub remember (value)
  total = value
  history(3) = history(3) + value
  first = history(3)
end sub

sub leave.early (value)
  for i = 1 to 3
    if value = i then exit sub
  next
  print "not left"; value
end sub

sub plain
  calls = calls + 1 : n = n + size : print "plain"; calls; n
end sub

sub countdown (n)
  print n;
  if n > 0 then countdown n - 1
  print n;
end sub

' Every call has a loop of its own, and an end of the loop of its own.
sub tree (n)
  for i = 1 to n
    print n; i;
    if n > 1 then tree n - 1
  next
end sub

function value.number (n)
  restore
  for i = 1 to n : read x : next
  value.number = x
end function

sub from.labels
  restore third : read x : print "third"; x;
  restore 500 : read x : print "500"; x
end sub
