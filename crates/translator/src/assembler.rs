//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The assembler puts the instructions in a row and works out how far every jump has to go.
//!
//! A jump takes one, two or three bytes, depending on how far it goes. How far it goes depends on the
//! length of the jumps between it and its label, so this is found out in rounds: all jumps begin as
//! short as they can be, those that do not reach grow by one byte, and this is repeated until every jump
//! reaches.

use crate::complaint::Place;
use mote_machine::instruction as code;

/// The limit of a `for` loop, as it stands in the instruction.
#[derive(Clone, Copy, PartialEq)]
pub enum LimitByte {
    Number(i8),
    /// The place of a variable.
    Place(u8),
}

/// A piece of the program.
#[derive(Clone, PartialEq)]
enum Item {
    /// An instruction with everything that belongs to it.
    Bytes(Vec<u8>),
    /// Bytes that the program never runs through: the head of a procedure, or a `data` value.
    Fixed(Vec<u8>),
    Label(usize),
    /// `size` is the number of bytes it has at the moment.
    Jump {
        code: u8,
        target: usize,
        size: usize,
    },
    /// `gosub` and calls have only one form, with two bytes for the distance.
    Far {
        code: u8,
        target: usize,
    },
    Next {
        place: u8,
        limit: LimitByte,
        target: usize,
        long: bool,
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
    pub fn bytes(&mut self, bytes: &[u8]) {
        self.items.push(Item::Bytes(bytes.to_vec()));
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

    /// `code` is [`code::JUMP`], [`code::JUMP_ZERO`] or [`code::JUMP_NOT_ZERO`].
    pub fn jump(&mut self, code: u8, target: usize) {
        let size = if code == code::JUMP_ZERO { 1 } else { 2 };
        self.items.push(Item::Jump { code, target, size });
    }

    pub fn far(&mut self, code: u8, target: usize) {
        self.items.push(Item::Far { code, target });
    }

    pub fn address(&mut self, target: usize) {
        self.items.push(Item::Address(target));
    }

    pub fn next(&mut self, place: u8, limit: LimitByte, target: usize) {
        self.items.push(Item::Next { place, limit, target, long: false });
    }

    pub fn line(&mut self, place: Place) {
        self.items.push(Item::Line(place));
    }

    /// How many bytes there are so far, if every jump is as short as it can be.
    pub fn length(&self) -> usize {
        self.items.iter().map(size).sum()
    }

    /// Work out all distances. `start` is the position of the first instruction in the file. `None`
    /// if a jump is too far even for its long form, 32 KB, or if the file grows beyond 64 KB.
    pub fn finish(mut self, start: usize) -> Option<Assembled> {
        let mut labels = self.positions(start);
        while self.lengthen(&labels, start) {
            labels = self.positions(start);
        }
        let mut bytes = Vec::new();
        let mut lines = Vec::new();
        for item in &self.items {
            // Distances count from the end of the instruction.
            let end = start + bytes.len() + size(item);
            match item {
                Item::Bytes(piece) | Item::Fixed(piece) => bytes.extend(piece),
                Item::Label(_) => {}
                Item::Line(place) => lines.push((start + bytes.len(), *place)),
                Item::Address(target) => match u16::try_from(labels.position(*target)) {
                    Ok(position) => bytes.extend(position.to_le_bytes()),
                    Err(_) => return None,
                },
                Item::Jump { code, target, size } => {
                    bytes.extend(jump(*code, *size, distance(labels.position(*target), end))?);
                }
                Item::Far { code, target } => {
                    bytes.push(*code);
                    bytes.extend(two_bytes(distance(labels.position(*target), end))?);
                }
                Item::Next { place, limit, target, long: false } => {
                    bytes.extend(short_next(*place, *limit));
                    bytes.push(back(distance(labels.position(*target), end))?);
                }
                Item::Next { place, limit, target, long: true } => {
                    bytes.extend(long_next(*place, *limit));
                    bytes.extend(two_bytes(distance(labels.position(*target), end))?);
                }
            }
        }
        Some(Assembled { bytes, lines, labels })
    }

    /// Where every label is if all items keep their present size.
    fn positions(&self, start: usize) -> Labels {
        let mut labels = Labels::default();
        let mut position = start;
        for item in &self.items {
            if let Item::Label(label) = item {
                labels.put(*label, position);
            }
            position += size(item);
        }
        labels
    }

    /// Give more bytes to every jump that does not reach its label. Gives whether there was one.
    fn lengthen(&mut self, labels: &Labels, start: usize) -> bool {
        let mut changed = false;
        let mut end = start;
        for item in &mut self.items {
            end += size(item);
            match item {
                Item::Jump { code, target, size }
                    if *size < 3 && jump(*code, *size, distance(labels.position(*target), end)).is_none() =>
                {
                    *size += 1;
                    changed = true;
                }
                Item::Next { target, long, .. }
                    if !*long && back(distance(labels.position(*target), end)).is_none() =>
                {
                    *long = true;
                    changed = true;
                }
                _ => {}
            }
        }
        changed
    }
}

fn size(item: &Item) -> usize {
    match item {
        Item::Bytes(bytes) | Item::Fixed(bytes) => bytes.len(),
        Item::Label(_) | Item::Line(_) => 0,
        Item::Jump { size, .. } => *size,
        Item::Address(_) => 2,
        Item::Far { .. } => 3,
        Item::Next { place, limit, long: false, .. } => short_next(*place, *limit).len() + 1,
        Item::Next { place, limit, long: true, .. } => long_next(*place, *limit).len() + 2,
    }
}

// ---- Equal ends ----

/// Where several ways through the program come together.
#[derive(Clone, Copy, PartialEq)]
enum Meeting {
    Label(usize),
    /// `end`, or one of the two ways to leave a procedure.
    Way(u8),
}

impl Assembler {
    /// Where two ways through the program do the same before they come together, keep that only once: the first one
    /// jumps to the second one a little earlier. A `call`, a text or a whole branch can disappear like this.
    pub fn share_ends(&mut self) {
        while let Some((removed, last, kept)) = self.best_shared_end() {
            let label = 1 + self.items.iter().map(highest_label).max().unwrap_or(0);
            // The higher position first, so that the other one stays right.
            if kept > last {
                self.items.insert(kept, Item::Label(label));
            }
            let size = 2;
            // `splice` replaces a piece of the list by another one.
            self.items.splice(removed..=last, [Item::Jump { code: code::JUMP, target: label, size }]);
            if kept < removed {
                self.items.insert(kept, Item::Label(label));
            }
        }
    }

    /// The largest piece that stands twice in front of a meeting: its first item, the jump behind it, and where the
    /// other copy begins.
    fn best_shared_end(&self) -> Option<(usize, usize, usize)> {
        let mut arrivals: Vec<(usize, Meeting)> = Vec::new();
        for (index, item) in self.items.iter().enumerate() {
            match item {
                Item::Jump { code: code::JUMP, target, .. } => arrivals.push((index, self.meeting(*target))),
                Item::Label(label) => arrivals.push((index, self.meeting(*label))),
                Item::Bytes(bytes) => {
                    if let [way @ (code::END | code::LEAVE | code::LEAVE_WITH_VALUE)] = bytes[..] {
                        arrivals.push((index, Meeting::Way(way)));
                    }
                }
                _ => {}
            }
        }
        let mut best = None;
        let mut most = 0;
        for (removed, meeting) in &arrivals {
            // A label only says that the program arrives here by itself. Nothing would be saved there.
            if let Item::Label(_) = self.items[*removed] {
                continue;
            }
            for (kept, other) in &arrivals {
                if removed == kept || meeting != other {
                    continue;
                }
                let (first, begin, bytes) = self.equal_items(*removed, *kept);
                // The jump is there already, or it is new and stands for the instruction that leaves.
                let saved = match meeting {
                    Meeting::Label(_) => bytes,
                    Meeting::Way(_) => (bytes + 1).saturating_sub(2),
                };
                if saved > most {
                    most = saved;
                    best = Some((first, *removed, begin));
                }
            }
        }
        best
    }

    /// How far the program is the same in front of two places, from the back to the front. Gives where the equal piece
    /// begins in both of them, and how long it is.
    fn equal_items(&self, removed: usize, kept: usize) -> (usize, usize, usize) {
        let (mut one, mut other, mut bytes) = (removed, kept, 0);
        let mut found = (removed, kept, 0);
        loop {
            // Something may jump into the middle of the copy that stays, but not of the one that goes.
            let Some(left) = self.item_before(one, false) else { return found };
            let Some(right) = self.item_before(other, true) else { return found };
            if !self.are_equal(&self.items[left], &self.items[right]) {
                return found;
            }
            (one, other) = (left, right);
            bytes += size(&self.items[left]);
            found = (left, right, bytes);
        }
    }

    /// The next item towards the beginning that has bytes. Labels stop the search or not, as `through_labels` says.
    fn item_before(&self, index: usize, through_labels: bool) -> Option<usize> {
        for before in (0..index).rev() {
            match self.items[before] {
                Item::Line(_) => {}
                Item::Label(_) if through_labels => {}
                Item::Label(_) | Item::Fixed(_) => return None,
                _ => return Some(before),
            }
        }
        None
    }

    /// Whether two instructions do the same. Jumps do if they lead to the same place, however far it is.
    fn are_equal(&self, one: &Item, other: &Item) -> bool {
        match (one, other) {
            (Item::Jump { code, target, .. }, Item::Jump { code: other, target: place, .. }) => {
                code == other && self.meeting(*target) == self.meeting(*place)
            }
            _ => one == other,
        }
    }

    /// Several labels can stand at the same place. The first one of them stands for all.
    fn meeting(&self, label: usize) -> Meeting {
        let mut first = label;
        let position = self.items.iter().position(|item| *item == Item::Label(label)).unwrap_or(0);
        for item in self.items[..position].iter().rev() {
            match item {
                Item::Label(label) => first = *label,
                Item::Line(_) => {}
                _ => break,
            }
        }
        Meeting::Label(first)
    }
}

fn highest_label(item: &Item) -> usize {
    match item {
        Item::Label(label) => *label,
        Item::Jump { target, .. } | Item::Far { target, .. } | Item::Next { target, .. } => *target,
        Item::Address(target) => *target,
        _ => 0,
    }
}

// ---- Distances ----

/// How far it is from the end of an instruction to a label. Backwards it is negative.
fn distance(target: usize, end: usize) -> i64 {
    target as i64 - end as i64
}

/// A jump with this many bytes, or `None` if it does not reach that far.
fn jump(code: u8, size: usize, distance: i64) -> Option<Vec<u8>> {
    match (code, size) {
        // `ok()?` leaves this function with `None` if the number does not fit.
        (code::JUMP_ZERO, 1) => Some(vec![code::to_short(code, u8::try_from(distance).ok()?)?]),
        (code::JUMP_ZERO, 2) => Some(vec![code, u8::try_from(distance).ok()?]),
        (_, 2) => Some(vec![code, i8::try_from(distance).ok()? as u8]),
        _ => {
            let [low, high] = two_bytes(distance)?;
            let long = match code {
                code::JUMP => code::JUMP_LONG,
                code::JUMP_ZERO => code::JUMP_ZERO_LONG,
                _ => code::JUMP_NOT_ZERO_LONG,
            };
            Some(vec![long, low, high])
        }
    }
}

/// The distance in two bytes, if it fits.
fn two_bytes(distance: i64) -> Option<[u8; 2]> {
    match i16::try_from(distance) {
        Ok(distance) => Some(distance.to_le_bytes()),
        Err(_) => None,
    }
}

/// The distance of a `next`, which only goes back, if it fits into one byte.
fn back(distance: i64) -> Option<u8> {
    match u8::try_from(-distance) {
        Ok(distance) => Some(distance),
        Err(_) => None,
    }
}

// ---- Instructions of several bytes ----

/// An instruction with its operand, in the short form if there is one.
pub fn with_operand(instruction: u8, operand: u8) -> Vec<u8> {
    match code::to_short(instruction, operand) {
        Some(byte) => vec![byte],
        None => vec![instruction, operand],
    }
}

/// The end of a `for` loop, up to the distance of its jump.
fn short_next(place: u8, limit: LimitByte) -> Vec<u8> {
    let (instruction, limit) = match limit {
        LimitByte::Number(limit) => (code::NEXT_NUMBER, limit as u8),
        LimitByte::Place(limit) => (code::NEXT_PLACE, limit),
    };
    let mut bytes = with_operand(instruction, place);
    bytes.push(limit);
    bytes
}

/// The same for a long loop, in single instructions.
fn long_next(place: u8, limit: LimitByte) -> Vec<u8> {
    let mut bytes = with_operand(code::ADD_ONE, place);
    bytes.extend(with_operand(code::LOAD, place));
    match limit {
        LimitByte::Number(limit) => bytes.extend(number(i32::from(limit))),
        LimitByte::Place(limit) => bytes.extend(with_operand(code::LOAD, limit)),
    }
    bytes.extend([code::LESS_OR_EQUAL, code::JUMP_NOT_ZERO_LONG]);
    bytes
}

/// The shortest way to give a number.
pub fn number(value: i32) -> Vec<u8> {
    let usual = data_value(value);
    // -5 is 5 with its sign changed, and that is a byte shorter.
    let mut turned = data_value(value.wrapping_neg());
    turned.push(code::NEGATIVE);
    if turned.len() < usual.len() {
        turned
    } else {
        usual
    }
}

/// The shortest single instruction that gives a number. A `data` value has to be a single one.
pub fn data_value(value: i32) -> Vec<u8> {
    let mut shortest = Vec::new();
    if let Ok(value) = i16::try_from(value) {
        shortest.push(code::NUMBER_SHORT);
        shortest.extend(value.to_le_bytes());
    } else {
        shortest.push(code::NUMBER_LONG);
        shortest.extend(value.to_le_bytes());
    }
    // 100 fits into both forms with an operand, and the second one takes only one byte.
    for (instruction, unit) in [(code::NUMBER, 1), (code::HUNDREDS, 100)] {
        if value % unit != 0 {
            continue;
        }
        if let Ok(operand) = u8::try_from(value / unit) {
            let bytes = with_operand(instruction, operand);
            if bytes.len() < shortest.len() {
                shortest = bytes;
            }
        }
    }
    shortest
}
