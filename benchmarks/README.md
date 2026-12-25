# Benchmarks

[wren-rs](https://github.com/lmoiseichuk/wren-rs/tree/main/benchmarks) is measured with four small programs that fit
into a chip with 512 KB of RAM. Here they are in BASIC with the same constants, so mote_basic can be compared with
wren-rs, and also with [Wren](https://wren.io) in C and with [MicroPython](https://micropython.org), which were measured
with the same programs.

| program | what it does | instructions |
|---|---|---|
| [`fib`](fib.bas) | calculates the 24th Fibonacci number in the slowest way, five times | 9,378,072 |
| [`list_build`](list_build.bas) | fills a list with 10,000 numbers and adds them up | 120,017 |
| [`method_call`](method_call.bas) | calls small functions, 130,000 times | 1,250,037 |
| [`binary_trees`](binary_trees.bas) | builds 1,346 trees and walks through them | 4,941,543 |

The programs print a line before and after their work, and the PC that receives these lines takes the time. The short
ones run many times in a row. `fib` was timed for one of its five equal rounds, except on the ESP32-C6 at 160 MHz.

## Against other languages

Seconds on the ESP32-C6 at 160 MHz. The columns of the others are
[wren-rs's results](https://github.com/lmoiseichuk/wren-rs/blob/main/doc/wren/benchmarks-wren-rs.md).

| in seconds | mote_basic | wren-rs | Wren in C | MicroPython |
|---|---|---|---|---|
| `fib` | 5.49 | 3.58 | 3.25 | 7.11 |
| `list_build` | 0.072 | 0.163 | 0.130 | 0.154 |
| `method_call` | 0.76 | 0.62 | 0.35 | 1.75 |
| `binary_trees` | 2.92 | 2.41 | 2.16 | 4.73 |
| flash for the whole firmware, in bytes | 89,136 | 399,648 | 301,888 | 1,902,128 |

mote_basic is 1.3 to 2.3 times as fast as MicroPython. Both Wrens are faster, by up to 2.2 times, except with the list.
Two things have to be known about these numbers:

- **The languages do not do the same work.** A number in Wren can have a fraction, and this chip has to calculate
  with such numbers in software. BASIC here has only whole numbers. In exchange it has no objects: nobody looks for the
  method that belongs to an object, and nobody collects what is not needed any more.
- **The interpreters are not of the same size.** That of mote_basic takes about 2 KB of flash and 48 bytes of RAM,
  because it also has to run on a CH32V003. wren-rs needs 23 KB of RAM before a program begins. The firmware of
  MicroPython has much in it that these programs do not need, such as the network.

## On the four chips

Seconds with the firmware built for speed, which is the only one for the ESP32-C6. The small one for the CH32 chips
takes 1.4 to 1.6 times as long.

| in seconds | CH32V003, 8 MHz | 48 MHz | CH32V002, 8 MHz | 48 MHz | CH32X035, 8 MHz | 48 MHz | ESP32-C6, 10 MHz | 40 MHz | 160 MHz |
|---|---|---|---|---|---|---|---|---|---|
| `fib` | 137 | 29.3 | 137 | 41.3 | 111 | 52.6 | 90.2 | 21.9 | 5.49 |
| `list_build` | 1.83 | 0.40 | 1.82 | 0.56 | 1.46 | 0.71 | 1.19 | 0.29 | 0.072 |
| `method_call` | 19.2 | 4.08 | 19.0 | 5.76 | 15.4 | 7.37 | 12.5 | 3.06 | 0.76 |
| `binary_trees`, `max.depth` 4 | 0.80 | 0.17 | 0.78 | 0.24 | 0.63 | 0.30 | 0.52 | 0.13 | 0.032 |
| `binary_trees`, the largest that fit | | | 1.57 | 0.48 | 29.1 | 14.0 | 48.0 | 11.7 | 2.92 |

- **With the same clock the chips are close together:** an instruction takes about 95 clock cycles on the CH32X035 and
  the ESP32-C6, and about 120 on the two small ones.
- **At 48 MHz a CH32 chip waits for its flash,** the CH32V003 one cycle at a time and the others two. So the CH32V003 is
  4.7 times as fast as at 8 MHz, the CH32V002 3.3 times, and the CH32X035 only 2.1 times.
- **The firmware runs a CH32 chip at 8 MHz.** 48 MHz was only tried for this table, and so were 10 and 40 MHz on the
  ESP32-C6.

A chip with less memory needs other constants in two of the programs. A smaller list is filled more often, so the work
stays the same. Smaller trees are less work.

| constant | program | CH32V003 | CH32V002 | CH32X035 | ESP32-C6 |
|---|---|---|---|---|---|
| `size` | `list_build` | 250 | 500 | 2000 | 10000 |
| `max.depth` | `binary_trees` | 4 | 5 | 8 | 9 |
| `nodes` | `binary_trees` | 63 | 127 | 1023 | 2047 |

## How dense the bytecode is

Bytes of the four programs and of the [examples](../examples). The native code is C, built with GCC for small code.
The functions that a program calls are not counted, on either side, and that includes the compiler's own for
multiplying and dividing: a firmware has them once. [`native/sizes.sh`](native/sizes.sh) measures all this and writes
the table.

| in bytes | lines | as text | bytecode | native, CH32V003 | CH32V002 | CH32X035, ESP32-C6 |
|---|---|---|---|---|---|---|
| `fib` | 7 | 154 | 58 | 80 | 90 | 94 |
| `list_build` | 8 | 222 | 66 | 62 | 62 | 62 |
| `method_call` | 35 | 905 | 169 | 200 | 200 | 200 |
| `binary_trees` | 39 | 1,213 | 317 | 505 | 501 | 513 |
| `alarm` | 66 | 1,671 | 250 | 380 | 380 | 372 |
| `button` | 69 | 1,596 | 284 | 498 | 502 | 498 |
| `calibrate` | 45 | 1,234 | 351 | 619 | 615 | 623 |
| `chart` | 22 | 609 | 161 | 320 | 320 | 260 |
| `game` | 31 | 1,099 | 232 | 382 | 378 | 334 |
| `garden_light` | 40 | 1,140 | 224 | 318 | 318 | 314 |
| `greenhouse` | 55 | 1,633 | 330 | 558 | 546 | 510 |
| `irrigation` | 54 | 1,593 | 290 | 528 | 520 | 480 |
| `plant` | 11 | 220 | 62 | 84 | 84 | 88 |
| `pump` | 36 | 988 | 153 | 249 | 245 | 233 |
| `rain` | 44 | 937 | 180 | 338 | 338 | 306 |
| `solar` | 46 | 1,286 | 273 | 513 | 505 | 485 |
| `tank` | 57 | 1,468 | 262 | 412 | 408 | 388 |
| `thermostat` | 46 | 1,201 | 245 | 372 | 352 | 332 |
| all | 711 | 19,169 | 3,907 | 6,418 | 6,364 | 6,092 |
| times the bytecode | | | | 1.64 | 1.63 | 1.56 |

- **A line of BASIC takes 5 to 6 bytes on average.** That is a fifth of its text, and what the radio has to carry.
- **Native code takes more, except for `list_build`:** a loop over an array is as small in native code, and the bytecode
  also has a header, its tables and a checksum. In a program as short as this one they are a third of the bytes.
- **Wren's bytecode takes 5 to 10 times as much:** 589 bytes for `fib`, 509 for `list_build`, 1,497 for `method_call`
  and 1,673 for `binary_trees`. It also has the names of the methods and variables in it.
