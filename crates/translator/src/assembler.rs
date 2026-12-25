//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The assembler puts the instructions in a row, writes two of them in one byte where there is one for them, and works
//! out how far every jump has to go.
//!
//! A jump takes two or three bytes, depending on how far it goes. How far it goes depends on the length of the jumps
//! between it and its label, so this is found out in rounds: all jumps begin short, those that do not reach get their
//! long form, and this is repeated until every jump reaches.

use crate::complaint::Place;
use mote_machine::instruction as code;
use std::collections::HashMap;
use std::sync::OnceLock;

/// A piece of the program.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Item {
    /// An instruction with everything that belongs to it.
    Bytes(Vec<u8>),
    /// Bytes that the program never runs through: the size of a procedure, or a `data` value.
    Fixed(Vec<u8>),
    Label(usize),
    /// A jump or a call. The instruction is the one for a short way forward.
    Jump {
        code: u8,
        target: usize,
        long: bool,
    },
    /// The end of a `for` loop.
    Next {
        place: u8,
        target: usize,
    },
    /// The position of a label in the whole file, in two bytes.
    Address(usize),
    /// From here on the instructions belong to this line of the source.
    Line(Place),
}

#[derive(Clone, Default)]
pub struct Assembler {
    items: Vec<Item>,
}

/// The finished instructions. All positions count from the beginning of the file.
pub struct Assembled {
    pub bytes: Vec<u8>,
    pub lines: Vec<(usize, Place)>,
    pub labels: Labels,
}

/// Where each label is, or `None` for one that stands nowhere.
#[derive(Default)]
pub struct Labels(Vec<Option<usize>>);

impl Labels {
    /// The position of a label. If something jumps to a label that stands nowhere, the translator itself
    /// has a mistake. Then it is better to stop here than to write a program that jumps anywhere.
    pub fn position(&self, label: usize) -> usize {
        match self.0.get(label) {
            Some(Some(position)) => *position,
            _ => panic!("label {label} is used and stands nowhere: this is a mistake in the translator"),
        }
    }

    fn put(&mut self, label: usize, position: usize) {
        if self.0.len() <= label {
            self.0.resize(label + 1, None);
        }
        self.0[label] = Some(position);
    }
}

