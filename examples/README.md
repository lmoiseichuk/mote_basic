# The examples

Programs for sensors and other small devices, from the garden and the workshop. Each one tells in its first lines what
it does, and how to try it on a PC with [the command `mote`](../README.md#the-command-mote). `cargo test` runs all these
commands.

| program | what it is | what it shows |
|---|---|---|
| [`plant.bas`](plant.bas) | a plant sensor | the beginning: measure, report, sleep |
| [`plant_with_numbers.bas`](plant_with_numbers.bas) | the same in the old style | line numbers and `goto` |
| [`pump.bas`](pump.bas) | a pump controller | limits and pauses, and what to do with an empty battery |
| [`irrigation.bas`](irrigation.bas) | four beds and one pump | arrays, limits, and finding a broken hose |
| [`greenhouse.bas`](greenhouse.bas) | a heater, a fan and a mist valve | a proportional and integral controller |
| [`thermostat.bas`](thermostat.bas) | a thermostat | a table for an NTC resistor in `data`, and a broken sensor |
| [`tank.bas`](tank.bas) | the litres in a tank | sorting, and a table with straight lines between its points |
| [`rain.bas`](rain.bas) | a rain gauge | counting pulses, and a ring of 24 hours |
| [`meter.bas`](meter.bas) | a water meter | a number that survives an empty battery |
| [`solar.bas`](solar.bas) | a monitor for a solar system | switching with hysteresis, and sums over a day |
| [`garden_light.bas`](garden_light.bas) | a light with a motion sensor | dusk, dawn and dimming |
| [`alarm.bas`](alarm.bas) | an alarm for a shed | a program that moves between states |
| [`button.bas`](button.bas) | a lamp and a timer | short, long and double presses of one button |
| [`calibrate.bas`](calibrate.bas) | a test of the ADC | a table with average and standard deviation |
| [`chart.bas`](chart.bas) | a thermometer with a chart | drawing, only on the PC so far |
| [`game.bas`](game.bas) | a ball and a paddle | movement, only on the PC so far |
| [`boot.bas`](boot.bas) | what starts main | [files and updates over the air](../doc/files.md#an-update) |

[`names.txt`](names.txt) is [the list of names](../doc/language.md#names-on-the-radio) that all of them use on the
radio.

## As bytecode

The folder [`bytecode`](bytecode) has each program as the file for a sensor (`.mote`), and as a listing (`.txt`) with a
comment behind every byte. They are what the translator makes today. When it changes, `tools/write_bytecode.sh` writes them
anew, and git shows which programs became shorter or longer, and where.

How large they are, and how large the same programs are in C, is on the page about
[the benchmarks](../benchmarks/README.md#how-dense-the-bytecode-is).
