' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
' After fib.wren, Copyright (c) 2013-2021 Robert Nystrom and Wren Contributors under MIT License
'
' Calls and arithmetic: the 24th Fibonacci number in the slowest way, five times.
'
' Try it: tools/linux64/mote run benchmarks/fib.bas

declare function fib (n)

for round = 1 to 5
  print fib(24)
next

function fib (n)
  if n < 2 then fib = n else fib = fib(n - 1) + fib(n - 2)
end function
