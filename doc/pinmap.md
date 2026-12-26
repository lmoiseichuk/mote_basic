# Pins and wires

This page holds the pins that the modules use on each chip, and every wire for trying them on the workbench. Each
board stands alone: no wire goes from one to another. The wires are ordinary jumper wires, and they go by the names
that are printed on the boards. The drawings are made from the tables: change a table, then run
[`tools/wiring.py`](../tools/wiring.py).

![Every board with its wires](wiring.svg)

*The boards from above, each with its own probe or cable.*

Colours: red for the supply, black for ground, blue for the probe's data, yellow for its clock, purple for `print`,
orange for what `dac` sends, green for what `adc` reads, grey for a USB cable.

## The parts

| part | what it is |
|---|---|
| V003 | WeAct board with a CH32V003F4U6 |
| V002 | CH32V002J4M6, a chip with 8 pins, on an adapter |
| V006 | WeAct board with a CH32V006F8U6 |
| X035 | WeAct board with a CH32X035F8U6 |
| C6 | SuperMini board with an ESP32-C6FH4 |
| PROBE | WCH-LinkE, which programs the CH32 chips. It also feeds them, and is a serial port for the computer |
| PC | a computer with a USB cable |
| R1 | resistor of 10 kilohms |
| C1 | capacitor of 1 to 10 microfarads. The longer wire of an electrolytic one is plus |

## The pins of the modules

| in BASIC | CH32V003 | CH32V002 | CH32V006 | CH32X035 | ESP32-C6 |
|---|---|---|---|---|---|
| `adc.read` | 0 to 7: A2, A1, C4, D2, D3, D5, D6, D4 | 0 to 7: A2, A1, C4, D2, D3, D5, D6, D4 | 0 to 7: A2, A1, C4, D2, D3, D5, D6, D4 | 0 to 7: A0 to A7. 8, 9: B0, B1. 10 to 13: C0 to C3 | 0 to 6: the pins 0 to 6 |
| `adc.read` of 1.2 volts inside the chip | 8 | 8 | 8 | 15 | |
| `dac.write 0, value` | C4 | A2 | A2 | A2 | 2 |
| `pin.read`, `pin.write` | all but D1, the probe's wire | all but D1, the probe's wire | all but D1, the probe's wire | all but C18 and C19, the probe's wires | 0 to 11 and 14 to 23. 12 and 13 are the USB cable |
| `print` | D6 | D6 | D6 | B0 | the USB cable |

C4 is short for PC4, the pin that BASIC calls `&hC4`. On the ESP32-C6 the pins are plain numbers, from
`pin.read(0)` on.

Some pins are more than one thing. A program that uses `dac` leaves the same pin alone with `pin`, and one that prints
over the serial line leaves D6 or B0 alone.

## The CH32V003

![The CH32V003 with its wires](wiring_ch32v003.svg)

*The probe is plugged onto the pins at the right edge, and the two parts lie beside the board.*

The probe feeds the board and programs it through a single wire. `dac` switches C4 on and off, the resistor and the
capacitor make a voltage of it, and `adc` reads that at A2. The blue lamp on this board is also at C4, so it shows the
value as well.

| from | to | colour | note |
|---|---|---|---|
| PROBE.3V3 | V003.VCC | red | the pins at the right edge |
| PROBE.GND | V003.GND | black | the pins at the right edge |
| PROBE.SWDIO | V003.DIO | blue | the pins at the right edge |
| V003.D6 | PROBE.RX | purple | 115,200 baud. Not needed with `print_memory` |
| V003.C4 | R1.1 | orange | |
| R1.2 | C1.+ | green | |
| C1.+ | V003.A2 | green | channel 0 of `adc` |
| C1.- | V003.GND | black | any GND of the board |

## The CH32V002

![The CH32V002 with its wires](wiring_ch32v002.svg)

*The chip from above, with the mark at pin 1.*