impl Assembler {
    /// One instruction with everything that belongs to it. Two of them would look like a single one to
    /// [`Assembler::sharing`].
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.items.push(Item::Bytes(bytes.to_vec()));
    }

    /// The instructions that give a number.
    pub fn number(&mut self, value: i32) {
        for instruction in number(value) {
            self.bytes(&instruction);
        }
    }

    /// Bytes that the program never runs through. Gives their number for [`Assembler::fill`].
    pub fn fixed(&mut self, bytes: &[u8]) -> usize {
        self.items.push(Item::Fixed(bytes.to_vec()));
        self.items.len() - 1
    }

    /// Put in what was not known before.
    pub fn fill(&mut self, fixed: usize, bytes: &[u8]) {
        self.items[fixed] = Item::Fixed(bytes.to_vec());
    }

    pub fn label(&mut self, label: usize) {
        self.items.push(Item::Label(label));
    }

    /// `code` is [`code::JUMP`], [`code::JUMP_ZERO`], [`code::JUMP_NOT_ZERO`], [`code::CALL`] or [`code::GOSUB`].
    pub fn jump(&mut self, code: u8, target: usize) {
        // `gosub` has only the long form.
        self.items.push(Item::Jump { code, target, long: code == code::GOSUB });
    }

    pub fn address(&mut self, target: usize) {
        self.items.push(Item::Address(target));
    }

    pub fn next(&mut self, place: u8, target: usize) {
        self.items.push(Item::Next { place, target });
    }

    pub fn line(&mut self, place: Place) {
        self.items.push(Item::Line(place));
    }

    /// How many bytes there are so far, if no jump goes far.
    pub fn length(&self) -> usize {
        self.layout(0).end
    }

    /// Work out all distances. `start` is the position of the first instruction in the file. `None`
    /// if a jump is too far even for its long form, 32 KB, or if the file grows beyond 64 KB.
    pub fn finish(mut self, start: usize) -> Option<Assembled> {
        let mut layout = self.layout(start);
        while self.lengthen(&layout) {
            layout = self.layout(start);
        }
        let mut bytes = Vec::new();
        let mut lines = Vec::new();
        for (index, item) in self.items.iter().enumerate() {
            let mut piece = match item {
                Item::Bytes(piece) | Item::Fixed(piece) => piece.clone(),
                Item::Label(_) => Vec::new(),
                Item::Line(place) => {
                    lines.push((layout.positions[index], *place));
                    Vec::new()
                }
                Item::Address(target) => match u16::try_from(layout.labels.position(*target)) {
                    Ok(position) => position.to_le_bytes().to_vec(),
                    Err(_) => return None,
                },
                // `?` leaves this function with `None` if the label is out of reach.
                Item::Jump { code, target, long: true } => far(*code, layout.distance(index, *target))?,
                Item::Jump { code, target, long: false } => near(*code, layout.distance(index, *target))?,
                Item::Next { place, target } => next(*place, layout.distance(index, *target))?,
            };
            match layout.sharing[index] {
                Sharing::Alone => {}
                Sharing::First(pair) => piece[0] = pair,
                Sharing::Second => {
                    piece.remove(0);
                }
            }
            bytes.extend(piece);
        }
        Some(Assembled { bytes, lines, labels: layout.labels })
    }

    /// Where everything is if all items keep their present form.
    fn layout(&self, start: usize) -> Layout {
        let sharing = self.sharing();
        let mut layout = Layout { positions: Vec::new(), end: start, labels: Labels::default(), sharing: Vec::new() };
        for (item, sharing) in self.items.iter().zip(&sharing) {
            if let Item::Label(label) = item {
                layout.labels.put(*label, layout.end);
            }
            layout.positions.push(layout.end);
            // The second one of a pair has no first byte of its own.
            layout.end += size(item) - usize::from(*sharing == Sharing::Second);
        }
        layout.sharing = sharing;
        layout
    }

    /// Find the instructions that share a byte with the next one. An instruction can only be in one pair. Going
    /// through them from the first one to the last one, and taking every pair that comes, gives as many as possible.
    fn sharing(&self) -> Vec<Sharing> {
        let mut labels = HashMap::new();
        for (index, item) in self.items.iter().enumerate() {
            if let Item::Label(label) = item {
                labels.insert(*label, index);
            }
        }
        let mut sharing = vec![Sharing::Alone; self.items.len()];
        let mut last: Option<(usize, u8)> = None;
        for (index, item) in self.items.iter().enumerate() {
            let byte = first_byte(item, index, &labels);
            last = match (last, byte) {
                (Some((before, first)), Some(second)) if pair(first, second).is_some() => {
                    if let Some(pair) = pair(first, second) {
                        sharing[before] = Sharing::First(pair);
                        sharing[index] = Sharing::Second;
                    }
                    None
                }
                // A label is no instruction: something can jump in between two of them.
                (_, byte) => byte.map(|byte| (index, byte)),
            };
        }
        sharing
    }

    /// Give the long form to every jump that does not reach its label. Gives whether there was one.
    fn lengthen(&mut self, layout: &Layout) -> bool {
        let mut changed = false;
        // From the end to the beginning, so that new items do not move those that are still to come.
        for index in (0..self.items.len()).rev() {
            match &mut self.items[index] {
                Item::Jump { code, target, long } if !*long => {
                    if near(*code, layout.distance(index, *target)).is_none() {
                        *long = true;
                        changed = true;
                    }
                }
                Item::Next { place, target } if next(*place, layout.distance(index, *target)).is_none() => {
                    // The same in single instructions. The limit is on the stack already.
                    let (place, target) = (*place, *target);
                    let instructions = [
                        Item::Bytes(data_value(1)),
                        Item::Bytes(with_operand(code::ADD_TO, place)),
                        Item::Bytes(with_operand(code::LOAD, place)),
                        Item::Bytes(vec![code::GREATER_OR_EQUAL]),
                        Item::Jump { code: code::JUMP_NOT_ZERO, target, long: false },
                    ];
                    // `splice` replaces a piece of the list by another one.
                    self.items.splice(index..=index, instructions);
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }
}

/// Where everything is.
struct Layout {
    /// The position of every item in the file,
    positions: Vec<usize>,
    /// and the one behind the last item.
    end: usize,
    labels: Labels,
    sharing: Vec<Sharing>,
}

impl Layout {
    /// How far it is from the end of an item to a label. Backwards it is negative.
    fn distance(&self, index: usize, target: usize) -> i64 {
        let end = self.positions.get(index + 1).unwrap_or(&self.end);
        self.labels.position(target) as i64 - *end as i64
    }
}

/// Whether an instruction shares its first byte with another one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sharing {
    Alone,
    /// With the next one. This is the byte for both.
    First(u8),
    /// With the one before it.
    Second,
}

/// The byte that stands for two instructions. This is asked very often, so all of them are collected once.
fn pair(first: u8, second: u8) -> Option<u8> {
    static PAIRS: OnceLock<HashMap<[u8; 2], u8>> = OnceLock::new();
    let pairs = PAIRS.get_or_init(|| (code::PAIRS..=255).map(|byte| (code::both(byte), byte)).collect());
    pairs.get(&[first, second]).copied()
}

/// The first byte of an instruction. `None` for everything that is not an instruction.
fn first_byte(item: &Item, index: usize, labels: &HashMap<usize, usize>) -> Option<u8> {
    match item {
        Item::Bytes(bytes) => bytes.first().copied(),
        Item::Jump { long: true, .. } => None,
        // A label that is not there yet comes later.
        Item::Jump { code, target, long: false } => match labels.get(target) {
            Some(label) if *label < index => Some(code + 1),
            _ => Some(*code),
        },
        Item::Next { place, .. } => with_operand(code::NEXT, *place).first().copied(),
        Item::Fixed(_) | Item::Label(_) | Item::Address(_) | Item::Line(_) => None,
    }
}

fn size(item: &Item) -> usize {
    match item {
        Item::Bytes(bytes) | Item::Fixed(bytes) => bytes.len(),
        Item::Label(_) | Item::Line(_) => 0,
        Item::Jump { long: false, .. } => 2,
        Item::Jump { long: true, .. } => 3,
        Item::Address(_) => 2,
        Item::Next { place, .. } => with_operand(code::NEXT, *place).len() + 1,
    }
}

// ---- Equal ends ----

/// Where several ways through the program come together.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Meeting {
    Label(usize),
    /// `end`, or one of the two ways to leave a procedure.
    Way(u8),
}

