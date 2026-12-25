# The bytecode, version 1

What a translated program consists of, and what the interpreter does with it. The interpreter in a
deployed sensor stays the same for years, so **every number on this page is final once the first sensor
is out.** Until then anything here can still change.

`cargo test` compares the tables and the example on this page with the code.

## The machine

A number has 32 bits, one of them the sign. The memory is one row of such numbers, called cells: first
the program's variables, then its arrays, then the stack with the calculations and the procedures that
are running.

An instruction is one byte. Its operands follow, the low byte first. It takes its values from the top
of the stack and puts its result back there: `total + 1` is *load total*, *number 1*, *+*. Between two
BASIC statements the stack is empty, so a `goto` may jump anywhere.

Two of the operands need a word:

- A **place** is a number from 0 to 255 that names a variable. Every fourth place, so 3, 7, 11 and so on,
  is a slot of the procedure that is running: its arguments come first, and then its own variables. All
  others, so 0, 1, 2, 4, 5, 6, 8 and so on, are the variables of the program.
- A **distance** tells how far to jump. It counts in bytes from the end of the instruction, and
  backwards it is negative.

Nothing stops a program except its own end:

| what happens | what the machine does |
|---|---|
| a division by zero, also in `mod` | gives 0 |
| a result that needs more than 32 bits | wraps around: 2147483647 + 1 is -2147483648 |
| an index outside its array | reads 0, or stores nothing |
| a device function that the firmware does not have | gives the program's stub, or 0 |
| a procedure for which there is no memory left | passes it over and gives 0 |
| a ninth `gosub` inside eight others | forgets the oldest way back |
| `return` without `gosub` | does nothing |
| `read` behind the last `data` value | gives 0 |
| an instruction that does not exist | goes on with the next byte, and the stack may have lost a value |
| a jump to somewhere behind the program | ends the program |

## The program file

| position | bytes | content |
|---|---|---|
| 0 | 1 | the letter `m` |
| 1 | 1 | the version of the bytecode: 1 |
| 2 | 2 | the length of the whole file |
| 4 | 2 | cells for variables and arrays |
| 6 | 1 | cells for the stack |
| 7 | 1 | the table's line of the first device function |
| 8 | 1 | the table's line of the first stub |
| 9 | 1 | how many lines the table has |
| 10 | 2 each | the table, see below |
| | | the instructions |
| | | the `data` values, each as one number instruction, and one `END` |
| | 4 | the checksum of everything before it: CRC-32, as in zip files and Ethernet |

The table has lines of two bytes. First come the arrays, then the device functions, then the stubs:

| lines | content |
|---|---|
| two for each array | its first cell, and how many elements it has |
| one for each device function | which one it is, see [below](#the-device-functions) |
| one for each stub | the answer when the firmware does not have the function, -32768 to 32767 |

The first stub belongs to the first device function, and so on. Functions with the usual answer 0 come
last, and need no line for it.

All positions count from the beginning of the file, so a program runs wherever it lies in the flash.

A sensor knows from these numbers whether it has enough memory **before** it starts a program, so it can
refuse one that is too large and keep the one it has. Only a procedure that calls itself can need more
than the file says. The checksum also serves as the program's name: a sensor reports it to tell which
program it runs.

What one program may have:

| at most | of |
|---|---|
| 64 KB | program file, and 32 KB for a single jump |
| 192 | variables outside of procedures |
| 64 | parameters and variables in one procedure |
| 255 | lines in the table |
| 255 | letters in a text |
| 255 | values on the stack at once: calculations, and procedures inside each other |

## The instructions

Small numbers, the first few variables and jumps over a few bytes are by far the most frequent. So these
instructions have an operand from 0 to 255 and two forms, and nearly all of a program is written in the
short one:

- **long**: the code, and the operand in the next byte. `11 2a` is the number 42.
- **short**: both in one byte, if the operand is below 16. `95` is the number 5: the first digit stands
  for the instruction, and the second one is the operand.

| long | short | name | operand | behind it | what it does |
|---|---|---|---|---|---|
| 0b | | `NEXT_PLACE` | place | limit's place, distance | the end of a `for`: adds 1 to the number in this place, and jumps back unless it is above the limit |
| 0c | 40 to 4f | `NEXT_NUMBER` | place | limit, distance | the same with a limit from -128 to 127 |
| 0d | 50 to 5f | `INCREASE` | place | amount | adds -128 to 127 to the number in this place |
| 0e | 60 to 6f | `ADD_ONE` | place | | adds 1 to it |
| 0f | 70 to 7f | `CLEAR` | place | | stores 0 there |
| 10 | 80 to 8f | `LOAD` | place | | gives the number in this place |
| 11 | 90 to 9f | `NUMBER` | number | | gives this number |
| 12 | a0 to af | `HUNDREDS` | number | | gives it times 100: people like round numbers |
| 13 | b0 to bf | `TEXT` | length | letters | gives this text, for a device function |
| 14 | c0 to cf | `STORE` | place | | takes a value and stores it in this place |
| 15 | d0 to df | `JUMP_ZERO` | distance | | takes a value and jumps if it is 0 |
| 16 | e0 to ef | `ELEMENT` | array | | takes an index and gives this element of the array, or stores into it |
| 17 | f0 to ff | `DEVICE` | function | | calls the device function in this line of the program's list, and takes its arguments |

The distance of the first two is how many bytes to go back, and that of `JUMP_ZERO` how many to go on, so
both are 0 to 255. The operand of `ELEMENT` is twice the number of the array. With 1 added to it, it takes
the index, and below it the value to store. The index counts from 0, whatever `dim` says.

All other instructions have one code, and their operands stand behind it. An operand is one byte long if
no other length stands behind it. These take nothing from the stack:

| code | name | operands | what it does |
|---|---|---|---|
| 00 | `END` | | ends the program |
| 01 | `READ` | | gives the next `data` value |
| 02 | `JUMP` | distance | jumps |
| 03 | `JUMP_LONG` | distance (2) | the same |
| 04 | `NUMBER_SHORT` | number (2) | gives a number from -32768 to 32767 |
| 05 | `NUMBER_LONG` | number (4) | gives any number |
| 06 | `GOSUB` | distance (2) | remembers the way back, and jumps |
| 07 | `RETURN` | | goes back behind the last `gosub` |
| 08 | `CALL` | distance (2) | calls a procedure, see below |
| 09 | `LEAVE` | | leaves a `sub` |
| 0a | `RESTORE` | position (2) | makes this `data` value the next one. A program that reads begins with it |

These take one value:

| code | name | operands | what it does |
|---|---|---|---|
| 18 | `JUMP_NOT_ZERO` | distance | jumps if it is not 0 |
| 19 | `JUMP_NOT_ZERO_LONG` | distance (2) | the same |
| 1a | `LEAVE_WITH_VALUE` | | leaves a `function` with this value |
| 1b | `JUMP_ZERO_LONG` | distance (2) | jumps if it is 0, also back |
| 1c | `NOT` | | turns every bit around |
| 1d | `NEGATIVE` | | changes the sign |
| 1e | `ABSOLUTE` | | `abs` |
| 1f | `SIGN` | | `sgn`: -1, 0 or 1 |

And these take two. The right one is on top:

| code | name | operands | what it does |
|---|---|---|---|
| 20 | `OR` | | `or` |
| 21 | `XOR` | | `xor` |
| 22 | `AND` | | `and` |
| 23 | `ADD` | | `+` |
| 24 | `SUBTRACT` | | `-` |
| 25 | `MULTIPLY` | | `*` |
| 26 | `DIVIDE` | | `\`: drops the fraction, so `-7 \ 2` is -3 |
| 27 | `REMAINDER` | | `mod`: with the sign of the left number, so `-7 mod 2` is -1 |
| 29 | `LESS` | | `<`: gives -1 if it is true and 0 if not, like all six |
| 2a | `EQUAL` | | `=` |
| 2b | `LESS_OR_EQUAL` | | `<=` |
| 2c | `GREATER` | | `>` |
| 2d | `NOT_EQUAL` | | `<>` |
| 2e | `GREATER_OR_EQUAL` | | `>=` |

The numbers follow from the interpreter's size. All that take a value come from 14 on, so it is taken in
one place for all of them. Jumps with two bytes have odd codes. The lower three bits of a comparison say
when it is true: 1 for less, 2 for equal, 4 for greater.

### Procedures

The caller puts the arguments on the stack, and then comes `CALL`. A procedure begins with three bytes:

| byte | content |
|---|---|
| 1 | the number of its arguments, plus 128 if it gives a value |
| 2 | the number of its own variables, which begin at 0 |
| 3 | the cells that its calculations need |

Behind the own variables the machine keeps the way back, in two more cells. `LEAVE` takes everything away,
from the arguments up. `LEAVE_WITH_VALUE` puts the value in their place.

## The device functions

A program does not contain the numbers of device functions in its instructions, but has its own list of
them. In the [table](#the-program-file) every function has a line of two bytes:

| byte | content |
|---|---|
| 1 | the module |
| 2 | bits 0 to 3: the function's number in the module; bits 4 to 6: how many arguments it takes; bit 7: it gives a value |

So an old sensor can pass over a function it has never heard of: it knows how many arguments to take
from the stack and whether a value has to come back, and the stub is that value.

| module | number | in BASIC | arguments | gives a value |
|---|---|---|---|---|
| 0 | 0 | `sleep` | number | no |
| 0 | 1 | `time.pause` | number | no |
| 1 | 0 | `print text` | text | no |
| 1 | 1 | `print number` | number | no |
| 1 | 2 | `print line` | | no |
| 2 | 0 | `pin.read` | number | yes |
| 2 | 1 | `pin.write` | number, number | no |
| 2 | 2 | `pin.high` | number | no |
| 2 | 3 | `pin.low` | number | no |
| 3 | 0 | `adc.read` | number | yes |
| 4 | 0 | `dac.write` | number, number | no |
| 5 | 0 | `radio.send` | text, number | no |
| 6 | 0 | `screen.clear` | | no |
| 6 | 1 | `screen.show` | | no |
| 6 | 2 | `screen.text` | number, number, text | no |
| 6 | 3 | `screen.number` | number, number, number | no |
| 6 | 4 | `screen.box` | number, number, number, number | no |
| 7 | 0 | `tone.play` | number, number | no |

`sleep` counts in seconds and `time.pause` in milliseconds. The three parts of `print` have no name of
their own in BASIC. For a text the function gets one number: the position of its first letter in the
program, and in the upper 16 bits its length.

A module has up to 16 functions. A larger one takes a second module number.

## An example

[`examples/plant.bas`](../examples/plant.bas), as `mote list` shows it: position, bytes, meaning.

```
62 bytes of flash, 20 bytes of memory
plant.bas:5: do
plant.bas:6: total = 0
     18  70               store 0 in total
plant.bas:7: for i = 1 to 8
     19  91               number 1
     20  c1               store i
plant.bas:8: total = total + adc.read(probe)
     21  80               load total
     22  92               number 2
     23  f0               adc.read
     24  23               +
     25  c0               store total
plant.bas:9: next
     26  41 08 08         next i up to 8, back to 21
plant.bas:10: radio.send "moisture", total \ 8
     29  b8 6d 6f 69 73   text "moisture"
     38  80               load total
     39  98               number 8
     40  26               \
     41  f1               radio.send
plant.bas:11: radio.send "battery", adc.read(battery)
     42  b7 62 61 74 74   text "battery"
     50  93               number 3
     51  f0               adc.read
     52  f1               radio.send
plant.bas:12: sleep 3600
     53  12 24            number 3600
     55  f2               sleep
plant.bas:13: loop
     56  02 d8            jump to 18
```

The first 18 bytes are the header and the table with three device functions and one stub:

| bytes | meaning |
|---|---|
| `6d 01` | `m`, version 1 |
| `3e 00` | 62 bytes |
| `02 00 03` | 2 cells for variables, 3 for the stack |
| `00 03 04` | device functions from line 0 on, stubs from line 3 on, 4 lines |
| `03 90` | `adc.read`: one argument, gives a value |
| `05 20` | `radio.send`: two arguments |
| `00 10` | `sleep`: one argument |
| `e7 03` | 999 without an ADC |

## Size before speed

This bytecode works with a stack and not with registers, because that makes it short.

- **The radio is what costs.** Every byte has to be sent and received. Running costs nearly nothing: one
  measurement of [`plant.bas`](../examples/plant.bas) takes 62 instructions, about one and a half
  milliseconds on a CH32V002 at 8 MHz, and then it sleeps for an hour.
- **Whatever has to be fast is native,** behind a device function.
- **Registers would not be faster on the smallest chips.** A CH32V003 or CH32V002 has 16 of them, and the
  interpreter needs them itself. So a program's registers would lie in RAM, just as its stack does.

`total = total + x` takes four instructions and four bytes here: *load total*, *load x*, *+*, *store total*.
With registers it would be one instruction of about four bytes as well, and calculations with brackets
and calls would become longer. `INCREASE` and `NEXT_NUMBER` name their variables all the same, because
nearly every loop needs them and is shorter with them.

The short form came from counting what programs are made of. Two rules decided what got in: it must not
make the interpreter larger than what it saves is worth, and it must not make the rest harder to read. A
comparison and its jump in one instruction did not pass, for example: it would save about two bytes a
program and cost the interpreter about thirty.

## How it may grow

1. **Something new is a device function.** A sensor that does not have it answers with the stub, and the
   program runs.
2. **A number is never used again** for anything else, even if its function is gone.
3. **A new instruction needs a new version**, because an old interpreter would do something wrong with
   it. The translator writes the lowest version that is enough for a program, so the others still run
   everywhere. An interpreter refuses a program with a higher version than its own.
4. **There is room:** the codes 28 and 2f to 3f are free, and so are the
   modules 8 to 255.
