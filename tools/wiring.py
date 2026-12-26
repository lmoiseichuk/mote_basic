#!/usr/bin/env python3
# mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
"""Draw the wires of doc/pinmap.md.

    tools/wiring.py

The page holds every wire once, in its tables. The drawings beside it are made from these tables, so never change a
drawing: change the table and run this script again. `cargo test` finds a drawing that does not fit to its table.

What the page does not say stands below, in BENCHES: how each part looks and where it lies, and which way the wires
take. A wire that has no way there is drawn as a straight line. A part or a pin that is not there stops the script
with a message.
"""

import re
import sys
from pathlib import Path

PAGE = Path(__file__).resolve().parent.parent / "doc" / "pinmap.md"

COLOURS = {
    "red": "#d62828", "black": "#1f1f1f", "blue": "#2563eb", "yellow": "#d9a400",
    "purple": "#8b3fc7", "orange": "#ee7b1c", "green": "#2a9d4a", "grey": "#7d838c",
}
WIDTH, HEIGHT = 670, 390


def stop(message):
    sys.exit(f"wiring.py: {message}")


def text(x, y, words, size=13, colour="#1f1f1f", anchor="middle", weight="normal", opacity=1.0):
    return (f'<text x="{x}" y="{y}" font-size="{size}" fill="{colour}" text-anchor="{anchor}" '
            f'font-weight="{weight}" opacity="{opacity}">{words}</text>')


def box(x, y, width, height, colour, round_by=6, more=""):
    return f'<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="{round_by}" fill="{colour}" {more}/>'


# Every part has `pads`, a list of (name, x, y): where a wire can end. The same name can be there several times, such
# as GND, and then the wire takes the nearest one. `draw` gets the places that are in use, and shows these brighter.

class Board:
    """A board with a row of pads along its upper and its lower edge, the USB socket on the left."""

    def __init__(self, name, chip, x, y, top, bottom, header=()):
        self.name, self.chip, self.x, self.y, self.header = name, chip, x, y, header
        self.width, self.height = 36 + 30 * (len(top) - 1), 180
        self.rows = [(pad, x + 18 + 30 * i, y + 16, y + 40) for i, pad in enumerate(top)]
        self.rows += [(pad, x + 18 + 30 * i, y + 164, y + 147) for i, pad in enumerate(bottom)]
        # The pins of the header point to the right, and the wires are plugged onto their tips.
        self.tips = [(pad, x + self.width + 22, y + 48 + 26 * i) for i, pad in enumerate(header)]
        self.pads = [("USB", x - 10, y + 90)] + [row[:3] for row in self.rows] + self.tips

    def draw(self, used):
        x, y = self.x, self.y
        out = [box(x, y, self.width, self.height, "#23262b")]
        out.append(box(x - 10, y + 62, 62, 56, "#c9ccd1", 8))
        middle = x + self.width / 2 - 10
        out.append(f'<rect x="{middle - 17}" y="{y + 64}" width="34" height="34" fill="#0c0d0f" stroke="#6b7078" '
                   f'transform="rotate(45 {middle} {y + 81})"/>')
        out.append(text(middle, y + 127, self.chip, 12, "#ffffff", weight="bold"))
        for pad, px, py, label in self.rows:
            seen = 1.0 if (px, py) in used else 0.45
            out.append(f'<circle cx="{px}" cy="{py}" r="8" fill="#e0b64c" opacity="{seen}"/>'
                       f'<circle cx="{px}" cy="{py}" r="3.5" fill="#23262b"/>')
            out.append(text(px, label, pad, 11, "#ffffff", weight="bold", opacity=seen))
        for pad, px, py in self.tips:
            seen = 1.0 if (px, py) in used else 0.45
            out.append(f'<line x1="{px - 40}" y1="{py}" x2="{px}" y2="{py}" stroke="#e0b64c" stroke-width="5" '
                       f'opacity="{seen}"/>')
            out.append(text(px - 46, py + 4, pad, 11, "#ffffff", "end", "bold", seen))
        if self.tips:
            out.append(box(x + self.width - 6, self.tips[0][2] - 12, 12, 26 * len(self.tips) - 2, "#0c0d0f", 2))
        return out


