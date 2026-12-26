# The language

mote_basic understands a part of QuickBASIC. A program means the same here, in QuickBASIC, in QBasic and
in [FreeBASIC](https://www.freebasic.net/), so any introduction to QBasic helps. The few differences stand
[near the end of this page](#the-same-program-in-freebasic). This translator is stricter than the others: where a
line probably does not do what it says, it complains.

## A program

```basic
' Switch a lamp on when it is dark, and report once an hour.
'$stub: adc.read 999          ' the answer on a board without an ADC
'$names: 'names.txt'          ' the numbers that stand for names on the radio
const light = 1, lamp = &hC4  ' an ADC channel, and the pin PC4

do
  dark = 0
  for i = 1 to 5
    if adc.read(light) < 300 then dark = dark + 1
    time.pause 100
  next
  if dark >= 3 then pin.write lamp, 1 else pin.write lamp, 0
  radio.send "dusk", dark >= 3
  sleep 3600
loop
```

A line holds one statement, or several with `:` between them. If it ends with ` _`, it goes on in the
next line. `'` begins a comment, and so does `rem`. Small and capital letters are the same.

## Numbers and names

Every number is whole and has 32 bits: from -2147483648 to 2147483647. A temperature is best kept in
tenths, 235 for 23.5 °C. QuickBASIC also has numbers with a fraction, and here they are [still to
do](../README.md#to-do). `&hff` is a hexadecimal number and `&b101` a binary one.

A variable begins to exist when it is used, and its first value is 0. A name begins with a letter and
may contain digits, `_` and dots: `soil.moisture`. `const` gives a name to a fixed number. Only an array
has to be announced, with `dim`:

```basic
const size = 8
dim history(size - 1), offset(-2 to 2)   ' eight elements, 0 to 7, and five
for i = 0 to size - 1
  history(i) = adc.read(2) + offset(i mod 3)
next
print "first"; history(0); "last"; history(size - 1)
```

## Calculating

The operators, from the first to the last:

| operator | |
|---|---|
| `abs(x)` `sgn(x)` `-x` | `sgn` gives -1, 0 or 1 |
| `*` | |
| `\` | divides and drops the fraction: `-7 \ 2` is -3 |
| `mod` | the remainder: `-7 mod 2` is -1 |
| `+` `-` | |
| `=` `<>` `<` `<=` `>` `>=` | |
| `not` | turns every bit around |
| `and` | |
| `or` | |
| `xor` | |

A comparison gives -1 if it is true, which has all bits set, and 0 if it is false. So `and`, `or`, `xor`
and `not` work on conditions and on bits alike. In a condition, everything except 0 counts as true.

In C and Rust, `*`, `\` and `mod` are equal and work from left to right, and `xor` comes before `or`. In
a line where this makes a difference, such as `a \ b * c`, the translator asks for brackets.

## Deciding

```basic
warm = adc.read(1) \ 20
if warm > 40 then print "hot" else print "fine"

if warm > 40 then
  print "hot"
elseif warm > 10 then
  print "fine"
else
  print "cold"
end if

select case warm
case 20
  print "just right"
case 18, 19, 21 to 23
  print "close to it"
case is < 0
  print "frost"
case else
  print "something else"
end select
```

## Repeating

```basic
for i = 1 to 3 : print i; : next            ' 1 2 3
for i = 10 to 0 step -5 : print i; : next   ' 10 5 0
do while level < 1000
  level = level + adc.read(1)
  tries = tries + 1
  if tries = 50 then exit do
loop
do
  tries = tries - 1
loop until tries <= 0
```

The condition stands behind `do` or behind `loop`, with `while` or with `until`. Without one, the loop
goes on for ever, as in most programs for a sensor. `exit do` and `exit for` leave it. `while` and
`wend` are the older form of `do while` and `loop`.

## Procedures

```basic
'$names: 'names.txt'
declare function average (channel)
declare sub report (value)
dim shared reports

report average(2)
report average(3)
print reports; "reports"

function average (channel)
  for i = 1 to 8
    total = total + adc.read(channel)
  next
  average = total \ 8
end function

sub report (value)
  static last
  if value <> last then radio.send "average", value
  last = value
  reports = reports + 1
end sub
```

A `function` gives the value that was stored under its own name, and a `sub` gives none. `exit function`
and `exit sub` leave early.

The variables of a procedure are its own and begin at 0 with every call. `static` makes them keep their
values, and `dim shared` lets procedures use a variable or an array of the main program. A parameter can
only be read: in QuickBASIC, setting one would also change the variable of the caller.

`declare` is for FreeBASIC, which wants to know a procedure before it is used. This translator finds it
by itself, and only checks that the line is right.

## Fixed values

```basic
for i = 1 to 2
  read level, seconds
  pin.write 4, level
  sleep seconds
next
restore                ' begin again with the first value
read level
pin.write 4, level
data 1, 5, 0, 10
```

`restore here` continues with the first `data` behind the label `here`. Behind the last value, `read`
gives 0. The `data` lines stand in the main program, and procedures can read them too.

## Printing

`print "moisture"; m; "of 4095"` writes texts and numbers, with `;` between them. A number has a minus
sign or a blank in front of it, and a blank behind it. A `;` at the end keeps the line open. Two quotes
inside a text are one: `print "{""moisture"":"; m; "}"`. `?` is short for `print`.

There are no text variables: a text stands in `print` or in the call of a device function.

## The hardware

| in BASIC | what it does |
|---|---|
| `sleep seconds` | sleeps as deeply as the chip can |
| `time.pause milliseconds` | waits |
| `adc.read(channel)` | gives an analogue value |
| `dac.write channel, value` | sets an analogue value |
| `pin.read(pin)` | gives 0 or 1 |
| `pin.write pin, level` | sets a pin to 0 or 1 |
| `pin.high pin` | the same as `pin.write pin, 1` |
| `pin.low pin` | the same as `pin.write pin, 0` |
| `radio.send "name", value` | sends a value with [a name](#names-on-the-radio) |
| `screen.clear` | clears the picture |
| `screen.text x, y, "text"` | writes a text into it, with its upper left corner there |
| `screen.number x, y, value` | writes a number |
| `screen.box x, y, width, height` | fills a box |
| `screen.show` | brings the picture to the screen |
| `tone.play frequency, milliseconds` | plays a tone |
| `file.create`, `file.read(...)` and others | [keep numbers and programs](#files) |

What gives a value needs brackets. All else can be written in three ways: `pin.write 4, 1`,
`pin.write(4, 1)` and `call pin.write(4, 1)`.

**Analogue values** go from 0 for ground to 4095 for the supply voltage, on every chip. One that measures
less finely gives them in larger steps. On the ESP32-C6, `adc.read` gives 4095 for 3.3 volts.

**Pins** have the numbers that stand on the board. On a CH32 they begin with a letter, and that is a hexadecimal
digit: PC4 is `&hC4`, and PD6 is `&hD6`. On an ESP32 they are plain numbers. Which pins and channels each chip has
stands with [pins and wires](pinmap.md#the-pins-of-the-modules).

The CH32V003, CH32V002, CH32V006, CH32X035, ESP32-C3 and ESP32-C6 cannot make an analogue voltage. There
`dac.write` switches a pin very fast, and the value sets for how much of the time it is on. A resistor
and a capacitor behind the pin turn this into a voltage.

The name begins with the module that the function belongs to. A module can have a family in front of
it, as in `oled.ssd1306.flush`; for BASIC the whole is one name. A function that the board does not have
is no mistake: it does nothing and gives 0, or what the program says in a line such as
`'$stub: adc.read 999`.

## Names on the radio

`radio.send "moisture", m` is good to read, but the name does not travel. It would take 8 letters of the program, and
8 letters of every message. The sensor sends a number instead, and both sides find it in a list:

```
0 battery
1 moisture
2 day
```

A program says with `'$names: 'names.txt'` which list it uses, and the translator writes the numbers into the bytecode.
A name that is not in the list is refused, so a misspelt one is found on the PC and not in the garden. The list of the
examples is [`examples/names.txt`](../examples/names.txt).

- **One list is for all sensors and for the receiver.** So a number means the same wherever it comes from, and the
  receiver needs only this file to show the names. It does not have to know which program a sensor has.
- **A number stays with its name for ever.** A sensor goes on sending the numbers of the day its program was made. New
  names come at the end, and the number of a name that is not used any more is not given to another one.
- **There are 256 numbers,** because a message has one byte for them. 0 to 15 take one byte in the program and the
  others two, so they are for what is sent most.
- A line that begins with `'` is a comment. All else is a number, a blank and the name, which may have blanks too.

The PC shows the names: `mote run plant.bas` prints `radio.send "moisture", 523`. With the translated file it does not
have the list, and prints `radio.send 1, 523`.

## Files

The variables of a program are gone when it ends or when the battery is empty. What has to stay goes into a file:

```basic
file.create "data", 15                  ' room for 15 numbers, unless the file is there already
total = file.read("data", 1)            ' 0 where nothing was written yet
file.write "data", 1, total + 1
```

| in BASIC | what it does |
|---|---|
| `file.create "data", numbers` | makes a file with room for so many numbers. One that is there stays as it is |
| `file.write "data", index, value` | saves a number. The index counts from 0 |
| `file.read("data", index)` | gives a number |
| `file.size("data")` | gives how many numbers there are: one more than the largest index written |
| `file.delete "data"` | takes the file away |
| `file.update("main", "change")` | makes a new program of the old one and of what has arrived, and gives 1 if it is good |
| `run "main"` | ends this program and starts another one |

If there is no program for `run`, or not a good one, the program goes on in its next line. When the other program ends,
the sensor starts again with `boot`, or with `main` if there is no boot.

A name has 1 to 8 letters. All else is as with arrays: what does not fit changes nothing, and what is not there reads as 0.
**[The files](files.md)** says how they lie in the flash, and how long it lives when a program saves often.

## Several files of BASIC

`'$include: 'filters.bas'` puts another file in this place. Procedures and variables that a program does
not use are left out of the bytecode, so a file with many functions costs nothing.

`'$include:` comes from QuickBASIC, and FreeBASIC knows it too. `'$stub:` and `'$names:` are new, and just comments
for both of them. A misspelt one such as `'$stab:` is refused.

## Line numbers

```basic
10 for i = 1 to 3
20 gosub 100
30 next
40 end
100 print "round"; i
110 return
```

A line number is only a label, needed where a `goto`, a `gosub` or a `restore` leads. A name with a colon
does the same: `again:`. Neither costs anything in the bytecode.

## What the translator refuses

Apart from what is simply wrong:

| for example | why |
|---|---|
| `7 / 2`, `2.5`, `2 ^ 3` | there are no fractions [yet](../README.md#to-do) |
| `1 < x < 5`, `x = y = 5` | the second sign compares the result of the first |
| `if not pin.read(3) then` | `not 1` is -2, which counts as true. `pin.read(3) = 0` is meant |
| `x \ 0`, or `list(9)` in a list of 5 | fixed numbers can be checked at once |
| `for i = 1 to i + 3`, `step 0` | BASICs disagree about the first, and the second never ends |
| `&hffff` | in QuickBASIC this is -1. `&hffff&` is 65535 |
| `print a, b` | there are no columns |

It also warns, and translates nevertheless, when a variable never gets a value, which is often a
misspelt name, when nothing uses a value, when a function gives none, and when nothing jumps to a label.

## The same program in FreeBASIC

A program for a sensor also runs in FreeBASIC, unchanged. Two files from the folder `freebasic` play the
device functions there:

```
fbc -lang qb -include mote.bi plant.bas mote_pc.bas
```

Their readings go up and down by themselves, and they end the program after 20,000 lines. With the same readings,
`mote run --plain` prints the same, except in these cases:

- Nothing stops a program here, and [the bytecode](bytecode.md#the-machine) says what happens instead.
  FreeBASIC ends when it divides by zero, and an index outside an array changes other variables.
- FreeBASIC calculates with two small fixed numbers in 16 bits: `300 * 200` is -5536 there and 60000 here.
  With `300& * 200` both say 60000.
- FreeBASIC does not say in which order it calls several functions in one line. Here it is from left to
  right.
- `command`, `date`, `environ`, `hex`, `inkey`, `left`, `oct`, `right`, `space` and `time` are functions for texts in
  QuickBASIC, with a `$` at the end. In FreeBASIC they can be variables, but neither constants nor procedures. Here they
  can be all of them.

## The words

None of these can be a name, whether mote_basic knows the word or not, because a program should stay a
program for QuickBASIC.

| | |
|---|---|
| known | `abs` `and` `as` `call` `case` `const` `data` `declare` `deflng` `dim` `do` `else` `elseif` `end` `endif` `exit` `for` `function` `gosub` `goto` `if` `is` `let` `long` `loop` `mod` `next` `not` `or` `print` `read` `rem` `restore` `return` `run` `select` `sgn` `shared` `static` `step` `sub` `then` `to` `until` `wend` `while` `xor` |
| later, as they are only work for the translator | `andalso` `byref` `byval` `cint` `clng` `common` `defint` `enum` `eqv` `erase` `imp` `integer` `lbound` `on` `option` `orelse` `stop` `swap` `type` `ubound` |
| need numbers with a fraction: about 2.6 KB more in the interpreter | `atn` `cdbl` `cos` `csng` `defdbl` `defsng` `double` `exp` `fix` `int` `log` `randomize` `rnd` `sin` `single` `sqr` `tan` `timer` |
| need text variables: more memory than a small sensor has | `asc` `chr` `defstr` `instr` `lcase` `len` `lset` `ltrim` `mid` `rset` `rtrim` `spc` `str` `string` `tab` `ucase` `using` `val` |
| files, printers, the graphics of a PC, pointers, errors: nothing for a sensor | `access` `alias` `any` `append` `beep` `binary` `bload` `bsave` `cdecl` `chain` `chdir` `circle` `clear` `close` `cls` `color` `csrlin` `cvd` `cvi` `cvl` `cvs` `defined` `draw` `dynamic` `eof` `erl` `err` `error` `field` `fre` `freefile` `get` `inp` `input` `kill` `lib` `line` `loc` `local` `locate` `lock` `lof` `lpos` `lprint` `mkd` `mkdir` `mki` `mkl` `mks` `name` `open` `out` `output` `paint` `palette` `pascal` `pcopy` `peek` `pmap` `point` `poke` `pos` `preserve` `preset` `pset` `put` `random` `redim` `reset` `resume` `rmdir` `sadd` `screen` `seek` `shell` `stdcall` `stick` `strig` `strptr` `system` `unlock` `varptr` `view` `wait` `width` `window` `write` |

`deflng a-z` and `as long` say what is true here anyway, and are allowed.