/// A piece that stands twice in front of a meeting.
struct Twice {
    /// The first item of the copy that can go, and the jump or the way out behind it.
    first: usize,
    last: usize,
    /// Where the other copy begins.
    kept: usize,
    saved: usize,
}

impl Assembler {
    /// Where two ways through the program do the same before they come together, keep that only once: the first one
    /// jumps to the second one a little earlier. A `call`, a text or a whole branch can disappear like this.
    pub fn share_ends(&mut self) {
        while let Some(Twice { first, last, kept, .. }) = self.largest_shared_end() {
            let label = 1 + self.items.iter().map(highest_label).max().unwrap_or(0);
            // The higher position first, so that the other one stays right.
            if kept > last {
                self.items.insert(kept, Item::Label(label));
            }
            self.items.splice(first..=last, [Item::Jump { code: code::JUMP, target: label, long: false }]);
            if kept < first {
                self.items.insert(kept, Item::Label(label));
            }
        }
    }

    fn largest_shared_end(&self) -> Option<Twice> {
        let items = self.comparable();
        let mut arrivals: Vec<(usize, Meeting)> = Vec::new();
        for (index, item) in items.iter().enumerate() {
            match item {
                Item::Jump { code: code::JUMP, target, .. } => arrivals.push((index, Meeting::Label(*target))),
                Item::Label(label) => arrivals.push((index, Meeting::Label(*label))),
                Item::Bytes(bytes) => {
                    if let [way @ (code::END | code::LEAVE | code::LEAVE_WITH_VALUE)] = bytes[..] {
                        arrivals.push((index, Meeting::Way(way)));
                    }
                }
                _ => {}
            }
        }
        // Only those that end with the same instruction can have more in common.
        let mut groups: HashMap<(Meeting, &Item), Vec<usize>> = HashMap::new();
        for (index, meeting) in &arrivals {
            if let Some(before) = item_before(&items, *index, true) {
                groups.entry((*meeting, &items[before])).or_default().push(*index);
            }
        }
        let mut best: Option<Twice> = None;
        for (removed, meeting) in arrivals {
            // A label only says that the program arrives here by itself. Nothing would be saved there.
            if let Item::Label(_) = items[removed] {
                continue;
            }
            let Some(before) = item_before(&items, removed, false) else { continue };
            for other in &groups[&(meeting, &items[before])] {
                if *other == removed {
                    continue;
                }
                let twice = equal_items(&items, removed, *other, meeting);
                // The first one of the largest, so that the same program always gives the same bytes.
                if twice.saved > best.as_ref().map_or(0, |best| best.saved) {
                    best = Some(twice);
                }
            }
        }
        best
    }