class Chip:
    """A chip with 8 pins, seen from above: 1 to 4 go down on the left, 5 to 8 up on the right."""

    def __init__(self, name, chip, x, y, pins):
        self.name, self.chip, self.x, self.y, self.pins = name, chip, x, y, pins
        self.pads = [(str(i + 1), x - 20, y + 20 + 30 * i) for i in range(4)]
        self.pads += [(str(8 - i), x + 140, y + 20 + 30 * i) for i in range(4)]

    def draw(self, used):
        x, y = self.x, self.y
        out = []
        for pad, px, py in self.pads:
            seen = 1.0 if (px, py) in used else 0.45
            out.append(box(min(px, px + (20 if px < x else -20)), py - 5, 20, 10, "#b9bdc4", 1, f'opacity="{seen}"'))
        out.append(box(x, y, 120, 130, "#23262b", 4))
        out.append(f'<circle cx="{x + 13}" cy="{y + 8}" r="4" fill="#6b7078"/>')
        for (pad, px, py), pin in zip(self.pads, self.pins):
            seen = 1.0 if (px, py) in used else 0.45
            left = px < x
            words = f"{pad} {pin}" if left else f"{pin} {pad}"
            out.append(text(x + 8 if left else x + 112, py + 4, words, 11, "#ffffff", "start" if left else "end",
                            "bold", seen))
        out.append(text(x + 60, y - 10, self.chip, 13, weight="bold"))
        return out


class Box:
    """The probe or the computer. Its pins stand in the order of the wires, not as they are in reality."""

    def __init__(self, name, words, x, y, width, height, pads):
        self.name, self.words, self.x, self.y, self.width, self.height = name, words, x, y, width, height
        self.pads = pads

    def draw(self, _):
        out = [box(self.x, self.y, self.width, self.height, "#46566a")]
        out.append(text(self.x + self.width / 2, self.y - 8, self.words, 13, weight="bold"))
        for pad, px, py in self.pads:
            left = px <= self.x
            out.append(text(self.x + 10 if left else self.x + self.width - 10, py + 4, pad, 12, "#ffffff",
                            "start" if left else "end", "bold"))
        return out


class Resistor:
    """10 kilohms: brown, black, orange, and a golden ring for 5 percent."""

    def __init__(self, x, y, first):
        self.name, self.x, self.y = "R1", x, y
        last = "2" if first == "1" else "1"
        self.pads = [(first, x, y), (last, x + 90, y)]

    def draw(self, _):
        x, y = self.x, self.y
        out = [f'<line x1="{x}" y1="{y}" x2="{x + 90}" y2="{y}" stroke="#9aa0a8" stroke-width="3"/>']
        out.append(box(x + 18, y - 9, 54, 18, "#e3c89b", 7, 'stroke="#a98d5b"'))
        rings = ["#7a4a21", "#111111", "#ee7b1c", "#c9a227"]
        if self.pads[0][0] == "2":
            rings.reverse()
        for ring, at in zip(rings, (26, 36, 46, 60) if self.pads[0][0] == "1" else (26, 40, 50, 60)):
            out.append(box(x + at, y - 9, 5, 18, ring, 0))
        out.append(text(x + 45, y + 29, "R1, 10 kΩ", 12))
        return out


class Capacitor:
    """An electrolytic one, lying on its side. The light stripe is on the side of minus."""

    def __init__(self, x, y, first):
        self.name, self.x, self.y, self.first = "C1", x, y, first
        last = "-" if first == "+" else "+"
        self.pads = [(first, x, y), (last, x + 80, y)]

    def draw(self, _):
        x, y = self.x, self.y
        out = [f'<line x1="{x}" y1="{y}" x2="{x + 80}" y2="{y}" stroke="#9aa0a8" stroke-width="3"/>']
        out.append(box(x + 17, y - 14, 46, 28, "#27408b", 5))
        plus_left = self.first == "+"
        out.append(box(x + (50 if plus_left else 20), y - 14, 10, 28, "#c9d1e6", 0))
        out.append(text(x + (55 if plus_left else 25), y + 5, "−", 13, "#27408b", weight="bold"))
        out.append(text(x + (7 if plus_left else 73), y - 6, "+", 14, weight="bold"))
        out.append(text(x + 40, y + 31, "C1, 1–10 µF", 12))
        return out


