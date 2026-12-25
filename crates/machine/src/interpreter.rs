//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The interpreter: runs a program step by step.
//!
//! **Nothing stops a program except its own end.** Dividing by zero gives 0, an element outside an
//! array reads as 0, a function the hardware does not have gives the program's stub, a procedure that
//! no longer fits into memory is passed over and gives 0. A sensor that is out of reach has to go on
//! working and reporting.
//!
//! Memory is one row of numbers, called cells, that the caller lends to the machine:
//!
//! ```text
//! | the program's variables | its arrays | the stack: calculations and running procedures -> |
//! ```
//!
//! On the stack a running procedure has its arguments, then its own variables -- these are its *slots* --
//! and then two cells for the way back.

use crate::function::{shape, Function};
use crate::instruction as code;
use crate::program::Program;

/// The hardware, as the interpreter sees it. A chip and the PC emulator each have their own.
///
/// A trait is a promise: whoever has these functions can be used as a device.
pub trait Device {
    /// Carry out a device function.
    ///
    /// `None` means "this hardware does not have it", and the program gets its stub. A function that
    /// only does something and gives no value answers `Some(0)`.
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32>;
}

/// A device that has nothing at all: a program on it gets all its stubs.
pub struct NoDevice;

impl Device for NoDevice {
    fn call(&mut self, _: Function, _: &[i32], _: &Program) -> Option<i32> {
        None
    }
}

/// Two devices together are a device again. The second one is only asked for what the first does not have.
///
/// The second can be such a pair itself, and so any number of devices can be put together: `(a, (b, (c, NoDevice)))`.
impl<First: Device, Second: Device> Device for (First, Second) {
    // Otherwise every pair would become a function of its own in the firmware, and make it larger.
    #[inline(always)]
    fn call(&mut self, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
        match self.0.call(function, arguments, program) {
            Some(answer) => Some(answer),
            None => self.1.call(function, arguments, program),
        }
    }
}

/// The program needs more memory than there is. Holds the number of cells it needs at least.
///
/// This is found before a program starts, so a sensor can refuse a program that is too large and keep
/// the one it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TooLarge(pub usize);

/// How many `gosub`s can wait for their `return`. One more, and the oldest is forgotten, so that a
/// program that leaves its subroutines with `goto` can run for ever.
const RETURNS: usize = 8;

/// A running program.
pub struct Machine<'a> {
    program: Program<'a>,
    cells: &'a mut [i32],
    /// The next instruction.
    position: usize,
    /// The second half of a byte that stands for two instructions, while it waits for its turn. 0 if there is none.
    second: u8,
    /// The first free cell of the stack.
    top: usize,
    /// The first slot of the running procedure.
    frame: usize,
    /// The next `data` value.
    data: usize,
    /// Stands for every cell that does not exist.
    nowhere: i32,
    /// Where the waiting `gosub`s go on. 0 means nothing.
    returns: [u16; RETURNS],
    /// The next one of them to use. They go round in a circle, so only the last bits of this number count.
    waiting: u32,
}