Inside this small case some pins of the chip are joined: pin 1 is PD6 and PA1, and pin 8 is PD1, PD4 and PD5. A program
sends with one of them at most. `dac` needs no parts here to be tried: its pin A2, which is pin 3, is also channel 0 of
`adc`, so a program can read back what it sends.

| from | to | colour | note |
|---|---|---|---|
| PROBE.3V3 | V002.4 | red | VDD |
| PROBE.GND | V002.2 | black | VSS |
| PROBE.SWDIO | V002.8 | blue | PD1 |
| V002.1 | PROBE.RX | purple | PD6, 115,200 baud. Not needed with `print_memory` |

## The CH32V006

![The CH32V006 with its wires](wiring_ch32v006.svg)

*The same board as that of the CH32V003, with this chip on it.*

`dac` needs no parts here to be tried, as on the CH32V002: its pin A2 is also channel 0 of `adc`. Inside this case PA4 and
PD7 are joined, and the board calls them D7. A program sends with one of them at most.

| from | to | colour | note |
|---|---|---|---|
| PROBE.3V3 | V006.VCC | red | the pins at the right edge |
| PROBE.GND | V006.GND | black | the pins at the right edge |
| PROBE.SWDIO | V006.DIO | blue | the pins at the right edge |
| V006.D6 | PROBE.RX | purple | 115,200 baud. Not needed with `print_memory` |

## The CH32X035

![The CH32X035 with its wires](wiring_ch32x035.svg)

*The same kind of board, with a second wire for programming.*

`dac` sends at A2, and `adc` reads at A1, next to it.

| from | to | colour | note |
|---|---|---|---|
| PROBE.3V3 | X035.3V3 | red | the pins at the right edge |
| PROBE.GND | X035.GND | black | the pins at the right edge |
| PROBE.SWDIO | X035.DIO | blue | the pins at the right edge |
| PROBE.SWCLK | X035.DCK | yellow | the pins at the right edge |
| X035.B0 | PROBE.RX | purple | 115,200 baud. Not needed with `print_memory` |
| X035.A2 | R1.1 | orange | |
| R1.2 | C1.+ | green | |
| C1.+ | X035.A1 | green | channel 1 of `adc` |
| C1.- | X035.GND | black | any GND of the board |

## The ESP32-C6

![The ESP32-C6 with its wires](wiring_esp32c6.svg)

*Boards of this kind come from many makers, and the order of the pins may differ. The printed numbers count.*

This chip needs no probe: the USB cable feeds it, programs it and carries what it prints. `dac` sends at 2, and `adc`
reads at 3, next to it.

| from | to | colour | note |
|---|---|---|---|
| PC.USB | C6.USB | grey | |
| C6.2 | R1.1 | orange | |
| R1.2 | C1.+ | green | |
| C1.+ | C6.3 | green | channel 3 of `adc` |
| C1.- | C6.GND | black | |

## Trying `dac` and `adc`

This program sends nine voltages, one after the other, and prints the mean of 100 readings behind the resistor for each:

```basic
const behind = 0                ' the channel: 1 on the CH32X035, 3 on the ESP32-C6
dim n, m, sum
for n = 0 to 8
  dac.write 0, n * 512
  time.pause 500
  sum = 0
  for m = 1 to 100
    sum = sum + adc.read(behind)
    time.pause 1
  next
  print n * 512; sum \ 100
next
```

| sent | 0 | 512 | 1024 | 1536 | 2048 | 2560 | 3072 | 3584 | 4096 |
|---|---|---|---|---|---|---|---|---|---|
| read on the CH32V003 | 0 | 501 | 1013 | 1532 | 2044 | 2562 | 3080 | 3594 | 4095 |
| read on the ESP32-C6 | 0 | 509 | 1021 | 1533 | 2042 | 2554 | 3063 | 3575 | 4087 |

This was with 10 kilohms and only 100 nanofarads. Single readings then jump around the mean, by up to 930 on the CH32V003
and by about 100 on the ESP32-C6, whose timer is ten times as fast. A larger capacitor makes the voltage smoother.
