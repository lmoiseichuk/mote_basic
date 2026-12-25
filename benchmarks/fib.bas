' Calls and arithmetic: the 24th Fibonacci number in the slowest way, five times.
declare function fib (n)

for round = 1 to 5
  print fib(24)
next

function fib (n)
  if n < 2 then fib = n else fib = fib(n - 1) + fib(n - 2)
end function
