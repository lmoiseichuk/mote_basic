# The bytecode, version 1

What a translated program consists of, and what the interpreter does with it. The interpreter in a
deployed sensor stays the same for years, so **every number on this page is final once the first sensor
is out.** Until then anything here can still change.

`cargo test` compares the tables and the example on this page with the code.

## The machine

A number has 32 bits, one of them the sign. The memory is one row of such numbers, called cells: first
the program's variables, then its arrays, then the stack with the calculations and the procedures that
are running.

An instruction takes its values from the top of the stack and puts its result back there: `total + 1` is *load
total*, *number 1*, *+*. Between two BASIC statements the stack is empty, so a `goto` may jump anywhere.

Two of the operands need a word:

- A **place** is a number from 0 to 255 that names a variable. Every fourth place, so 3, 7, 11 and so on,
  is a slot of the procedure that is running: its arguments come first, and then its own variables. All
  others, so 0, 1, 2, 4, 5, 6, 8 and so on, are the variables of the program.
- A **distance** tells how far to jump. It counts in bytes from the end of the instruction. A jump forward has one byte
  for it, 0 to 255. A jump back has one as well: 255 goes back by 1, 254 by 2, and 0 by 256. With two bytes the
  distance is a number from -32768 to 32767.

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
| an instruction that does not exist | gives some number, and goes on |
| a jump to somewhere behind the program | ends the program |

## The program file