// The small functions below carry `inline(never)`: the compiler keeps one copy of each and calls it,
// instead of copying them into every place that uses them. That is slower, and the interpreter is much
// smaller. `cfg_attr` adds this attribute only if the feature `fast` is not switched on.
impl<'a> Machine<'a> {
    /// Get a program ready to run in the given memory. Every variable starts at 0.
    pub fn new(program: Program<'a>, cells: &'a mut [i32]) -> Result<Machine<'a>, TooLarge> {
        let needed = program.cells() + program.stack();
        if needed > cells.len() {
            return Err(TooLarge(needed));
        }
        for cell in cells.iter_mut() {
            *cell = 0;
        }
        Ok(Machine {
            program,
            cells,
            position: program.start(),
            second: 0,
            top: program.cells(),
            frame: 0,
            // A program with data values goes to the first one before it reads. Here is nothing.
            data: program.length(),
            // Any number would do for these two. With 0 there would be so many zeros side by side that the compiler
            // calls a function to clear them, and that takes 110 bytes.
            nowhere: -1,
            waiting: 1,
            returns: [0; RETURNS],
        })
    }

    /// Run a number of instructions. Gives `false` once the program has ended.
    ///
    /// A firmware calls this in a loop and feeds its watchdog in between.
    pub fn run<D: Device>(&mut self, device: &mut D, steps: u32) -> bool {
        for _ in 0..steps {
            if !self.step(device) {
                return false;
            }
        }
        true
    }

    /// Run one instruction. Gives `false` if it was the program's end.
    ///
    /// `D: Device` means "any type that keeps the promise of `Device`". The compiler makes a copy of
    /// this function for the one type a firmware uses, so the call costs nothing extra.
    pub fn step<D: Device>(&mut self, device: &mut D) -> bool {
        // `take` gives the value and leaves 0 in its place.
        let mut byte = core::mem::take(&mut self.second);
        if byte == 0 {
            byte = self.operand();
            if byte >= code::PAIRS {
                [byte, self.second] = code::both(byte);
            }
        }
        let (instruction, operand) = self.instruction(byte);
        // Small numbers are the most frequent of all, so they do not wait for the questions below.
        if instruction >= code::NUMBER {
            let value = self.number(instruction, operand);
            self.push(value);
            return true;
        }
        // Many instructions take a value from the stack. It is taken here, for all of them.
        let taken = match instruction {
            code::STORE.. => self.pop(),
            _ => 0,
        };
        // Every branch below either gives the value to put on the stack, or returns.
        let value = match instruction {
            code::NOT..=code::OR | code::ABSOLUTE | code::SIGN => {
                // The right value was on top. Those that have only one value do not touch the next one.
                let left = match instruction {
                    code::ADD..=code::OR => self.pop(),
                    _ => left_of_one(instruction),
                };
                calculate(instruction, left, taken)
            }

            code::LOAD | code::STORE | code::ADD_TO | code::NEXT => {
                let cell = self.cell(operand);
                let place = self.place(cell);
                let value = match instruction {
                    code::STORE => taken,
                    code::NEXT => place.wrapping_add(1),
                    // `wrapping_add` starts again at the other end when the number grows too large. `LOAD` has
                    // taken nothing, which is 0, so it leaves the number as it is.
                    _ => place.wrapping_add(taken),
                };
                *place = value;
                match instruction {
                    code::LOAD => value,
                    code::NEXT => {
                        self.go(instruction, value <= taken);
                        return true;
                    }
                    _ => return true,
                }
            }
            // `JUMP`, `CALL` and `GOSUB` have taken nothing, which is 0, so they always go.
            code::JUMP..=code::CALL_LONG | code::JUMP_ZERO..=code::JUMP_ZERO_LONG => {
                self.go(instruction, taken == 0);
                return true;
            }
            code::JUMP_NOT_ZERO..=code::JUMP_NOT_ZERO_LONG => {
                self.go(instruction, taken != 0);
                return true;
            }

            code::ELEMENT => {
                let cell = self.program.element(operand / 2, taken);
                if operand % 2 != 0 {
                    let value = self.pop();
                    *self.place(cell) = value;
                    return true;
                }
                *self.place(cell)
            }
            code::TEXT => {
                let position = self.position;
                self.position += operand;
                (position | operand << 16) as i32
            }
            code::DEVICE => {
                self.device(device, operand as Function);
                return true;
            }
            code::LEAVE | code::LEAVE_WITH_VALUE => {
                self.leave();
                if instruction == code::LEAVE {
                    return true;
                }
                taken
            }
            code::RETURN => {
                let newest = self.waiting.wrapping_sub(1);
                let place = &mut self.returns[newest as usize % RETURNS];
                if *place != 0 {
                    self.position = usize::from(*place);
                    *place = 0;
                    self.waiting = newest;
                }
                return true;
            }
            code::END => {
                // Stay here, so that a further step ends again.
                self.position -= 1;
                return false;
            }
            code::READ => {
                // A data value is written like a number in the program, so the machine goes there,
                // reads it, and comes back.
                core::mem::swap(&mut self.position, &mut self.data);
                let byte = self.operand();
                let (instruction, operand) = self.instruction(byte);
                let value = self.number(instruction, operand);
                core::mem::swap(&mut self.position, &mut self.data);
                value
            }
            code::RESTORE => {
                self.data = place_in_program(self.word());
                return true;
            }
            _ => self.number(instruction, operand),
        };
        self.push(value);
        true
    }

    /// Everything that has a distance behind it. `wanted` says whether to go there.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn go(&mut self, instruction: u8, wanted: bool) {
        // The last two bits say how the distance is written.
        let distance = match instruction % 4 {
            0 => i32::from(self.operand()),
            1 => i32::from(self.operand()) - 256,
            _ => self.word(),
        };
        if !wanted {
            return;
        }
        let back = self.position;
        self.position = place_in_program((back as i32).wrapping_add(distance));
        match instruction {
            code::GOSUB => {
                // If all places are taken, this one belongs to the oldest `gosub`, which is lost.
                self.returns[self.waiting as usize % RETURNS] = back as u16;
                self.waiting = self.waiting.wrapping_add(1);
            }
            code::CALL..=code::CALL_LONG => self.call(back),
            _ => {}
        }
    }

    /// The instruction that a byte stands for, and its operand, which is in the same byte or in the next one.
    /// Without an operand it is 0.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    #[cfg_attr(feature = "fast", inline(always))]
    fn instruction(&mut self, byte: u8) -> (u8, usize) {
        let (instruction, operand) = match byte {
            code::ROWS.. => code::from_row(byte),
            code::TEXT..=code::ELEMENT => (byte, self.operand()),
            _ => (byte, 0),
        };
        (instruction, usize::from(operand))
    }

    // ---- Operands: the bytes behind an instruction ----

    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn operand(&mut self) -> u8 {
        let byte = self.program.byte(self.position);
        self.position += 1;
        byte
    }

    /// Two bytes, as a number with a sign.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn word(&mut self) -> i32 {
        let value = self.program.long(self.position);
        self.position += 2;
        // Of the four bytes, `as i16` keeps the first two.
        i32::from(value as i16)
    }

    /// The value of a number instruction.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn number(&mut self, instruction: u8, operand: usize) -> i32 {
        match instruction {
            code::NUMBER => operand as i32,
            code::NUMBER_WIDE => (operand << 8) as i32 | i32::from(self.operand()),
            code::HUNDREDS => operand as i32 * 100,
            code::NUMBER_SHORT => self.word(),
            // Behind the last `data` value. It stays the next one, so every further `read` gives 0 too.
            code::END => {
                self.position -= 1;
                0
            }
            // `NUMBER_LONG`. In a damaged program it can be anything.
            _ => {
                let value = self.program.long(self.position);
                self.position += 4;
                value
            }
        }
    }

    /// The cell of a place: every fourth place is a slot of the running procedure, and the others are
    /// variables of the program.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn cell(&self, place: usize) -> usize {
        let quarter = place / 4;
        if place % 4 == 3 {
            self.frame + quarter
        } else {
            // Below this place are as many slots as there are complete quarters.
            place - quarter
        }
    }

    // ---- Memory. A cell that does not exist reads as 0 and swallows what is stored. ----

    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn place(&mut self, cell: usize) -> &mut i32 {
        match self.cells.get_mut(cell) {
            Some(place) => place,
            None => {
                self.nowhere = 0;
                &mut self.nowhere
            }
        }
    }

    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn push(&mut self, value: i32) {
        // A damaged program could push for ever. At the end of the memory nothing more fits.
        if let Some(place) = self.cells.get_mut(self.top) {
            *place = value;
            self.top += 1;
        }
    }

    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn pop(&mut self) -> i32 {
        // `saturating_sub` stays at 0 where an ordinary subtraction would fall below it.
        self.top = self.top.saturating_sub(1);
        *self.place(self.top)
    }

    // ---- Procedures ----

    /// The beginning of a procedure. It ends at `back`.
    fn call(&mut self, back: usize) {
        let size = code::Size::new(self.word());
        let frame = self.top.saturating_sub(size.arguments);
        if self.top + size.own + 2 + size.depth > self.cells.len() {
            // Too many procedures inside each other. This one is passed over and gives 0.
            self.top = frame;
            self.position = back;
            if size.gives_value {
                self.push(0);
            }
            return;
        }
        for _ in 0..size.own {
            self.push(0);
        }
        // Two more cells keep the way back.
        self.push(back as i32);
        self.push(self.frame as i32);
        self.frame = frame;
    }

    /// Back to where the procedure was called. Nothing else is on the stack between two statements, so
    /// the way back lies on top. The procedure's slots are gone.
    fn leave(&mut self) {
        let frame = self.pop();
        self.position = place_in_program(self.pop());
        self.top = self.frame;
        self.frame = place_in_program(frame);
    }

    // ---- The hardware ----

    fn device<D: Device>(&mut self, device: &mut D, function: Function) {
        let shape = shape(function);
        let first = self.top.saturating_sub(shape.arguments);
        let arguments = match self.cells.get(first..self.top) {
            Some(arguments) => arguments,
            None => &[],
        };
        let answer = ask(device, function, arguments, &self.program);
        self.top = first;
        if shape.gives_value {
            let value = match answer {
                Some(value) => value,
                None => self.program.stub(function),
            };
            self.push(value);
        }
    }
}