def probe(*pads):
    return Box("PROBE", "WCH-LinkE", 570, 66, 80, 160, [(pad, 570, y) for pad, y in pads])


V003 = dict(top="GND VIN GND VCC C3 C2 C1 C0 D0 A2 A1 D7", bottom="GND VCC C4 C5 C6 C7 D1 D2 D3 D4 D5 D6",
            header="VCC GND NR DIO")
V006 = V003  # the same board with another chip
X035 = dict(top="3V3 3V3 GND GND C15 C14 B12 B11 B3 B1 B0 GND", bottom="VBUS VCC GND A0 A1 A2 A3 A4 A5 A6 A7 GND",
            header="3V3 GND DCK DIO")
C6 = dict(top="5V GND 3V3 20 19 18 15 14 9 8", bottom="TX RX 0 1 2 3 4 5 6 7", header="")


def board(name, chip, x, y, rows):
    return Board(name, chip, x, y, *(rows[row].split() for row in ("top", "bottom", "header")))


# For every drawing its parts, and the ways of the wires that do not go straight. `y270 x345` means: up or down to 270,
# then left or right to 345. The last piece leads to the pin.
BENCHES = {
    "wiring_ch32v003.svg": (
        [board("V003", "CH32V003", 90, 60, V003),
         probe(("3V3", 108), ("GND", 134), ("SWDIO", 186), ("RX", 212)),
         Capacitor(120, 320, "-"), Resistor(230, 320, "2")],
        {"V003.D6 PROBE.RX": "y252 x530 y212",
         "V003.C4 R1.1": "y270 x345 y320",
         "C1.+ V003.A2": "y368 x60 y35 x378",
         "C1.- V003.GND": "x108"}),
    "wiring_ch32v002.svg": (
        [Chip("V002", "CH32V002J4M6", 240, 90, "PD6 VSS PA2 VDD PD1 PC4 PC2 PC1".split()),
         probe(("RX", 84), ("SWDIO", 110), ("3V3", 136), ("GND", 162))],
        {"V002.1 PROBE.RX": "x190 y45 x530 y84",
         "PROBE.3V3 V002.4": "x510 y250 x190 y200",
         "PROBE.GND V002.2": "x530 y275 x165 y140"}),
    "wiring_ch32v006.svg": (
        [board("V006", "CH32V006", 90, 60, V006),
         probe(("3V3", 108), ("GND", 134), ("SWDIO", 186), ("RX", 212))],
        {"V006.D6 PROBE.RX": "y252 x530 y212"}),
    "wiring_ch32x035.svg": (
        [board("X035", "CH32X035", 90, 60, X035),
         probe(("RX", 82), ("3V3", 108), ("GND", 134), ("SWCLK", 160), ("SWDIO", 186)),
         Capacitor(148, 320, "-"), Resistor(268, 320, "2")],
        {"X035.B0 PROBE.RX": "y35 x530 y82",
         "X035.A2 R1.1": "y262 x383 y320",
         "C1.- X035.GND": "x125 y262 x168"}),
    "wiring_esp32c6.svg": (
        [board("C6", "ESP32-C6", 190, 60, C6),
         Box("PC", "a computer", 20, 110, 90, 80, [("USB", 110, 150)]),
         Resistor(218, 320, "1"), Capacitor(358, 320, "+")],
        {"C6.2 R1.1": "y262 x195 y320",
         "C1.- C6.GND": "x530 y35 x238"}),
}