    /// All items in a form in which those that do the same are equal: a jump does the same if it leads to the same
    /// place, however long it is. Several labels can stand at one place, and then the first one stands for all.
    fn comparable(&self) -> Vec<Item> {
        let mut first_labels: HashMap<usize, usize> = HashMap::new();
        let mut first = None;
        for item in &self.items {
            match item {
                Item::Label(label) => {
                    first_labels.insert(*label, *first.get_or_insert(*label));
                }
                Item::Line(_) => {}
                _ => first = None,
            }
        }
        let first = |label: &usize| first_labels.get(label).copied().unwrap_or(*label);
        let mut items = self.items.clone();
        for item in &mut items {
            match item {
                Item::Label(label) => *label = first(label),
                Item::Jump { target, .. } | Item::Next { target, .. } | Item::Address(target) => {
                    *target = first(target)
                }
                Item::Bytes(_) | Item::Fixed(_) | Item::Line(_) => {}
            }
        }
        items
    }
}

/// How far the program is the same in front of two places, from the back to the front.
fn equal_items(items: &[Item], removed: usize, kept: usize, meeting: Meeting) -> Twice {
    let mut twice = Twice { first: removed, last: removed, kept, saved: 0 };
    let mut bytes = 0;
    loop {
        // Something may jump into the middle of the copy that stays, but not of the one that goes.
        let one = item_before(items, twice.first, false);
        let other = item_before(items, twice.kept, true);
        let (Some(one), Some(other)) = (one, other) else { return twice };
        if items[one] != items[other] {
            return twice;
        }
        (twice.first, twice.kept) = (one, other);
        // Every jump counts as a short one here. How long it is comes out later.
        bytes += size(&items[one]);
        twice.saved = match meeting {
            // The jump is there already.
            Meeting::Label(_) => bytes,
            // Two bytes for a new one, which stands for the instruction that leaves.
            Meeting::Way(_) => (bytes + 1).saturating_sub(2),
        };
    }
}

