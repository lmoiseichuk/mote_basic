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
use core::cmp::Ordering;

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
    /// The first free cell of the stack.
    top: usize,
    /// The first slot of the running procedure.
    frame: usize,
    /// The next `data` value.
    data: usize,
    /// Where the waiting `gosub`s go on, the newest first. 0 means nothing.
    returns: [u16; RETURNS],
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
            top: program.cells(),
            frame: 0,
            // A program with data values goes to the first one before it reads. Here is nothing.
            data: program.length(),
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
        let (instruction, operand) = self.instruction();
        if instruction == code::DEVICE {
            self.device(device, operand as Function);
            return true;
        }
        // Many instructions take a value from the stack. It is taken here, for all of them.
        let taken = match instruction {
            code::STORE.. => self.pop(),
            _ => 0,
        };
        // Every branch below either gives the value to put on the stack, or returns.
        let value = match instruction {
            code::NUMBER | code::HUNDREDS | code::NUMBER_SHORT | code::NUMBER_LONG => self.number(instruction, operand),
            code::LOAD => self.load(self.cell(operand)),
            // `CLEAR` has taken nothing, which is 0.
            code::STORE | code::CLEAR => {
                self.store(self.cell(operand), taken);
                return true;
            }
            code::NEXT_PLACE..=code::ADD_ONE => {
                self.increase(instruction, operand);
                return true;
            }
            code::TEXT => {
                let position = self.position;
                self.position += operand;
                (position | operand << 16) as i32
            }
            code::ELEMENT => {
                let cell = self.program.element(operand / 2, taken);
                if operand % 2 != 0 {
                    let value = self.pop();
                    self.store(cell, value);
                    return true;
                }
                self.load(cell)
            }

            code::JUMP
            | code::JUMP_LONG
            | code::JUMP_ZERO
            | code::JUMP_ZERO_LONG
            | code::JUMP_NOT_ZERO
            | code::JUMP_NOT_ZERO_LONG => {
                let distance = match instruction {
                    code::JUMP_ZERO => operand as i32,
                    // An odd number has two bytes of distance.
                    _ => self.operands(1 + usize::from(instruction % 2)),
                };
                let wanted = match instruction {
                    code::JUMP_NOT_ZERO | code::JUMP_NOT_ZERO_LONG => taken != 0,
                    // `JUMP` has taken nothing, which is 0, so it always jumps.
                    _ => taken == 0,
                };
                if wanted {
                    self.jump(distance);
                }
                return true;
            }

            code::GOSUB => {
                let distance = self.operands(2);
                // The new one goes to the front, every other one moves on, and the last one is lost.
                let mut moving = self.position as u16;
                for place in &mut self.returns {
                    core::mem::swap(place, &mut moving);
                }
                self.jump(distance);
                return true;
            }
            code::RETURN => {
                let mut moving = 0;
                for place in self.returns.iter_mut().rev() {
                    core::mem::swap(place, &mut moving);
                }
                if moving != 0 {
                    self.position = usize::from(moving);
                }
                return true;
            }
            code::CALL => {
                self.call();
                return true;
            }
            code::LEAVE | code::LEAVE_WITH_VALUE => {
                self.leave();
                if instruction == code::LEAVE {
                    return true;
                }
                taken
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
                let (instruction, operand) = self.instruction();
                let value = self.number(instruction, operand);
                core::mem::swap(&mut self.position, &mut self.data);
                value
            }
            code::RESTORE => {
                self.data = place_in_program(self.operands(2));
                return true;
            }

            code::NOT..=code::SIGN => convert(instruction, taken),
            code::OR..=code::GREATER_OR_EQUAL => calculate(instruction, self.pop(), taken),

            // There is no such instruction.
            _ => return true,
        };
        self.push(value);
        true
    }

    /// The next instruction and its operand, from its short or its long form. Without an operand it is 0.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn instruction(&mut self) -> (u8, usize) {
        let byte = self.operand();
        let (instruction, operand) = match byte {
            code::SHORT.. => code::from_short(byte),
            code::NEXT_PLACE..=code::DEVICE => (byte, self.operand()),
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

    /// An operand of 1, 2 or 4 bytes, as a number with a sign.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn operands(&mut self, count: usize) -> i32 {
        let value = self.program.long(self.position);
        self.position += count;
        // Move the wanted bytes to the upper end and back. Moving back copies the sign along.
        let unwanted = 32 - 8 * count as u32;
        value << unwanted >> unwanted
    }

    /// The value of a number instruction. Anything else, such as the END behind the data values, is
    /// no number: it gives 0 and stays the next one.
    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn number(&mut self, instruction: u8, operand: usize) -> i32 {
        match instruction {
            code::NUMBER => operand as i32,
            code::HUNDREDS => operand as i32 * 100,
            code::NUMBER_SHORT => self.operands(2),
            code::NUMBER_LONG => self.operands(4),
            _ => {
                self.position -= 1;
                0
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
    fn load(&self, cell: usize) -> i32 {
        match self.cells.get(cell) {
            Some(value) => *value,
            None => 0,
        }
    }

    #[cfg_attr(not(feature = "fast"), inline(never))]
    fn store(&mut self, cell: usize, value: i32) {
        if let Some(place) = self.cells.get_mut(cell) {
            *place = value;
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
        match self.cells.get(self.top) {
            Some(value) => *value,
            None => 0,
        }
    }

    fn jump(&mut self, distance: i32) {
        self.position = place_in_program((self.position as i32).wrapping_add(distance));
    }

    /// `x = x + 5`, `x = x + 1`, and the end of a `for` loop.
    fn increase(&mut self, instruction: u8, place: usize) {
        let amount = match instruction {
            code::INCREASE => self.operands(1),
            _ => 1,
        };
        let cell = self.cell(place);
        // `wrapping_add` starts again at the other end when the number grows too large.
        let value = self.load(cell).wrapping_add(amount);
        self.store(cell, value);
        let limit = match instruction {
            code::NEXT_NUMBER => self.operands(1),
            code::NEXT_PLACE => {
                let place = usize::from(self.operand());
                self.load(self.cell(place))
            }
            _ => return,
        };
        let distance = i32::from(self.operand());
        if value <= limit {
            self.jump(-distance);
        }
    }

    // ---- Procedures ----

    fn call(&mut self) {
        let distance = self.operands(2);
        let back = self.position;
        self.jump(distance);
        // The three bytes at the beginning of the procedure.
        let shape = self.operand();
        let own = usize::from(self.operand());
        let depth = usize::from(self.operand());
        let arguments = usize::from(shape & !code::GIVES_VALUE);
        let frame = self.top.saturating_sub(arguments);
        if self.top + own + 2 + depth > self.cells.len() {
            // Too many procedures inside each other. This one is passed over and gives 0.
            self.top = frame;
            self.position = back;
            if shape & code::GIVES_VALUE != 0 {
                self.push(0);
            }
            return;
        }
        for _ in 0..own {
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

/// Positions and cells are numbers from 0 to 65535. Cutting off everything above keeps a damaged
/// program from calculating with numbers that no longer fit, and whatever lies behind the program
/// reads as its end.
fn place_in_program(value: i32) -> usize {
    usize::from(value as u16)
}

/// A calculation with two values.
///
/// The translator uses this very function for calculations with fixed numbers, so `2 * 3` gives the
/// same result whether it is worked out on the PC or on the sensor.
pub fn calculate(instruction: u8, left: i32, right: i32) -> i32 {
    match instruction {
        code::OR => left | right,
        code::XOR => left ^ right,
        code::AND => left & right,
        code::ADD => left.wrapping_add(right),
        code::SUBTRACT => left.wrapping_sub(right),
        code::MULTIPLY => left.wrapping_mul(right),
        // Both cut the fraction off, and the remainder has the sign of the left number: -7 \ 2 is
        // -3, and -7 mod 2 is -1.
        code::DIVIDE => match right {
            0 => 0,
            _ => left.wrapping_div(right),
        },
        code::REMAINDER => match right {
            0 => 0,
            _ => left.wrapping_rem(right),
        },
        // The comparisons have one bit for each of the three possibilities.
        _ => {
            let relation = match left.cmp(&right) {
                Ordering::Less => 1,
                Ordering::Equal => 2,
                Ordering::Greater => 4,
            };
            // BASIC's truth: -1 has every bit set, so `not`, `and` and `or` work on conditions and on
            // bits alike.
            if instruction & relation != 0 {
                -1
            } else {
                0
            }
        }
    }
}

/// A calculation with one value.
pub fn convert(instruction: u8, value: i32) -> i32 {
    match instruction {
        code::NOT => !value,
        code::NEGATIVE => value.wrapping_neg(),
        code::ABSOLUTE => value.wrapping_abs(),
        _ => value.signum(),
    }
}