def read(page):
    """The drawings of the page in their order: (file, heading, wires), a wire as (from, to, colour)."""
    drawings, heading, wires = [], None, None
    for number, line in enumerate(page.splitlines(), 1):
        if line.startswith("## "):
            heading, wires = line[3:].strip(), None
        picture = re.match(r"!\[.*\]\((wiring_\w+\.svg)\)", line)
        if picture:
            wires = []
            drawings.append((picture[1], heading, wires))
        cells = [cell.strip() for cell in line.strip("|").split("|")] if line.startswith("|") else []
        if len(cells) == 4 and "." in cells[0] and "." in cells[1]:
            if wires is None:
                stop(f"line {number}: this wire belongs to no drawing")
            if cells[2] not in COLOURS:
                stop(f"line {number}: the colour {cells[2]} is not known, only {', '.join(COLOURS)}")
            wires.append(tuple(cells[:3]))
    return drawings


def draw_bench(file, wires):
    """The inside of one drawing."""
    if file not in BENCHES:
        stop(f"{file} has no place in BENCHES")
    parts, ways = BENCHES[file]
    by_name = {part.name: part for part in parts}
    for wire in ways:
        if wire not in [f"{a} {b}" for a, b, _ in wires]:
            stop(f"{file}: BENCHES has a way for the wire {wire}, but the page has no such wire")

    def places(end):
        name, _, pad = end.partition(".")
        if name not in by_name:
            stop(f"{file}: there is no part {name}")
        found = [(x, y) for known, x, y in by_name[name].pads if known == pad]
        if not found:
            stop(f"{file}: {name} has no pin {pad}")
        return found

    used, lines = set(), []
    for start, end, colour in wires:
        corners = []
        steps = ways.get(f"{start} {end}", "").split()
        # Of several pins with this name, the nearest one to the other end, or to the first or the last corner.
        distance = lambda a, b: abs(a[0] - b[0]) + abs(a[1] - b[1])
        begin = min(places(start), key=lambda place: distance(place, places(end)[0]))
        x, y = begin
        for step in steps:
            x, y = (int(step[1:]), y) if step[0] == "x" else (x, int(step[1:]))
            corners.append((x, y))
        finish = min(places(end), key=lambda place: distance(place, (x, y)))
        used |= {begin, finish}
        points = [begin, *corners, finish]
        way = " ".join(f"{px},{py}" for px, py in points)
        width = 6 if colour == "grey" else 3.5
        lines.append(f"<g><title>{start} to {end}</title>"
                     f'<polyline points="{way}" fill="none" stroke="#f7f7f4" stroke-width="{width + 3}"/>'
                     f'<polyline points="{way}" fill="none" stroke="{COLOURS[colour]}" stroke-width="{width}" '
                     'stroke-linejoin="round" stroke-linecap="round"/>'
                     + "".join(f'<circle cx="{px}" cy="{py}" r="4.5" fill="{COLOURS[colour]}"/>'
                               for px, py in (begin, finish)) + "</g>")
    return "\n".join(line for part in parts for line in part.draw(used)) + "\n" + "\n".join(lines)


def picture(width, height, inside):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" '
            f'height="{height}" font-family="Helvetica, Arial, sans-serif">\n'
            "<!-- made by tools/wiring.py from doc/pinmap.md: change the table there, not this file -->\n"
            f'<rect width="{width}" height="{height}" fill="#f7f7f4"/>\n{inside}\n</svg>\n')


def main():
    drawings = read(PAGE.read_text(encoding="utf-8"))
    together = []
    for number, (file, heading, wires) in enumerate(drawings):
        inside = draw_bench(file, wires)
        (PAGE.parent / file).write_text(picture(WIDTH, HEIGHT, inside), encoding="utf-8")
        print(f"doc/{file}: {len(wires)} wires")
        x, y = number % 2 * WIDTH, number // 2 * (HEIGHT + 30)
        together.append(f'<g transform="translate({x} {y})">{text(WIDTH / 2, 22, heading, 17, weight="bold")}'
                        f'<g transform="translate(0 30)">\n{inside}\n</g></g>')
    rows = (len(drawings) + 1) // 2
    whole = picture(2 * WIDTH, rows * (HEIGHT + 30), "\n".join(together))
    (PAGE.parent / "wiring.svg").write_text(whole, encoding="utf-8")
    print(f"doc/wiring.svg: all of them, {sum(len(wires) for _, _, wires in drawings)} wires")


main()
