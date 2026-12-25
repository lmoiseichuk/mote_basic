' mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
' After for.wren, Copyright (c) 2013-2021 Robert Nystrom and Wren Contributors under MIT License
'
' Filling a list with 10,000 numbers and adding them up.
'
' A list in Wren grows while it is filled, and an array has its size from the beginning. A chip with less memory
' fills a smaller one several times, see README.md for its `size`.
'
' Try it: tools/linux64/mote run benchmarks/list_build.bas --memory 41000

const elements = 10000
const size = 10000
dim list(size - 1)

for first = 0 to elements - 1 step size
  for i = 0 to size - 1
    list(i) = first + i
  next
  for i = 0 to size - 1
    sum = sum + list(i)
  next
next
print sum
