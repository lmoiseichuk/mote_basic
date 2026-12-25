' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Loops, decisions and jumps.
deflng a-z
' A loop knows its end from the start on, and its variable is one step further afterwards.
n = 3 : for i = 1 to n : n = 1 : print i; : next : print "end"; n; "after"; i
for i = 1 to 3 : i = i + 1 : print i; : next : print "after"; i
for i = 3 to 1 : print "never"; : next : print "after"; i
a = 4 : b = 2 : for i = a to b : print "never"; : next : print "after"; i
for i = 1 to 10 step 3 : print i; : next : print i
for i = 10 to 1 step -4 : print i; : next : print i
for i = 1 to 0 step -1 : print i; : next : print i
for i = 1 to 200 : total = total + i : next : print total; i
s = -2 : for i = 5 to 0 step s : print i; : next i : print "after"; i
s = 0 : for i = 5 to 1 step s : print "never"; : next : print "after"; i
for s = -1 to 1 step 2 : for i = 0 to 2 * s step s : print i; : next : print "|"; : next : print
for i = 1 to 2 : for j = 1 to 2 : print i * 10 + j; : next j, i : print
for i = 1 to 3
  for j = 1 to 3
    if j = 2 then exit for
    print i; j;
  next
next
print
for x = 125 to 127 : print x; : next : print x
for x = -130 to -127 : print x; : next : print x

do while k < 3 : k = k + 1 : if k = 2 then exit do
loop
print "k"; k
do : k = k + 1 : loop until k > 6 : print "k"; k
do : k = k - 1 : loop while k > 5 : print "k"; k
do until k = 0 : k = k - 1 : loop : print "k"; k
while k < 4 : k = k + 1 : wend : print "k"; k
do
  do
    exit do
  loop
  print "outer"
  exit do
loop
while k : k = k - 1 : wend : print "k"; k

if k then print "true" else print "false"
k = 4
if k = 4 then if k = 5 then print "both" else print "inner else"
if k = 9 then print "no" : print "neither"
if k = 4 then print "one"; : print "two"
: print "more colons"; : : print "than statements" : :
if k = 4 then b = 1 : c = 2 else d = 3
print b; c; d
if k = 5 then b = 4 : c = 5 else d = 6 : e = 7
print b; c; d; e
if k = 4 then for i = 1 to 3 : print i; : next : print "x" else print "y"
if k = 5 then if b = 0 then print 1 else print 2 else print 3
for p = 4 to 5 : for q = 0 to 1
  if p = 5 then if q = 0 then print 1; else print 2; else print 3;
next : next : print
if k = 4 then 100
print "skipped"
100 print "at 100"
if k = 5 then 200 else 300
200 print "skipped too"
300 print "at 300"
if k = 4 goto 400
print "skipped again"
400 if k <> 4 then print "wrong" else if k = 4 then print "else if on one line"
for k = 1 to 5
  if k = 1 then
    print "one";
  elseif k = 2 or k = 3 then
    print "two or three";
    if k = 3 then
      print "three";
    end if
  elseif k = 4 then print "four";
  else
    print "more";
  end if
next
print

for x = -1 to 10
  select case x
  case is = 5 : print "five";
  case 3 to 1 : print "never";
  case is < 0, 8 to 9 : print "edge";
  case 4
  case 1, 2
    print "small";
  case else
    select case x mod 2
    case 0 : print "even";
    case 1 : print "odd";
    end select
  end select
  print "|";
next
print
select case x * 2
case 22 : print "first"
case 22 : print "second"
end select

again: c = c + 1
if c < 5 then goto again
print "c"; c
gosub routine : gosub 500 : goto last
routine: print "routine" : gosub 500 : return
500 print "routine 500" : return
last:
i = 5 : goto inside
if i = 1 then
inside:
  print "inside the block"
end if
print "last"
if i = 5 then end
print "never"
