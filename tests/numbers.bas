' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
'
' Numbers and calculations. FreeBASIC works with 16 bits when both numbers are small and fixed, so
' large results begin here with a variable or with a `&` behind the number.
deflng a-z
print &hff; &h7fff; &h10000; &hffffffff; &o17; &b101; &hffff&; &h8000&
print 40000; -40000; 2147483647; -2147483648; 300& * 200; 24& * 60 * 60
x = 2147483647 : x = x + 1 : print x
x = -2147483647 : x = x - 1 : print x
print x * 3; abs(x + 1); x - 1
million = 1000000 : print million * million; million * 5000
print -7 \ 2; 7 \ -2; -7 mod 3; 7 mod -3; -(7 \ 2); 7 \ 2; 7 mod 3
a = -7 : b = 2 : print a \ b; a mod b; -a \ b; -a mod b; a \ -b; a * b \ 3; a + b * 3; (a + b) * 3
print abs(-5); abs(5); abs(a) + 1; sgn(-5); sgn(0); sgn(7); sgn(a) * 2; abs(-5) + sgn(-2)
print 100 \ 5 \ 2; (100 \ 5) * 2; 100 \ (5 * 2); 17 mod 10 mod 4; (17 mod 10) * 2; 2 - 3 - 4
print 2 - -3; - 2 * 3; 2 * -3; -2 * -2; 7 - - 3; - - a; +a; -(-(-a))
print 1 = 1; 1 = 2; 1 <> 2; 1 < 2; 2 <= 2; 1 > 2; 2 >= 3; a < b; a = b; a <> b; a >= b
print not 0; not 1; not -1; not 5; not a; not not a
print abs(-b); abs(-a); sgn(-b); not -b; -(not b); abs(not a); sgn(not b); not abs(a); -sgn(a)
print 6 and 3; 6 or 3; 6 xor 3; a and 255; a or 8; a xor -1
print 1 or 2 and 4; (1 or 2) and 4; 1 xor 3 and 2; (1 xor 3) or (4 and 6); 1 or not 1; not 1 or 1; not 0 and 1
print not 1 = 2; not (1 = 2); (not 1) = 2; not a = b; not (a < b); not (a <= b)
for x = 1 to 3
  print x < 2; x <= 2; x = 2; x >= 2; x > 2; x <> 2;
  print not (x < 2); not (x <= 2); not (x = 2); not (x >= 2); not (x > 2); not (x <> 2)
  if not (x < 2) then print "not less"; else print "less";
  if x >= 2 then print " at least two"; else print " less than two";
  if not x = 2 then print " not two" else print " two"
next
print -(a < b); -(a > b); abs(a < b); sgn(a < b); -(a = b) * 5; 1 - (a <> b)
print a < b and b < 5; a < b or b > 5; a = -7 and b = 2; a + 1 = -6; 2 + 2 = 4 and 3 * 3 = 9
print (a); -(a); ((a + b) * (a - b)); (((3)))
print 1 + 2 * 3 - 4 \ 2; 10 - 4 mod 3; 2 * 3 + 4 * 5; 20 \ 3 + 20 mod 3
z = 5 : z = z + 1 : print z; : z = z - 10 : print z; : z = 3 + z : print z; : z = z + 200 : print z; : z = 1 - z : print z
let q = 4 : print q
const big = 70000, half = big \ 2, flag = big > half
print big; half; flag; -big
n = 31 : print n; 32; 127; 128; -1; -128; -129; 32767; 32768&; -32768&; -32769&