/// The next instruction towards the beginning. Labels stop the search or not, as `through_labels` says.
fn item_before(items: &[Item], index: usize, through_labels: bool) -> Option<usize> {
    for before in (0..index).rev() {
        match items[before] {
            Item::Line(_) => {}
            Item::Label(_) if through_labels => {}
            Item::Label(_) | Item::Fixed(_) => return None,
            _ => return Some(before),
        }
    }
    None
}

fn highest_label(item: &Item) -> usize {
    match item {
        Item::Label(label) => *label,
        Item::Jump { target, .. } | Item::Next { target, .. } => *target,
        Item::Address(target) => *target,
        _ => 0,
    }
}

// ---- Distances ----

/// A jump with one byte for the distance, or `None` if it does not reach that far.
fn near(code: u8, distance: i64) -> Option<Vec<u8>> {
    match u8::try_from(distance) {
        Ok(distance) => Some(vec![code, distance]),
        // The next instruction is the same jump back.
        Err(_) => Some(vec![code + 1, back(distance)?]),
    }
}

/// A distance back from -256 to -1 in one byte.
fn back(distance: i64) -> Option<u8> {
    match distance {
        -256..=-1 => Some((distance + 256) as u8),
        _ => None,
    }
}

/// A jump with two bytes for the distance.
fn far(code: u8, distance: i64) -> Option<Vec<u8>> {
    let [low, high] = match i16::try_from(distance) {
        Ok(distance) => distance.to_le_bytes(),
        Err(_) => return None,
    };
    let long = if code == code::GOSUB { code } else { code + 2 };
    Some(vec![long, low, high])
}

/// The end of a `for` loop, which only goes back.
fn next(place: u8, distance: i64) -> Option<Vec<u8>> {
    let mut bytes = with_operand(code::NEXT, place);
    bytes.push(back(distance)?);
    Some(bytes)
}

// ---- Instructions of several bytes ----

/// An instruction with its operand, in one byte if there is one for both.
pub fn with_operand(instruction: u8, operand: u8) -> Vec<u8> {
    match code::to_row(instruction, operand) {
        Some(byte) => vec![byte],
        None => vec![instruction, operand],
    }
}

/// The shortest way to give a number: one instruction, or two of them.
fn number(value: i32) -> Vec<Vec<u8>> {
    let usual = data_value(value);
    // -5 is 5 with its sign changed, and that is a byte shorter.
    let turned = data_value(value.wrapping_neg());
    if turned.len() + 1 < usual.len() {
        vec![turned, vec![code::NEGATIVE]]
    } else {
        vec![usual]
    }
}

/// How many bytes it takes to give a number.
pub fn length_of_number(value: i32) -> usize {
    number(value).iter().map(Vec::len).sum()
}

/// The shortest single instruction that gives a number. A `data` value has to be a single one.
pub fn data_value(value: i32) -> Vec<u8> {
    // From the shortest one to the longest one, so the first one that can hold the number is the right one.
    let small = u8::try_from(value).ok().and_then(|value| code::to_row(code::NUMBER, value));
    if let Some(byte) = small {
        return vec![byte];
    }
    let hundreds = match u8::try_from(value / 100) {
        Ok(operand) if value % 100 == 0 => Some(with_operand(code::HUNDREDS, operand)),
        _ => None,
    };
    let upper = u8::try_from(value >> 8).ok().and_then(|upper| code::to_row(code::NUMBER_WIDE, upper));
    let wide = upper.map(|byte| vec![byte, value as u8]);
    match (hundreds, wide) {
        // 800 takes one byte, and 2 as any number up to 2047.
        (Some(hundreds), Some(wide)) => return if hundreds.len() <= wide.len() { hundreds } else { wide },
        (Some(only), None) | (None, Some(only)) => return only,
        (None, None) => {}
    }
    let (instruction, bytes) = match i16::try_from(value) {
        Ok(value) => (code::NUMBER_SHORT, value.to_le_bytes().to_vec()),
        Err(_) => (code::NUMBER_LONG, value.to_le_bytes().to_vec()),
    };
    [&[instruction], &bytes[..]].concat()
}
