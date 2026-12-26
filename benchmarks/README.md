# Benchmarks

[wren-rs](https://github.com/lmoiseichuk/wren-rs/tree/main/benchmarks) is measured with four small programs that fit
into a chip with 512 KB of RAM. Here they are in BASIC with the same constants, so mote_basic can be compared with
wren-rs, and also with [Wren](https://wren.io) in C and with [MicroPython](https://micropython.org), which were measured
with the same programs.

| program | what it does | instructions |
|---|---|---|
| [`fib`](fib.bas) | calculates the 24th Fibonacci number in the slowest way, five times | 7,502,462 |
| [`list_build`](list_build.bas) | fills a list with 10,000 numbers and adds them up | 120,013 |
| [`method_call`](method_call.bas) | calls small functions, 130,000 times | 840,029 |
| [`binary_trees`](binary_trees.bas) | builds 1,346 trees and walks through them | 4,791,504 |

Wren is under the MIT licence, and so are these programs: each one names
[the original](https://github.com/wren-lang/wren/tree/main/test/benchmark) and its authors.

The programs print a line before and after their work, and the PC that receives these lines takes the time. The short
ones run many times in a row. `fib` was timed for one of its five equal rounds, except on the ESP32-C6 at 160 MHz.

## Against other languages

Seconds on the ESP32-C6 at 160 MHz. The columns of the others are
[wren-rs's results](https://github.com/lmoiseichuk/wren-rs/blob/main/doc/wren/benchmarks-wren-rs.md).

| in seconds | mote_basic | wren-rs | Wren in C | MicroPython |
|---|---|---|---|---|
| `fib` | 4.67 | 3.58 | 3.25 | 7.11 |
| `list_build` | 0.079 | 0.163 | 0.130 | 0.154 |
| `method_call` | 0.55 | 0.62 | 0.35 | 1.75 |
| `binary_trees` | 2.94 | 2.41 | 2.16 | 4.73 |
| flash for the whole firmware, in bytes | 83,168 | 399,648 | 301,888 | 1,902,128 |

mote_basic is 1.5 to 3.2 times as fast as MicroPython. Wren in C is faster still, by up to 1.6 times, except with the
list. wren-rs is faster with `fib` and `binary_trees`, by up to 1.3 times. Two things have to be known about these
numbers:

- **The languages do not do the same work.** A number in Wren can have a fraction, and this chip has to calculate
  with such numbers in software. BASIC here has only whole numbers. In exchange it has no objects: nobody looks for the
  method that belongs to an object, and nobody collects what is not needed any more.
- **The interpreters are not of the same size.** That of mote_basic takes about 2 KB of flash and 60 bytes of RAM,
  because it also has to run on a CH32V003. wren-rs needs 23 KB of RAM before a program begins. The firmware of
  MicroPython has much in it that these programs do not need, such as the network.

## On each chip

Seconds with the firmware built for speed, which is the only one for the ESP32-C6. The small one for the CH32 chips
takes 1.4 to 1.6 times as long.

| in seconds | CH32V003, 8 MHz | 48 MHz | CH32V002, 8 MHz | 48 MHz | CH32V006, 8 MHz | 48 MHz | CH32X035, 8 MHz | 48 MHz | ESP32-C6, 10 MHz | 40 MHz | 160 MHz |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `fib` | 123 | 27.0 | 124 | 39.1 | 123 | 38.8 | 96.0 | 48.6 | 73.1 | 18.4 | 4.67 |
| `list_build` | 2.02 | 0.45 | 2.04 | 0.66 | 2.02 | 0.65 | 1.57 | 0.80 | 1.25 | 0.31 | 0.079 |
| `method_call` | 14.6 | 3.24 | 14.8 | 4.75 | 14.6 | 4.67 | 11.6 | 5.76 | 8.70 | 2.16 | 0.55 |
| `binary_trees`, `max.depth` 4 | 0.84 | 0.19 | 0.84 | 0.27 | 0.83 | 0.27 | 0.66 | 0.33 | 0.50 | 0.12 | 0.032 |
| `binary_trees`, the largest that fit | | | 1.69 | 0.54 | 12.9 | 4.12 | 30.5 | 15.4 | 46.0 | 11.5 | 2.94 |

- **With the same clock the chips are close together:** an instruction takes about 100 clock cycles on the CH32X035 and
  the ESP32-C6, and about 135 on the other three.
- **At 48 MHz a CH32 chip waits for its flash,** as the next table shows. At 8 MHz none of them has to wait.
- **The firmware runs a CH32 chip at 8 MHz.** 48 MHz was only tried for this table, and so were 10 and 40 MHz on the
  ESP32-C6.

| clock cycles that the chip waits for its flash | CH32V003 | CH32V002, CH32V006 | CH32X035 |
|---|---|---|---|
| none | up to 24 MHz | up to 15 MHz | up to 12 MHz |
| 1 | up to 48 MHz | up to 24 MHz | up to 24 MHz |
| 2 | | up to 48 MHz | |
| 3 | | | up to 48 MHz |
| how much faster BASIC is at 48 MHz than at 8 MHz | 4.5 times | 3.1 times | 2.0 times |

The cycles are from the manuals, and the last line is measured. In the register of the CH32X035 the three cycles have
the number 2, the same as the two cycles of the CH32V002 and the CH32V006.

A chip with less memory needs other constants in two of the programs. A smaller list is filled more often, so the work
stays the same. Smaller trees are less work.

| constant | program | CH32V003 | CH32V002 | CH32V006 | CH32X035 | ESP32-C6 |
|---|---|---|---|---|---|---|
| `size` | `list_build` | 250 | 500 | 1000 | 2000 | 10000 |
| `max.depth` | `binary_trees` | 4 | 5 | 7 | 8 | 9 |
| `nodes` | `binary_trees` | 63 | 127 | 511 | 1023 | 2047 |

## How dense the bytecode is

Bytes of the four programs and of the [examples](../examples/README.md). The native code is C, built with GCC for small code.
The functions that a program calls are not counted, on either side, and that includes the compiler's own for
multiplying and dividing: a firmware has them once. [`native/sizes.sh`](native/sizes.sh) measures all this and writes
the table. The bytecode itself is in the folder [`bytecode`](bytecode) beside the programs, with a listing that says what every
byte does.

| in bytes | lines | as text | bytecode | native, CH32V003 | CH32V002, CH32V006 | CH32X035, ESP32-C6 |
|---|---|---|---|---|---|---|
| `fib` | 7 | 154 | 41 | 80 | 90 | 94 |
| `list_build` | 12 | 226 | 45 | 62 | 62 | 62 |
| `method_call` | 37 | 908 | 105 | 200 | 200 | 200 |
| `binary_trees` | 45 | 1,220 | 265 | 505 | 501 | 513 |
| `alarm` | 83 | 1,835 | 182 | 312 | 312 | 304 |
| `button` | 84 | 1,873 | 208 | 474 | 478 | 474 |
| `calibrate` | 48 | 1,276 | 282 | 579 | 575 | 583 |
| `chart` | 29 | 679 | 142 | 320 | 320 | 260 |
| `game` | 52 | 1,157 | 207 | 382 | 378 | 334 |
| `garden_light` | 57 | 1,270 | 177 | 294 | 294 | 290 |
| `greenhouse` | 62 | 1,728 | 256 | 525 | 517 | 477 |
| `irrigation` | 62 | 1,662 | 213 | 456 | 448 | 404 |
| `meter` | 17 | 378 | 71 | 113 | 113 | 113 |
| `plant` | 12 | 229 | 34 | 56 | 56 | 54 |
| `pump` | 44 | 1,026 | 99 | 210 | 206 | 194 |
| `rain` | 48 | 977 | 122 | 272 | 270 | 240 |
| `solar` | 53 | 1,359 | 189 | 400 | 394 | 376 |
| `tank` | 65 | 1,572 | 195 | 380 | 376 | 360 |
| `thermostat` | 52 | 1,283 | 181 | 324 | 304 | 280 |
| all | 869 | 20,812 | 3,014 | 5,944 | 5,894 | 5,612 |
| times the bytecode | | | | 1.97 | 1.96 | 1.86 |

- **A line of BASIC takes about 3.5 bytes on average.** That is less than a sixth of its text, and what the radio has to carry.
- **Native code takes more, except for `list_build`:** a loop over an array is as small in native code, and the bytecode
  also has a header and a checksum. In a program as short as this one they are more than a quarter of the bytes.
- **Wren's bytecode takes 6 to 14 times as much:** 589 bytes for `fib`, 509 for `list_build`, 1,497 for `method_call`
  and 1,673 for `binary_trees`. It also has the names of the methods and variables in it.