| position | bytes | content |
|---|---|---|
| 0 | 1 | `a1`: the `a` says that this is a program, and the 1 is the version of the bytecode |
| 1 | 2 | the length of the whole file |
| 3 | 1 | cells for the stack |
| 4 | 1 | bits 0 to 3: how many arrays there are; bits 4 to 7: how many stubs |
| 5 | 2 | cells for variables |
| 7 | 2 each | the arrays: for each one the number of the first cell behind it |
| | 3 each | the stubs: a [device function](#the-device-functions), and in two bytes its answer when the firmware does not have it, -32768 to 32767 |
| | | the instructions |
| | | the `data` values, each as one number instruction, and one `END` |
| | 4 | the checksum of everything before it: CRC-32, as in zip files and Ethernet |

The first array begins behind the variables, and every other one behind the array before it. So two numbers side by
side are the bounds of an array, and the last one is the memory for variables and arrays together. The usual answer
of a missing function is 0 and needs no stub.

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
| 63 | parameters and variables in one procedure |
| 15 | parameters of one procedure |
| 15 | arrays |
| 15 | stubs other than 0 |
| 255 | letters in a text |
| 255 | values on the stack at once: calculations, and procedures inside each other |
| 31 | values on the stack at once in one procedure |

## The instructions

What programs use most takes one byte:

- **00 to 2f** are the instructions. Some have operands behind them, the low byte first.
- **30 to a7** stand for an instruction together with a small operand.
- **a8 to ff** stand for two instructions that often follow each other.

An operand has one byte if no other length stands behind it. These instructions take nothing from the stack:

| code | name | operands | what it does |
|---|---|---|---|
| 00 | `END` | | ends the program |
| 01 | `READ` | | gives the next `data` value |
| 02 | `RETURN` | | goes back behind the last `gosub` |
| 03 | `LEAVE` | | leaves a `sub` |
| 05 | `NUMBER_SHORT` | number (2) | gives a number from -32768 to 32767 |
| 06 | `NUMBER_LONG` | number (4) | gives any number |
| 07 | `RESTORE` | position (2) | makes this `data` value the next one. A program that reads begins with it |
| 08 | `JUMP` | distance | jumps forward |
| 09 | `JUMP_BACK` | distance | jumps back |
| 0a | `JUMP_LONG` | distance (2) | jumps anywhere |
| 0b | `GOSUB` | distance (2) | remembers the way back, and jumps |
| 0c | `CALL` | distance | calls a procedure further down, see [below](#procedures) |
| 0d | `CALL_BACK` | distance | calls one further up |
| 0e | `CALL_LONG` | distance (2) | calls one anywhere |
| 0f | `TEXT` | length, letters | gives this text, for a device function |
| 10 | `HUNDREDS` | number | gives this number times 100: people like round numbers |
| 11 | `DEVICE` | function | calls this [device function](#the-device-functions), and takes its arguments |
| 12 | `LOAD` | place | gives the number in this place |

These take one value:

| code | name | operands | what it does |
|---|---|---|---|
| 13 | `STORE` | place | stores it in this place |
| 14 | `ADD_TO` | place | adds it to the number in this place |
| 15 | `NEXT` | place, distance | the end of a `for`: adds 1 to the number in this place, and jumps back unless it is above the value |
| 16 | `ELEMENT` | array | takes it as an index, and gives this element of the array or stores into it |
| 17 | `LEAVE_WITH_VALUE` | | leaves a `function` with this value |
| 18 | `JUMP_ZERO` | distance | jumps forward if it is 0 |
| 19 | `JUMP_ZERO_BACK` | distance | jumps back |
| 1a | `JUMP_ZERO_LONG` | distance (2) | jumps anywhere |
| 1b | `ABSOLUTE` | | `abs` |
| 1c | `JUMP_NOT_ZERO` | distance | jumps forward if it is not 0 |
| 1d | `JUMP_NOT_ZERO_BACK` | distance | jumps back |
| 1e | `JUMP_NOT_ZERO_LONG` | distance (2) | jumps anywhere |
| 1f | `SIGN` | | `sgn`: -1, 0 or 1 |
| 20 | `NOT` | | turns every bit around |
| 21 | `NEGATIVE` | | changes the sign |

The operand of `ELEMENT` is twice the number of the array. With 1 added to it, it takes the index, and below it the
value to store. The index counts from 0, whatever `dim` says.

And these take two. The right one is on top:

| code | name | operands | what it does |
|---|---|---|---|
| 22 | `ADD` | | `+` |
| 23 | `SUBTRACT` | | `-` |
| 24 | `MULTIPLY` | | `*` |
| 25 | `DIVIDE` | | `\`: drops the fraction, so `-7 \ 2` is -3 |
| 26 | `REMAINDER` | | `mod`: with the sign of the left number, so `-7 mod 2` is -1 |
| 27 | `XOR` | | `xor` |
| 28 | `AND` | | `and` |
| 29 | `LESS` | | `<`: gives -1 if it is true and 0 if not, like all six |
| 2a | `EQUAL` | | `=` |
| 2b | `LESS_OR_EQUAL` | | `<=` |
| 2c | `GREATER` | | `>` |
| 2d | `NOT_EQUAL` | | `<>` |
| 2e | `GREATER_OR_EQUAL` | | `>=` |
| 2f | `OR` | | `or` |

The numbers follow from the interpreter's size. All that take a value come from 13 on, so it is taken in one place for
all of them. The last two bits of a jump say how its distance is written. The lower three bits of a comparison say when
it is true: 1 for less, 2 for equal, 4 for greater.

### An instruction and its operand in one byte

`35` is the number 5. If the instruction has a second operand, that one stands behind this byte.

| one instruction | name | operand | |
|---|---|---|---|
| 30 to 37 | `NUMBER` | 0 to 7 | gives this number |
| 38 to 3f | `NUMBER` | 8 to 15 | |
| 40 to 47 | `NUMBER_WIDE` | 0 to 7 | 256 times this, plus the byte behind it: a number up to 2047 |
| 48 to 4f | `HUNDREDS` | 1 to 8 | |
| 50 to 57 | `HUNDREDS` | 9 to 16 | |
| 58 to 5f | `TEXT` | 3 to 10 | |
| 60 to 67 | `LOAD` | 0 to 7 | |
| 68 to 6f | `LOAD` | 8 to 15 | |
| 70 to 77 | `DEVICE` | 0 to 7 | |
| 78 to 7f | `DEVICE` | 8 to 15 | |
| 80 to 87 | `STORE` | 0 to 7 | |
| 88 to 8f | `STORE` | 8 to 15 | |
| 90 to 97 | `ADD_TO` | 0 to 7 | |
| 98 to 9f | `ELEMENT` | 0 to 7 | the first four arrays |
| a0 to a7 | `NEXT` | 0 to 7 | |

### Two instructions in one byte

What belongs behind the first one stands behind this byte, and then what belongs behind the second one.

| two instructions | first | second | for example |
|---|---|---|---|
| a8 to af | `LOAD` 0 to 7 | `DEVICE` 0 | `radio.send "x", x` |
| b0 to b7 | `LOAD` 0 to 7 | `ELEMENT` 0 | `list(i)` |
| b8 to bf | `LOAD` 0 to 7 | `NUMBER` 0 | `if x > 0` |
| c0 to c7 | `LOAD` 0 to 7 | `NUMBER` 1 | `if x = 1` |
| c8 to cf | `NUMBER` 0 to 7 | `DEVICE` 4 | `adc.read(2)` |
| d0 to d7 | `AND` to `OR` | `JUMP_ZERO` | the end of every `if` |
| d8 to df | `NUMBER` 0 | `STORE` 0 to 7 | `x = 0` |
| e0 to e7 | `NUMBER` 0 | `STORE` 8 to 15 | |
| e8 to ef | `NUMBER` 1 | `STORE` 0 to 7 | `x = 1`, `for i = 1` |
| f0 to f7 | `NUMBER` 1 | `ADD_TO` 0 to 7 | `x = x + 1` |
| f8 to ff | `NUMBER_WIDE` 0 | `DEVICE` 0 to 7 | `time.pause 20` |

### Procedures

The caller puts the arguments on the stack, and then comes the call. A procedure begins with two bytes about its size:

| bits | content |
|---|---|
| 0 to 3 | the number of its arguments |
| 4 to 9 | the number of its own variables, which begin at 0 |
| 10 to 14 | the cells that its calculations need |
| 15 | 1 if it gives a value |

Behind the own variables the machine keeps the way back, in two more cells. `LEAVE` takes everything away,
from the arguments up. `LEAVE_WITH_VALUE` puts the value in their place.

## The device functions

Every function has a fixed number, and the number tells how many arguments it takes and whether it gives a value. So
an old sensor can pass over a function it has never heard of: it knows how many arguments to take from the stack and
whether a value has to come back, and the stub is that value.

- **From 10 on** the first digit says it: 1 without arguments, 2 with one, 3 with two, up to 7 with six. With 8 more,
  so from 9 to f, the function gives a value. The second digit counts the functions of the same kind.
- **00 to 0f** are the functions that programs use most, because they have an instruction of one byte. The
  interpreter has a list of what they take and give.

| number | in BASIC | arguments | gives a value |
|---|---|---|---|
| 00 | `radio.send` | name, number | no |
| 01 | `pin.high` | number | no |
| 02 | `pin.low` | number | no |
| 03 | `print number` | number | no |
| 04 | `adc.read` | number | yes |
| 05 | `time.pause` | number | no |
| 06 | `pin.read` | number | yes |
| 07 | `sleep` | number | no |
| 08 | `print text` | text | no |
| 09 | `print line` | | no |
| 0a | `pin.write` | number, number | no |
| 0b | `screen.number` | number, number, number | no |
| 0c | `screen.text` | number, number, text | no |
| 0d | `tone.play` | number, number | no |
| 0e | `dac.write` | number, number | no |
| 0f | `screen.box` | number, number, number, number | no |
| 10 | `screen.clear` | | no |
| 11 | `screen.show` | | no |
| 20 | `file.delete` | file | no |
| 30 | `file.create` | file, number | no |
| 40 | `file.write` | file, number, number | no |
| a0 | `run program` | file | yes |
| a1 | `file.size` | file | yes |
| b0 | `file.read` | file, number | yes |
| b1 | `file.update` | file, file | yes |

`sleep` counts in seconds and `time.pause` in milliseconds. The three parts of `print` have no name of
their own in BASIC. For a text the function gets one number: the position of its first letter in the
program, and in the upper 16 bits its length. For a name it gets the number that stands for it in
[the list of names](language.md#names-on-the-radio).

## An example

[`examples/plant.bas`](../examples/plant.bas), as `mote list` shows it. Everything but the bytes is a comment: the lines of
the program, and behind the bytes their position and what they mean.

```
' 34 bytes of flash, 20 bytes of memory

a1                 '     0  a program, version 1 of the bytecode
22 00              '     1  34 bytes
03                 '     3  cells for the stack: 3
10                 '     4  arrays: 0, stubs: 1
02 00              '     5  cells for variables: 2
04 e7 03           '     7  999 without adc.read

' examples/plant.bas:13: do
' examples/plant.bas:14: total = 0
d8                 '    10  number 0, store total
' examples/plant.bas:15: for i = 1 to 8
e9                 '    11  number 1, store i
' examples/plant.bas:16: total = total + adc.read(probe)
ca                 '    12  number 2, adc.read
90                 '    13  add to total
' examples/plant.bas:17: next
38                 '    14  number 8
a1 fb              '    15  next i, back to 12
' examples/plant.bas:18: radio.send "moisture", total \ 8
31                 '    17  number 1
60                 '    18  load total
38                 '    19  number 8
25                 '    20  \
70                 '    21  radio.send
' examples/plant.bas:19: radio.send "battery", adc.read(battery)
30                 '    22  number 0
cb                 '    23  number 3, adc.read
70                 '    24  radio.send
' examples/plant.bas:20: sleep 3600
10 24              '    25  number 3600
77                 '    27  sleep
' examples/plant.bas:21: loop
09 ec              '    28  jump to 10

aa 19 73 05        '    30  the checksum, and so the name of this program: 057319aa
```

## Size before speed

This bytecode works with a stack and not with registers, because that makes it short.

- **The radio is what costs.** Every byte has to be sent and received. Running costs nearly nothing: one
  measurement of [`plant.bas`](../examples/plant.bas) takes 56 instructions, about one and a half
  milliseconds on a CH32V002 at 8 MHz, and then it sleeps for an hour.
- **Whatever has to be fast is native,** behind a device function.
- **Registers would not be faster on the small chips.** A CH32V003, CH32V002 or CH32V006 has 16 of them, and the
  interpreter needs them itself. So a program's registers would lie in RAM, just as its stack does.

`total = total + x` takes two instructions and two bytes here: *load x*, *add to total*. With registers it would be
one instruction of about four bytes, and calculations with brackets and calls would become longer.

What has a byte of its own came from counting what programs are made of: the [examples](../examples/README.md) and
the [benchmarks](../benchmarks/README.md). Two rules decided what got in: it must not make the interpreter larger than
what it saves is worth, and it must not make the rest harder to read. So an instruction always has whole bytes, and
nothing is packed.

## How it may grow

1. **Something new is a device function.** A sensor that does not have it answers with the stub, and the
   program runs.
2. **A number is never used again** for anything else, even if its function is gone.
3. **A new instruction needs a new version**, because an old interpreter would do something wrong with
   it. The translator writes the lowest version that is enough for a program, so the others still run
   everywhere. An interpreter refuses a program with a higher version than its own.
4. **There is room** for device functions: most of their numbers are free. Of the instructions only 04 is.
