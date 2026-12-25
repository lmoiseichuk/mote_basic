# The firmware

The native part of a sensor: a core that runs the BASIC program, and modules for what the hardware can do.
So far there is one for the CH32V002, in [`ports/ch32`](../ports/ch32).

## The core

The core finds the BASIC program in the flash, checks it and runs it. It is a complete firmware without any
module: every program runs on it, also one that needs an ADC, a radio and a display. All of these then give
the program's own answers, as [a program always runs](../README.md#a-program-always-runs).

A module is anything that answers device functions, such as `adc.read`. The core knows none of them by name.
It asks one module after the other, and the first that knows the function gives the answer. If none does, the
program gets its stub.

So a module can be added, replaced or left out, and neither the core nor any program has to change.

## The modules

| feature | in BASIC | bytes | what it does on a CH32V002 |
|---|---|---|---|
| `adc` | `adc.read` | 192 | channels 0 to 7 are PA2, PA1, PC4, PD2, PD3, PD5, PD6 and PD4, and channel 8 is a fixed voltage of 1.2 V |
| `dac` | `dac.write` | 198 | channel 0 is PA2, switched about 2,000 times a second. It stands still in deep sleep |
| `pin` | `pin.read`, `pin.write` | 454 | all pins except PD1, the probe's wire. A pin that is read gets a weak resistor to the supply |
| `print_memory` | `print` | 374 | keeps the newest 512 letters in the RAM, where the probe reads them |
| `print_serial` | `print` | 472 | PD6 sends with 115,200 baud, 8 data bits, no parity, 1 stop bit |
| `time` | `sleep`, `time.pause` | 522 | sleeps in standby, where only the slow clock runs. It is measured before every sleep |

The core has 2,520 bytes, and the bytes in the table are what each module adds to it.
[`sizes.sh`](../ports/ch32/sizes.sh) measures them.

**One name can have several modules.** `print_serial` and `print_memory` are both the module `print`, and a
firmware has one of them. A program does not know which.

The supply voltage in millivolts, from the fixed voltage inside the chip:

```basic
print 1200 * 4096 \ adc.read(8); "mV"
```

**`sleep` is as exact as the processor's clock,** for which the datasheet allows 2 %. On the chip that was
tried, it took 0.8 % too long.

## Building and writing it

The modules are chosen when the firmware is built. [wlink](https://github.com/ch32-rs/wlink) writes it with a
WCH-LinkE probe:

```
cd ports/ch32
cargo build --release --config chips/ch32v002.toml --features time,print_serial,adc
wlink --chip CH32V00X flash target/riscv32e-unknown-none-elf/release/mote_ch32
```

`--profile fast --features fast,...` builds an interpreter with about 1.5 times the speed. A firmware with all
modules but `print_memory` then has 4,956 bytes instead of 4,328.

The BASIC program is written separately, behind the firmware, and can be changed without it:

```
mote translate plant.bas plant.mote
wlink --chip CH32V00X flash --address 0x08002000 plant.mote
```

**In deep sleep the probe cannot reach the chip.** So with the module `time` the chip stays awake for a
second after each start. Switch the supply off and on again, and write at once. For the workbench there is the
feature `probe`: with it a part of the chip stays awake in deep sleep, and the probe always reaches it. That
takes far more current, so it is not for a battery.

If `wlink` waits for ever, open the probe's serial port with a terminal program, leave it open and try
again. Some versions of the probe's own firmware stop until somebody reads there.

The first 8 KB of the flash belong to the firmware and the other 8 KB to the program. In the RAM there is room for
704 numbers of the program. If a firmware takes too much of either, the build fails.

## On the workbench

`print_memory` needs no pin and no wire except the probe's own:

```
cargo build --release --config chips/ch32v002.toml --features time,print_memory,adc,probe
./read_print.sh
```

## A new module

1. **A file in `ports/ch32/src/modules`** with a type that is a `Device`: it answers its own functions and
   gives `None` to all others.
   [`adc.rs`](../ports/ch32/src/modules/adc.rs) is the shortest example.
2. **Its name** in `modules.rs` and under `[features]` in `Cargo.toml`.
3. **Its line in [`board.rs`](../ports/ch32/src/board.rs),** where the modules are put together.

Another form of a module that exists needs only the first two. `print` on a display would be a file
`print_oled.rs` with an `Output`, and `board.rs` stays as it is.

If the function itself is new, it also needs its numbers, in
[`function.rs`](../crates/machine/src/function.rs), and a row in the tables of
[the bytecode](bytecode.md#the-device-functions) and [the language](language.md#the-hardware). `cargo test`
finds it if one is missing. **The numbers stay for ever** once a sensor is out.

What a module has to keep to:

- **It takes no current at rest.** What it switches on, it switches off again before it answers.
- **It never waits without an end.** `clock::wait_for` gives up after 10 milliseconds.
- **It gives `None` for what is not there,** such as a channel that the chip does not have. The program then
  gets its stub.

Whatever does not touch the hardware belongs into `crates/modules`, where `cargo test` checks it on the PC.
