# mote_basic

A small BASIC for small sensors: the idea of
[Maté](https://www.cs.ubc.ca/~krasic/cpsc538a/papers/mate.pdf), implemented in Rust for the CH32V003
and up, modular and updatable over the air.

**Status, December 2026:** the translator works, and so does the emulator, which runs programs on the PC.
There is [firmware](doc/firmware.md) for the CH32V003, CH32V002, CH32V006, CH32X035 and ESP32-C6, with modules for
`print`, `sleep`, the ADC, pins, an analogue output and files, so boot can start main and replace it. The tests of the
language print the same on each of these chips as with FreeBASIC. The radio is still to be written.

## What it is for

A mote is a small wireless sensor node. This project is for battery-powered ones with 16 to 64 KB of
flash that report through a serial radio module, such as the HC-11, HC-12, HC-14 or HC-15, and that

- have to be updated over the air, because nobody wants to open their boxes again;
- may need more code during their life than fits into their flash at once.

A program is written in BASIC, translated on the PC into dense bytecode and sent to the sensor by
radio. The sensor runs it in place, from its flash. The native firmware underneath stays as it was.

This is the room that each chip has, with all modules in its firmware:

| room on the chip | flash for files | a program that can be updated | memory for its numbers | good for |
|---|---|---|---|---|
| CH32V003 | 9 KB | up to 4.5 KB | 1.25 KB | a simple sensor with a battery |
| CH32V002 | 8.5 KB | up to 4.25 KB | 2.75 KB | the same, with more numbers |
| CH32V006 | 54.5 KB | up to 27.25 KB | 6.75 KB | a sensor with a battery that will learn more later |
| CH32X035 | 54.75 KB | up to 27.25 KB | 16 KB | the same, with a solar cell or a large battery |
| ESP32-C6 | 3,576 KB | up to 64 KB | 128 KB | more than most sensors need |

- **An update needs room for two programs,** because the old one stays [until the new one is
  complete](doc/files.md#one-way-to-change-anything). So a program can have half of the flash for files, if there are no
  others.
- **On the ESP32-C6 the interpreter sets the limits, not the chip.** A program ends at 64 KB because [its
  format](doc/bytecode.md#the-program-file) counts its bytes with 16 bits. Its numbers have 128 KB because the firmware
  keeps a quarter of the chip's 512 KB of RAM for them. The rest of the flash is for data and for more programs, which
  can start each other with `run`.
- **That is much BASIC:** the plant sensor below has 34 bytes.
- **The radio will take some of it.** That module is still to be written. A module that a sensor does not need can be
  left out, and then its flash is free for files.
- **The CH32X035 takes about half a milliamp in deep sleep,** many times as much as the other CH32 chips. That is 12 mAh
  a day, so 3,000 mAh are enough for about eight months of sleep.

The ESP32-C3 and ESP32-C6 are the upper end. Chips of that size and above have better choices, such
as [MicroPython](https://github.com/micropython/micropython) or
[wren-rs](https://github.com/lmoiseichuk/wren-rs). The small ones do not: MicroPython needs at least
256 KB of flash and 16 KB of RAM, and [wasm3](https://github.com/wasm3/wasm3), a small WebAssembly
interpreter, about 64 KB and 10 KB.

## A first program

A plant sensor, [`examples/plant.bas`](examples/plant.bas):

```basic
' Plant sensor: measure, report, sleep for an hour.
'$stub: adc.read 999            ' the answer on hardware without an ADC
'$names: 'names.txt'            ' the numbers that stand for names on the radio
const probe = 2, battery = 3    ' ADC channels

do
  total = 0
  for i = 1 to 8
    total = total + adc.read(probe)
  next
  radio.send "moisture", total \ 8
  radio.send "battery", adc.read(battery)
  sleep 3600
loop
```

The PC can run it without any hardware, with readings given on the command line. An hour of sleep takes
no time there:

```
$ tools/linux64/mote run examples/plant.bas adc.read.2=521,530,518 --sleeps 2
  0:00:00   radio.send "moisture", 523
  0:00:00   radio.send "battery", 999
  0:00:00   sleep 3600
  1:00:00   radio.send "moisture", 522
  1:00:00   radio.send "battery", 999
  1:00:00   sleep 3600

stopped after 2 sleeps, 2:00:00 on its clock, 111 instructions
34 bytes of flash, 20 bytes of memory
missing here, so the program got their stubs: adc.read.3
```

[The other examples](examples/README.md) tell in their first lines how to try them.

## The command `mote`

`tools/linux64/mote` is ready to run on a PC with a 64-bit Linux. The PC is no port: the command comes from
[`crates/emulator`](crates/emulator), with the same interpreter that runs on a sensor, and only the device functions are
played by the PC. On another PC, `cargo install --path crates/emulator` builds and installs it. These pages call it
`mote` for short.

| command | what it does |
|---|---|
| `mote run plant.bas` | runs a program on the PC, with [readings](#a-first-program) from the command line |
| `mote list plant.bas` | shows [the bytecode](doc/bytecode.md#an-example), with a comment behind every byte |
| `mote translate plant.bas plant.mote --list plant.txt` | writes the file for a sensor, and the same with these comments |
| `mote image`, `mote files`, `mote change` | are for [the flash of a sensor](doc/files.md#the-first-flash) and [updates](doc/files.md#an-update) |
| `mote chips` | shows [what each chip has](doc/files.md#how-many-files): memory, flash and files. The option `--chip` chooses one |

`mote` alone explains the rest.

## Why bytecode

Because of the radio. An HC-12 takes 9,600 baud by default, and every byte costs battery:

| what is sent | bytes | time at 9,600 baud |
|---|---|---|
| firmware that fills a 16 KB chip | 16,384 | 17 s |
| [`irrigation.bas`](examples/irrigation.bas), 62 lines | 213 | 0.22 s |

Listening costs even more. An HC-12 draws [about 16 mA](https://www.elecrow.com/download/HC-12.pdf)
while it listens in its default mode. Five seconds an hour take 0.5 mAh a day; listening all the time
takes 384. So a sensor listens for a few seconds after each report and sleeps the rest of the time.

Native code could be sent in pieces too, and would be [about twice as long as the
bytecode](benchmarks/README.md#how-dense-the-bytecode-is). But it
has to be built for one chip and one version of the firmware, and a single mistake in it can overwrite
anything, boot included. A BASIC program is one file for every chip and every version, and it can
only reach its own variables and the device functions.

## How it is put together

| in flash | changed |
|---|---|
| the native part: interpreter, device modules, radio, files | by cable only |
| the file **boot**, a small BASIC program | by cable |
| the file **main**, the BASIC program that does the work | over the air |
| other files: more programs, saved values | over the air, or by a program |

Boot reports, receives a new main and starts it, nothing else. A broken one can be repaired only by
cable, so it is short and the best tested part. It takes over when

- **main is missing or damaged:** its checksum tells;
- **main hangs or crashes:** the watchdog restarts the chip, and after three failed starts boot stays
  in charge;
- **main runs, but no report gets through:** main counts as failed until its first report has been
  acknowledged;
- **main has ended:** a program for setup or calibration does its work once, and boot asks for the next
  one.

Main can be replaced as often as needed. That is how a sensor gets more code than its flash holds:
setup, calibration and daily work can be three programs, sent one after the other, with their results
kept in the saved values.

Boot starts main with `run "main"`, which is QuickBASIC too. If there is no good main, `run` does nothing,
and boot goes on in its next line. FreeBASIC also goes on if it cannot find the program.

**[The files](doc/files.md)** are kept as simply as possible: one flat list with the name, position and size of each,
and every file in one piece, so that a program can run where it lies. The list exists twice, and the power can fail at
any moment without harm. `mote image` puts the firmware, boot and main into one file for the first flash.

**Boot can also be left out.** Then main starts by itself: a device that nobody updates, with BASIC only because its code
is small.

## A program always runs

A new program must also work on an old sensor, whose firmware may lack a function or whose board may
lack the hardware. So a missing device function is never an error: it does nothing and answers 0. A
program that needs another answer says so:

```basic
'$stub: adc.read 999
```

These answers travel inside the program, so a sensor needs to know nothing about functions newer than
its own firmware. On a board without an ADC, the pump controller in
[`examples/pump.bas`](examples/pump.bas) reads its battery as 0, takes it for empty, leaves the pump off and
goes on reporting.

Calculations follow the same rule. Dividing by zero gives 0, reading outside an array gives 0 too, and
the program goes on. [All of these cases](doc/bytecode.md#the-machine) are listed with the bytecode.

## The language

It is a part of QuickBASIC, the Microsoft dialect that became the de-facto standard and came with MS-DOS
as QBasic. **[The language](doc/language.md)** describes all of it, for people who know no BASIC as well.

| candidate | line numbers | for this project |
|---|---|---|
| Minimal BASIC, [ECMA-55](https://ecma-international.org/publications-and-standards/standards/ecma-55/), 1978 | on every line | too small: names of a letter and a digit, no blocks |
| Full BASIC, [ECMA-116](https://ecma-international.org/publications-and-standards/standards/ecma-116/), 1986 | on every line | too large, and hardly anybody used it |
| **QuickBASIC and QBasic** | optional | blocks, procedures, long names |

**Nothing in it is new.** Even the instructions to the translator are comments that begin with `$`, as
QuickBASIC's own `'$include:` is, and `'$stub:` is the only one added. So every program for a sensor is
also a program for [FreeBASIC](https://www.freebasic.net/), which is alive and compiles this language with
`-lang qb`. That makes FreeBASIC the reference: what a program prints there must be what it prints here.

FreeBASIC itself cannot become the translator. It is written in its own language, has 140,000 lines,
and is under the GPL. So the translator, with its own lexer and parser, is written from scratch in
Rust under this repository's MIT licence. No code or test program of FreeBASIC goes into it.

## Modules

A device function has the name of its module in front: `adc.read(2)`, `pin.write 4, 1`,
`radio.send "moisture", m`. A module can belong to a family, as in `oled.ssd1306.flush`. QuickBASIC allows
dots in names, so this is still ordinary BASIC.

**[The firmware](doc/firmware.md)** is a core that runs every program without any module, and the modules its
board needs, chosen when it is built. One name can stand for different modules: `print` goes to a
serial line in one firmware and to a display in another, and the program stays the same.

BASIC code is shared the way QuickBASIC does it, with `'$include: 'filters.bas'` at the top of the
program.

## What can change later, and what cannot

The language can change at any time, or get a second one beside it, because it exists only in the
translator on the PC. A better translator also helps sensors that are already deployed: their next
program becomes smaller or faster.

**[The bytecode](doc/bytecode.md) and the numbers of the device functions cannot change,** because the
interpreter in a deployed sensor stays the same for years. They have to be settled before the first sensor
goes out. After that, anything new arrives as a device function, and an older sensor answers it with its
stub.

## What it costs

The sizes come from real builds, and the speed was measured on the chips, with [four benchmarks](benchmarks/README.md).
There are also the results of other languages, and of every single program.

**Flash**, in bytes, for the interpreter without device functions:

| | CH32V003 | CH32V002, CH32V006 | CH32X035, ESP32-C6 | Cortex-M0 | Cortex-M3 |
|---|---|---|---|---|---|
| small build | 2,030 | 2,002 | 1,884 | 2,016 | 1,750 |
| fast build | 2,674 | 2,642 | 2,486 | 2,566 | 2,162 |

Checking a program file before it starts takes 70 to 140 bytes more, and printing numbers 114 to 320. A whole
firmware for a CH32 chip has [about 2.6 KB, and 4.2 to 4.4 KB with its modules](doc/firmware.md#the-modules).

A line of BASIC takes about [3.5 bytes, and 7 in native code](benchmarks/README.md#how-dense-the-bytecode-is). So BASIC
saves flash only from about 650 lines on. A shorter program costs flash, and what it buys is the update by radio.

**RAM:** 60 bytes for the interpreter, up to 100 for its stack, and 4 for every number the program keeps.
The plant sensor needs 20.

**Speed**, in thousands of instructions a second:

| chip | clock | small build | fast build |
|---|---|---|---|
| CH32V003 | 8 MHz | 37 to 39 | 58 to 62 |
| CH32V003 | 48 MHz | 169 to 181 | 259 to 281 |
| CH32V002 | 8 MHz | 37 to 39 | 57 to 62 |
| CH32V002 | 48 MHz | 125 to 134 | 177 to 192 |
| CH32V006 | 8 MHz | 37 to 40 | 58 to 62 |
| CH32V006 | 48 MHz | 123 to 132 | 180 to 196 |
| CH32X035 | 8 MHz | 48 to 52 | 73 to 79 |
| CH32X035 | 48 MHz | 97 to 105 | 146 to 155 |
| ESP32-C6 | 10 MHz | | 96 to 104 |
| ESP32-C6 | 40 MHz | | 388 to 417 |
| ESP32-C6 | 160 MHz | | 1,514 to 1,630 |

At 48 MHz the CH32 chips [wait for their flash](benchmarks/README.md#on-each-chip), so six times the clock gives only
2.0 to 4.7 times the speed. Native code is much faster: 24 to 156 times in the four benchmarks, compared with the fast
build. A sensor that sleeps most of its life does not notice: the plant sensor runs 56 instructions an hour, about one
and a half milliseconds on a CH32V002 at 8 MHz.

## What is where

| folder | content |
|---|---|
| `crates/machine` | what runs on a sensor: the instructions, the program file, the interpreter |
| `crates/modules` | what the device modules of all chips have in common |
| `crates/translator` | BASIC to bytecode |
| `crates/emulator` | the command `mote` |
| `ports/ch32` | the firmware for CH32 chips |
| `ports/esp32c6` | the firmware for the ESP32-C6 |
| `doc` | [the language](doc/language.md), [the files](doc/files.md), [the firmware](doc/firmware.md), [pins and wires](doc/pinmap.md) and [the bytecode](doc/bytecode.md) |
| `examples` | [programs for sensors](examples/README.md), and what they are as bytecode |
| `benchmarks` | programs to compare the speed and the size with other languages, [the results](benchmarks/README.md), and the bytecode |
| `tests` | programs that try every part of the language, what each has to print, and what the translator refuses |
| `freebasic` | the device functions for FreeBASIC on a PC |
| `tools` | [the command `mote`](#the-command-mote) for Linux, and what builds it, writes the bytecode of the examples, compares with FreeBASIC and draws the wires |

`cargo test` checks the crates, and compares these pages, the stored bytecode and `tools/linux64/mote` with them. After a
change of the translator it asks for `tools/build_linux64.sh` and `tools/write_bytecode.sh`, and then git shows what has
become of every example.
`tools/compare_with_freebasic.sh` runs all examples and tests with FreeBASIC, which wrote the expected
output.

## Where the idea comes from

- **[Maté: A Tiny Virtual Machine for Sensor Networks](https://www.cs.ubc.ca/~krasic/cpsc538a/papers/mate.pdf)**,
  Philip Levis and David Culler, 2002. Programs travel in capsules of up to 24 one-byte instructions,
  each small enough for one radio packet. A capsule carries a version number, and sensors pass a newer
  one on to their neighbours. An instruction that a sensor does not know does nothing. All of it
  fits into 16 KB of flash and 1 KB of RAM, the class of a CH32V003.
- **[Evaluating a BASIC Approach to Sensor Network Node Programming](https://users.cs.northwestern.edu/~pdinda/Papers/sensys09.pdf)**,
  J. Scott Miller, Peter A. Dinda and Robert P. Dick, 2009. About half of the people who had never
  programmed before solved simple sensor tasks in BASIC, and at most 17 % in an event-driven script
  language. Measuring and sending once a second took 1.5 % more power than the same program in C.
  This project takes over what they learned: loops instead of events, names instead of numbers for
  sensors, and `sleep` as a word of its own.
- **[uBASIC](https://github.com/adamdunkels/ubasic)**, Adam Dunkels, 2006: the interpreter that study was
  built on.

What is different here: the language, programs of several hundred bytes in flash instead of a few
24-byte capsules, and a fixed boot program that loads a new main when the old one fails.

## To do

What is missing for a sensor in the garden:

- **The radio.** A module for the HC-11 and its relatives, which sends the reports and receives
  [the file `change`](doc/files.md#an-update). Anyone nearby can transmit on these bands, so boot must accept only programs
  made with the right key.
- **The watchdog,** for a main that hangs.
- **A loop with a fixed period.** The 2009 study had to add one, because people placed their pauses wrongly.
- **Modules for `screen` and `tone`.** The language has them, and so far only the PC does.

What may come later:

- **Numbers with a fraction.** QuickBASIC has two kinds, `single` and `double`, and a variable is a `single` there
  unless the program says something else. Here [every number is whole](doc/language.md#numbers-and-names). A `single` has
  32 bits, so it fits into the memory of a variable as it is. None of these chips can calculate with it by itself: that
  takes about 2.6 KB of flash, and printing, `sqr` and `sin` come on top. So it should be a module like any other. `+` for
  such numbers is a device function then, only the firmware that needs it has it, and the bytecode stays as it is.
- **The processor's speed and its rest** in the hands of the program: a module `cpu`, with `cpu.speed` and `cpu.standby`.
- **Passing programs on**, from sensor to sensor as Maté does, or between several small processors on an I²C bus.
- **A console** on the larger chips, with the translator on the device itself.