/// All modules of a firmware in one function, apart from the interpreter. Together the two would need more
/// registers than the smallest chips have, and the firmware would be larger.
#[inline(never)]
fn ask<D: Device>(device: &mut D, function: Function, arguments: &[i32], program: &Program) -> Option<i32> {
    device.call(function, arguments, program)
}

/// A position or a cell. In a damaged program it can be any number, and it is taken as one without a sign: whatever
/// lies behind the program reads as its end.
fn place_in_program(value: i32) -> usize {
    value as u32 as usize
}

/// A calculation with two values, or with one: then that is the right one, and [`left_of_one`] says what stands on
/// the left.
///
/// The translator uses this very function for calculations with fixed numbers, so `2 * 3` gives the
/// same result whether it is worked out on the PC or on the sensor.
#[cfg_attr(not(feature = "fast"), inline(never))]
pub fn calculate(instruction: u8, left: i32, right: i32) -> i32 {
    match instruction {
        code::OR => left | right,
        code::XOR => left ^ right,
        code::AND => left & right,
        code::ADD => left.wrapping_add(right),
        code::SUBTRACT | code::NOT | code::NEGATIVE => left.wrapping_sub(right),
        code::ABSOLUTE => right.wrapping_abs(),
        code::SIGN => right.signum(),
        code::MULTIPLY => left.wrapping_mul(right),
        code::DIVIDE | code::REMAINDER if right == 0 => 0,
        // Both cut the fraction off, and the remainder has the sign of the left number: -7 \ 2 is
        // -3, and -7 mod 2 is -1.
        code::DIVIDE => left.wrapping_div(right),
        code::REMAINDER => left.wrapping_rem(right),
        // The comparisons have one bit for each of the three possibilities.
        _ => {
            let bit = if left < right {
                0
            } else if left == right {
                1
            } else {
                2
            };
            // BASIC's truth: -1 has every bit set, so `not`, `and` and `or` work on conditions and on
            // bits alike. The wanted bit goes to the upper end and back, and on its way back it fills all others.
            i32::from(instruction) << (31 - bit) >> 31
        }
    }
}

/// The left value of a calculation that has only one: `-x` is `0 - x`, and `not x` is `-1 - x`. The others do not
/// look at it.
fn left_of_one(instruction: u8) -> i32 {
    match instruction {
        code::NOT => -1,
        _ => 0,
    }
}

/// A calculation with a single value, for the translator.
pub fn convert(instruction: u8, value: i32) -> i32 {
    calculate(instruction, left_of_one(instruction), value)
}
