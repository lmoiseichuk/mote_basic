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
| 64 | parameters and variables in one procedure |
| 15 | arrays |
| 15 | stubs other than 0 |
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
| 17 | f0 to ff | `DEVICE` | function | | calls this [device function](#the-device-functions), and takes its arguments |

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

Every function has a fixed number, and the number tells how many arguments it takes and whether it gives a value. So
an old sensor can pass over a function it has never heard of: it knows how many arguments to take from the stack and
whether a value has to come back, and the stub is that value.

- **From 10 on** the first digit says it: 1 without arguments, 2 with one, 3 with two, up to 7 with six. With 8 more,
  so from 9 to f, the function gives a value. The second digit counts the functions of the same kind.
- **00 to 0f** are the functions that programs use most, because they have an instruction of one byte. The
  interpreter has a list of what they take and give.

| number | in BASIC | arguments | gives a value |
|---|---|---|---|
| 00 | `radio.send` | text, number | no |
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

`sleep` counts in seconds and `time.pause` in milliseconds. The three parts of `print` have no name of
their own in BASIC. For a text the function gets one number: the position of its first letter in the
program, and in the upper 16 bits its length.

## An example

[`examples/plant.bas`](../examples/plant.bas), as `mote list` shows it: position, bytes, meaning.

```
54 bytes of flash, 20 bytes of memory
plant.bas:5: do
plant.bas:6: total = 0
     10  70               store 0 in total
plant.bas:7: for i = 1 to 8
     11  91               number 1
     12  c1               store i
plant.bas:8: total = total + adc.read(probe)
     13  80               load total
     14  92               number 2
     15  f4               adc.read
     16  23               +
     17  c0               store total
plant.bas:9: next
     18  41 08 08         next i up to 8, back to 13
plant.bas:10: radio.send "moisture", total \ 8
     21  b8 6d 6f 69 73   text "moisture"
     30  80               load total
     31  98               number 8
     32  26               \
     33  f0               radio.send
plant.bas:11: radio.send "battery", adc.read(battery)
     34  b7 62 61 74 74   text "battery"
     42  93               number 3
     43  f4               adc.read
     44  f0               radio.send
plant.bas:12: sleep 3600
     45  12 24            number 3600
     47  f7               sleep
plant.bas:13: loop
     48  02 d8            jump to 10
```

The first 10 bytes are the header and one stub:

| bytes | meaning |
|---|---|
| `a1` | a program, version 1 |
| `36 00` | 54 bytes |
| `03` | 3 cells for the stack |
| `10` | no arrays, one stub |
| `02 00` | 2 cells for variables |
| `04 e7 03` | 999 without `adc.read` |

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
4. **There is room:** the codes 28 and 2f to 3f are free, and so are most numbers of device functions.
