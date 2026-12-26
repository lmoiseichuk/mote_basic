# The firmware

The native part of a sensor: a core that runs BASIC programs, and modules for what the hardware can do.
There is one firmware for each family of chips:

| folder | chips |
|---|---|
| [`ports/ch32`](../ports/ch32) | CH32V003, CH32V002, CH32V006 and CH32X035 |
| [`ports/esp32c6`](../ports/esp32c6) | ESP32-C6 |

## The core

The core finds the BASIC program in the flash, checks it and runs it. With the module `files` there are several, and
[boot and main](files.md#boot-main-and-the-others) are two of them. It is a complete firmware without any
module: every program runs on it, also one that needs an ADC, a radio and a display. All of these then give
the program's own answers, as [a program always runs](../README.md#a-program-always-runs).

A module is anything that answers device functions, such as `adc.read`. The core knows none of them by name.
It asks one module after the other, and the first that knows the function gives the answer. If none does, the
program gets its stub.

So a module can be added, replaced or left out, and neither the core nor any program has to change.

What each chip has for a program:

| for a program | CH32V003 | CH32V002 | CH32V006 | CH32X035 | ESP32-C6 |
|---|---|---|---|---|---|
| numbers in the RAM | 320 | 704 | 1,728 | 4,096 | 32,768 |
| flash in bytes | 16,384 | 16,384 | 63,488 | 63,488 | 3,670,016 of 4 MB |

On the CH32 chips the program, or all files, have what the firmware leaves of the flash. They begin with the next page
behind it. On the ESP32-C6 the first 512 KB are for the native part, and everything behind them is for programs and files,
up to the end of the flash. The programs run in the flash on every chip, and take no RAM for themselves.

## The modules

| feature | in BASIC | what it does |
|---|---|---|
| `adc` | `adc.read` | measures a voltage |
| `dac` | `dac.write` | makes a voltage: a pin goes on and off, 2,000 times a second on the CH32 chips and 19,500 times on the ESP32-C6. In deep sleep it stands still |
| `files` | `run`, `file.create`, `file.read` and others | keeps [programs and numbers in files](files.md), and changes them safely |
| `pin` | `pin.read`, `pin.write`, `pin.high`, `pin.low` | sets a pin, or reads it. A pin that is read gets a weak resistor to the supply |
| `print_memory` | `print` | on the CH32 chips: keeps the newest letters in the RAM, where the probe reads them |
| `print_serial` | `print` | on the CH32 chips: sends with 115,200 baud, 8 data bits, no parity, 1 stop bit |
| `print_usb` | `print` | on the ESP32-C6: a serial port for the computer at the USB cable |
| `time` | `sleep`, `time.pause` | sleeps as deeply as the chip can, and waits |

**[Pins and wires](pinmap.md)** says which pins they use on each chip.

**One name can have several modules.** `print_serial` and `print_memory` are both the module `print`, and a
firmware has one of them. A program does not know which.

The CH32 chips have little flash, so every byte counts there. This is what [`sizes.sh`](../ports/ch32/sizes.sh)
measures: the core, what a single module adds to it, and a firmware with all of them.

| bytes of flash | CH32V003 | CH32V002 | CH32V006 | CH32X035 |
|---|---|---|---|---|
| the core | 2,628 | 2,608 | 2,612 | 2,588 |
| `adc` | 316 | 228 | 228 | 236 |
| `dac` | 176 | 192 | 192 | 176 |
| `files` | 2,608 | 2,620 | 2,620 | 2,580 |
| `pin` | 512 | 512 | 532 | 560 |
| `print_memory` | 440 | 424 | 424 | 404 |
| `print_serial` | 536 | 520 | 520 | 468 |
| `time` | 568 | 592 | 592 | 380 |
| all but `print_memory` | 6,980 | 6,916 | 6,940 | 6,680 |
| the same, built for speed | 8,144 | 8,092 | 8,124 | 7,816 |

Together the modules need less than each for itself, because they share some code. On the ESP32-C6 the core has
18 KB and a firmware with all modules 36 KB, nearly all of it for the chip itself. That is little there, with 4 MB of
flash.

**`adc.read` compares with the supply on the CH32 chips,** so 4095 is the supply voltage, whatever that is at the
moment. A fixed voltage of 1.2 volts inside the chip tells how much it is, in millivolts:

```basic
const inside = 8                ' the channel: 15 on the CH32X035
print 1200 * 4096 \ adc.read(inside); "mV"
```

On the ESP32-C6, 4095 stands for 3.3 volts, however high the supply is.

**`sleep` is as exact as the processor's clock.** That of the CH32 chips may be wrong by 2 %, as their datasheets say.
On the ones that were tried, 20 seconds took 19.8 on the CH32V003, 20.2 on the CH32V002, 20.1 on the CH32V006 and 19.9
on the CH32X035. The CH32X035 takes about half a milliamp in deep sleep, many times as much as the others, so it needs a
solar cell, a large battery or a cable. The ESP32-C6 cannot sleep without cutting its USB cable off. While a computer is
connected, `sleep` only waits there.

## Building and writing it

The modules are chosen when the firmware is built.

**For a CH32 chip** the build also gets a file with the chip's name. `mote image` puts the
firmware and the BASIC program into one file, and [wlink](https://github.com/ch32-rs/wlink) writes that with a WCH-LinkE
probe:

```
cd ports/ch32
cargo build --release --config chips/ch32v003.toml --features time,print_serial,adc
../../tools/linux64/mote image target/riscv32e-unknown-none-elf/release/mote_ch32 sensor.bin --chip ch32v003 ../../examples/plant.bas
wlink flash --address 0x08000000 sensor.bin
```

With the module `files` there are [boot, main and others](files.md#the-first-flash) instead of the one program.

The CH32X035 has another kind of processor, and its firmware is in `target/riscv32imc-unknown-none-elf`.
`--profile fast --features fast,...` builds an interpreter with about 1.5 times the speed.

**In deep sleep the probe cannot reach the chip.** So with the module `time` the chip stays awake for a
second after each start. Switch the supply off and on again, and write at once. For the workbench there is the
feature `probe`: with it a part of the chip stays awake in deep sleep, and the probe always reaches it. That
takes far more current, so it is not for a battery.

If `wlink` waits for ever, open the probe's serial port with a terminal program, leave it open and try
again. Some versions of the probe's own firmware stop until somebody reads there.

If a firmware leaves less than 1 KB of the flash for a program, or takes too much of the RAM, the build fails.

**For the ESP32-C6** [espflash](https://github.com/esp-rs/espflash) puts the firmware, its boot loader and the table of
the flash into one file, and [esptool](https://github.com/espressif/esptool) writes it over the USB cable:

```
cd ports/esp32c6
cargo build --release --features time,print_usb,adc
espflash save-image --chip esp32c6 --merge --skip-padding --flash-size 4mb target/riscv32imac-unknown-none-elf/release/mote_esp32c6 firmware.bin
../../tools/linux64/mote image firmware.bin sensor.bin --chip esp32c6 ../../examples/plant.bas
esptool --chip esp32c6 write-flash 0x0 sensor.bin
```

`--flash-size` is that of the board: `4mb`, `8mb` or `16mb`. espflash writes it in front of the boot loader, and there the
firmware and `mote image` find it. Nothing else is different, and the files get all of it.

## On the workbench

On the CH32 chips `print_memory` needs no pin and no wire except the probe's own:

```
cargo build --release --config chips/ch32v003.toml --features time,print_memory,adc,probe
./read_print.sh
```

## A new module

1. **A file in the folder `src/modules`** of the firmware, with a type that is a `Device`: it answers its own functions
   and gives `None` to all others. [`dac.rs`](../ports/ch32/src/modules/dac.rs) is a short example.
2. **Its name** in `modules.rs` and under `[features]` in `Cargo.toml`.
3. **Its line in `board.rs`,** where the modules are put together.

Another form of a module that exists needs only the first two. `print` on a display would be a file
`print_oled.rs` with an `Output`, and `board.rs` stays as it is.

If the function itself is new, it also needs its numbers, in
[`function.rs`](../crates/machine/src/function.rs), and a row in the tables of
[the bytecode](bytecode.md#the-device-functions) and [the language](language.md#the-hardware). `cargo test`
finds it if one is missing. **The numbers stay for ever** once a sensor is out.

What a module has to keep to:

- **It takes no current at rest.** What it switches on, it switches off again before it answers.
- **It never waits without an end.** After 10 milliseconds or so it gives up.
- **It gives `None` for what is not there,** such as a channel that the chip does not have. The program then
  gets its stub.

Whatever does not touch the hardware belongs into `crates/modules`, where `cargo test` checks it on the PC.

## A new chip

**Another CH32** needs two files and its name in three more. The modules stay as they are, and if something is missing the
compiler says what:

1. **`chips/<name>.toml`** says what kind of processor it is.
2. **`src/chips/<name>.rs`** says what the chip has, and where. [`ch32v002.rs`](../ports/ch32/src/chips/ch32v002.rs)
   explains the names in it. What several chips have in common stands in a file beside them, as
   [`ch32v002_v006.rs`](../ports/ch32/src/chips/ch32v002_v006.rs) does.
3. **`Cargo.toml` and `main.rs`** get the chip's name where the others stand.
4. **[`flash.rs`](../crates/emulator/src/flash.rs)** of the PC's command gets a line with its flash, its pages and its memory.
   That is what `--chip` chooses.

**A chip of another family** gets a folder of its own, with a `main` that finds the program and runs it, and with its
own modules. [`ports/esp32c6`](../ports/esp32c6) is such a one. The interpreter in `crates/machine` is the same
everywhere, and so is the program file.
