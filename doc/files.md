# The files

A sensor keeps its programs and the numbers that it saves in files. This is a very small file system: one flat list, a few
names, no folders. Every file lies in the flash as it is and in one piece, so a program runs where it lies.

What a program can do with files stands with [the language](language.md#files).

## Boot, main and the others

When the chip starts, the firmware looks for a good program with the name `boot`, and runs it. If there is none, it looks
for `main`. When a program ends that another one has started with `run`, this begins again.

- **With boot,** main can be replaced over the air. [`examples/boot.bas`](../examples/boot.bas) puts a new main in the
  place of the old one, and stops starting it after three attempts without a sign that it works.
- **Without boot,** main starts at once. That is for a device that nobody wants to update, where BASIC is there only
  because it is small.

No name is protected: a program can also replace boot. Only a program that runs stays where it is. But a boot that is
a good program and does the wrong thing can be repaired only by cable.

**Without files:** a device that nobody updates and that saves nothing needs no list at all. Its
[firmware](firmware.md#the-modules) is built without the module `files` and has one program right behind it. The firmware
asks for boot and main in the same way there, but the answer is always this one place, so the question takes no flash.
`run` and the functions for files give 0, like [everything that a sensor does not have](../README.md#a-program-always-runs).

## The first flash

Once, a sensor needs a cable. `mote image` puts everything into one file for it: the firmware, the list and the files.

```
$ tools/linux64/mote image mote_ch32 sensor.bin --chip ch32v003 boot=examples/boot.bas main=examples/meter.bas data=15
ch32v003: 146 pages of 64 bytes
file      first page  pages  bytes used
(list)             0      2           0  the superblock and its backup
boot               2      2          84  program 381ecf5b
main               4      2          71  program bf54a99b
data               6      1           0  empty
(free)                  139
sensor.bin: 7424 bytes for the beginning of the flash, the files begin at 0x1b80
```

This is the same for every chip, and the firmware does not have to be built again for another main.

**On a CH32 the files begin with the next page behind the firmware,** wherever that ends. So a module that is left out is
room for programs. It also means that another firmware may move the files: then `sensor.bin` is made and written again,
and the numbers that the sensor has saved are gone.

| kind of chip | the firmware for `mote image` | how `sensor.bin` gets into the flash |
|---|---|---|
| CH32 | the file that `cargo build` makes | `wlink flash --address 0x08000000 sensor.bin` |
| ESP32-C6 | the `firmware.bin` that `espflash` makes of it | `esptool --chip esp32c6 write-flash 0x0 sensor.bin` |

[The firmware page](firmware.md#building-and-writing-it) has the commands for both kinds.

`main=meter.bas:1024` allocates 1,024 bytes, so that a longer main finds room later. For a firmware without files, the
name of the program alone is enough: `mote image mote_ch32 sensor.bin --chip ch32v003 plant.bas`.

`mote files` makes the same files without a firmware, and `mote run` runs them on the PC: boot, what it starts, and all
that is saved. With `--power 7` the power fails in the middle of the seventh step of the flash.

## In the flash

The first two pages are the list and its backup, called superblocks. A page is what a chip erases at once. A superblock
has at most 256 bytes, also in a larger page. All numbers have their lowest byte first.

| bytes | what |
|---|---|
| 1 | `f1`: `f` for files, and the version of this format |
| 1 | the size of a page, divided by 64 |
| 2 | the number of pages |
| 12 for each file | its entry |
| 4 | at the end of the page, or of the 256 bytes: the CRC-32 of everything in front of it |

An entry is

| bytes | what |
|---|---|
| 8 | the name, with zeros behind a shorter one |
| 1 | the first page |
| 1 | how many pages are allocated |
| 2 | how many bytes of them are used |

A free entry has only zeros. This is the superblock of the example above:

```
f1 01 92 00
62 6f 6f 74 00 00 00 00 02 02 54 00    boot
6d 61 69 6e 00 00 00 00 04 02 47 00    main
64 61 74 61 00 00 00 00 06 01 00 00    data
00 00 00 00 00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 00 31 c1 2e 42
```

## How many files

The option `--chip` tells `mote` for which chip it works. Everything else follows from that, and `mote chips` shows it:

```
$ tools/linux64/mote chips
chip      bytes for a program  bytes of flash  in a page  files at most
ch32v002                 2816           16384        256             20
ch32v003                 1280           16384         64              4
ch32x035                16384           63488        256             20
esp32c6                131072           65536       4096             14
```

- **The page decides about the files.** The list has to fit into one, as nothing smaller can be erased. The 64 bytes of a
  CH32V003 have places for 4 files, and 256 bytes have places for 20.
- **On the ESP32-C6 the pages run out first.** Every file takes at least one, and the files have only 64 KB of the 4 MB
  there. That makes 16 pages, and two of them are the list and its backup.
- **On the CH32 chips the firmware has a part of this flash,** and the files have the rest.
- **The memory is what `mote run plant.bas --chip ch32v003` gives to a program.** One that needs more does not start, just
  as on the sensor.

`mote files` and `mote run sensor.files` need no `--chip` for a file that exists: its list tells the size of a page.

**A flash of 4 to 16 MB could hold hundreds of files.** The firmware with all modules takes less than 100 KB of it, and
one page is long enough for a list of 340. Three things are in the way, all of them chosen because boot, main, a change
and some numbers are only four files:

| now | for a large flash |
|---|---|
| the firmware of the ESP32-C6 copies all files into the RAM at the start, and programs run there | they are read and run in the flash, as on the CH32 |
| the list has 256 bytes, also in a larger page | it has the whole page |
| an entry has one byte for the page and two for the length: enough for 1 MB, and for files of 64 KB | two bytes for each of the two page numbers and four for the length. That makes 16 bytes for an entry, and 255 files in a page of 4 KB |

The CH32 would keep the short entry, because with the long one a CH32V003 would have places for only 3 files. All of
this has to be settled before the first ESP32-C6 goes out as a sensor.

## One way to change anything

Whatever changes, a number or a whole program, it goes like this:

1. The new version of the file is written into free pages.
2. The backup is written: the list with the new version instead of the old one.
3. The superblock is written. The pages of the old version are free now.

So nothing is overwritten that is still needed, and one of the two lists is good at every moment. If the power fails, the
sensor has either the old version or the new one, and the next start puts the lists in order.

The tests let the power fail at every single step of some hundred changes, and also once more during the repair. And on
each of the three CH32 chips the supply was really cut 30 times while a program saved numbers without a pause. Every start
found all that was saved before.

This needs room for two versions of the largest file.

**It also costs flash life.** Every number that is saved erases both superblocks once, and the pages of its file. A number
that is there already costs nothing.

| | erased and written, by the manual | a number saved every hour | time for saving a number |
|---|---|---|---|
| CH32V003 | 10,000 times | 1.1 years | 22 ms |
| CH32V002 | 100,000 times at 70 °C, 300,000 times at 25 °C | 11 to 34 years | 29 ms |
| CH32X035 | 100,000 times at 70 °C, 300,000 times at 25 °C | 11 to 34 years | 27 ms |

The times were measured with a file of one page. In that time the chip is awake.

A page that has worn out keeps its old bytes or gets wrong ones. The check of the superblock finds both, and then nothing
is written any more: the sensor goes on with the files that it has.

## An update

A new program comes over the radio as the file `change`, and `file.update("main", "change")` makes the new main of it.
The file is either the whole program or only what is different, made by `mote change old.bas new.bas main.change`. A
change is a list of pieces to copy from the old program, to pass over, and to add. [Its format](../crates/modules/src/files/change.rs)
stands where the sensor reads it.

The checksum of the new program decides. If the change does not fit the old program, or was damaged on the way, the old
one stays and the change is deleted.
