//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The generator turns the steps of a program into instructions, and builds the program file.
//!
//! What a program does not use is left out: procedures that nobody calls, such as those of an included
//! file, and variables, arrays and `data` that nothing touches. What is used most gets the first number,
//! because the instructions with small numbers are shorter: variables, arrays and device functions.

use crate::assembler::{data_value, number, with_operand, Assembler, LimitByte};
use crate::complaint::{complaint, Complaint, Place};
use crate::tree::{opposite, Expression, Label, Limit, Outline, Part, Step, Variable};
use crate::Translation;
use mote_machine::function::Description;
use mote_machine::instruction as code;
use mote_machine::program;
use std::collections::{HashMap, HashSet};

/// How often something is used, and which number it gets in the program file.
#[derive(Clone, Default)]
struct Use {
    count: usize,
    number: usize,
}

/// What is known about a part once its instructions are written.
#[derive(Clone, Default)]
struct Measured {
    /// The cells its calculations need at most.
    deepest: usize,
    /// How many variables of its own it has, without the arguments.
    own: usize,
    /// The procedures it calls, and the cells in use at that moment.
    calls: Vec<(usize, usize)>,
}

struct Generator<'a> {
    outline: &'a Outline,
    assembler: Assembler,
    variables: Vec<Use>,
    arrays: Vec<Use>,
    /// The device functions, in the order of the program's table.
    functions: Vec<&'static Description>,
    /// Whether anything reads `data` values. Without that, a `restore` has nothing to do.
    reads_data: bool,
    /// The own variables of the part that is being written.
    own: Vec<Use>,
    /// In the assembler, the first labels are the beginnings of the parts, the next ones are the data
    /// values, which begin at this number,
    first_value: usize,
    /// and then come the labels of each part, which count from 0 in every part. Those of the part that
    /// is being written begin here.
    first_label: usize,
    /// The labels of this part that stand further up. A jump to one of them goes back.
    passed: HashSet<Label>,
    /// Cells in use at the moment.
    depth: usize,
    measured: Measured,
}

/// The assembler's first labels are the beginnings of the parts.
fn part_label(part: usize) -> usize {
    part
}

pub fn generate(outline: &Outline) -> Result<Translation, Complaint> {
    let start = Place { file: 0, line: 1 };
    let steps: Vec<Vec<(Place, Step)>> = outline.parts.iter().map(|part| clean(&part.steps)).collect();
    let used_parts = used_parts(&steps);

    let mut generator = Generator {
        outline,
        assembler: Assembler::default(),
        variables: vec![Use::default(); outline.variables.len()],
        arrays: vec![Use::default(); outline.arrays.len()],
        functions: Vec::new(),
        reads_data: false,
        own: Vec::new(),
        first_value: outline.parts.len(),
        first_label: outline.parts.len() + outline.data.len() + 1,
        passed: HashSet::new(),
        depth: 0,
        measured: Measured::default(),
    };
    // The device functions, each with the number of its uses.
    let mut functions: Vec<(&'static Description, usize)> = Vec::new();
    for part in &used_parts {
        for (_, step) in &steps[*part] {
            each_value(step, &mut |expression| match expression {
                Expression::Variable(Variable::Program(number)) => generator.variables[*number].count += 1,
                Expression::Element(number, _) => generator.arrays[*number].count += 1,
                Expression::Device(description, _) => count_function(&mut functions, description),
                Expression::Read => generator.reads_data = true,
                _ => {}
            });
        }
    }

    // The most used variables first.
    let order = give_numbers(&mut generator.variables, 0);
    if order.len() > code::VARIABLES {
        let (count, limit) = (order.len(), code::VARIABLES);
        return Err(complaint(start, format!("the program has {count} variables, and {limit} is the limit")));
    }

    // The table: arrays, device functions, stubs.
    let mut cells = order.len();
    let mut table: Vec<u16> = Vec::new();
    for number in give_numbers(&mut generator.arrays, 0) {
        let count = outline.arrays[number];
        // Too large a number is noticed below, so here it may be cut off.
        table.extend([cells as u16, count as u16]);
        cells += count;
    }
    if cells > usize::from(u16::MAX) {
        return Err(complaint(start, "the arrays are too large"));
    }
    let first_function = table.len();
    // Those with an answer of their own come first, because the table has no line for the answer 0.
    functions.sort_by_key(|(description, count)| (stub_of(description, outline) == 0, std::cmp::Reverse(*count)));
    generator.functions = functions.iter().map(|(description, _)| *description).collect();
    table.extend(generator.functions.iter().map(|description| line_of(description)));
    let first_stub = table.len();
    for description in &generator.functions {
        match stub_of(description, outline) {
            0 => break,
            // Two bytes hold it, and `as u16` keeps them as they are.
            answer => table.push(answer as u16),
        }
    }
    if table.len() > program::LINES {
        return Err(complaint(start, "the program uses too many arrays and device functions"));
    }

    // Only a program with `data` values has to know where they are.
    let first_value = generator.first_value;
    if generator.reads_data {
        generator.assembler.bytes(&[code::RESTORE]);
        generator.assembler.address(first_value);
    }

    let mut measured = vec![Measured::default(); outline.parts.len()];
    for part in &used_parts {
        measured[*part] = generator.part(*part, &steps[*part])?;
    }
    let mut recursive = false;
    let mut known = vec![None; outline.parts.len()];
    let stack = stack_of(0, &measured, outline, &mut Vec::new(), &mut known, &mut recursive);
    // One byte holds this number, and also the part of it that belongs to a single procedure.
    let Ok(stack) = u8::try_from(stack) else {
        return Err(complaint(start, "the calculations and procedures hold more than 255 values at once"));
    };

    // The data values come behind the instructions, in the form of number instructions.
    if generator.reads_data {
        for (index, value) in outline.data.iter().enumerate() {
            generator.assembler.label(first_value + index);
            generator.assembler.bytes(&data_value(*value));
        }
        // `restore` may also lead behind the last value.
        generator.assembler.label(first_value + outline.data.len());
        generator.assembler.bytes(&[code::END]);
    }

    // Now the file, in the order described in `mote_machine::program`.
    let first_instruction = program::HEADER + table.len() * program::LINE;
    let too_large = complaint(start, "the program is too large");
    let assembled = match generator.assembler.finish(first_instruction) {
        Some(assembled) => assembled,
        None => return Err(too_large),
    };
    let length = first_instruction + assembled.bytes.len() + program::CHECKSUM;
    if length > usize::from(u16::MAX) {
        return Err(too_large);
    }

    let mut bytes = Vec::with_capacity(length);
    bytes.extend([program::LETTER, program::VERSION]);
    bytes.extend((length as u16).to_le_bytes());
    bytes.extend((cells as u16).to_le_bytes());
    bytes.extend([stack, first_function as u8, first_stub as u8, table.len() as u8]);
    for line in table {
        bytes.extend(line.to_le_bytes());
    }
    bytes.extend(assembled.bytes);
    let checksum = program::checksum(&bytes);
    bytes.extend(checksum.to_le_bytes());

    let procedures = used_parts
        .iter()
        .skip(1)
        .map(|part| (assembled.labels.position(part_label(*part)), outline.parts[*part].name.clone()))
        .collect();
    Ok(Translation {
        bytes,
        files: Vec::new(),
        lines: assembled.lines,
        variables: order.iter().map(|number| outline.variables[*number].clone()).collect(),
        procedures,
        recursive,
        warnings: Vec::new(),
    })
}

/// Count one more use of a device function.
fn count_function(functions: &mut Vec<(&'static Description, usize)>, used: &'static Description) {
    for (description, count) in functions.iter_mut() {
        if description.function == used.function {
            *count += 1;
            return;
        }
    }
    functions.push((used, 1));
}

/// A device function's line in the table: the module in the lower byte, the shape in the upper one.
fn line_of(description: &Description) -> u16 {
    let arguments = (description.arguments.len() as u8) << program::ARGUMENTS_SHIFT;
    let gives_value = if description.gives_value { program::GIVES_VALUE } else { 0 };
    u16::from_le_bytes([description.function.module, description.function.number | arguments | gives_value])
}

/// The answer for a missing device function: the last `'$stub:` counts, and 0 is the usual one.
fn stub_of(description: &Description, outline: &Outline) -> i32 {
    let mut answer = 0;
    for (wanted, value) in &outline.stubs {
        if wanted.function == description.function {
            answer = *value;
        }
    }
    answer
}

/// Give numbers to everything that is used, beginning with `first`: the most used one first. Gives
/// the list of what got a number, in that order.
fn give_numbers(uses: &mut [Use], first: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (first..uses.len()).filter(|index| uses[*index].count > 0).collect();
    // Equal counts keep their order, so the same program always gives the same bytes.
    order.sort_by_key(|index| std::cmp::Reverse(uses[*index].count));
    for (number, index) in order.iter().enumerate() {
        uses[*index].number = first + number;
    }
    order
}

// ---- Leaving out what never runs ----

/// Leave out steps that no path leads to, labels that no jump uses, and jumps that go nowhere.
fn clean(steps: &[(Place, Step)]) -> Vec<(Place, Step)> {
    let mut steps: Vec<(Place, Step)> = steps.iter().filter_map(settle).collect();
    // One round can make more superfluous: without the jump, its label is not needed either.
    loop {
        let before = steps.len();
        steps = without_unreachable(steps);
        steps = without_useless_jumps(steps);
        if steps.len() == before {
            return steps;
        }
    }
}

/// A condition that is a fixed number decides now: the jump always happens, or never.
fn settle(step: &(Place, Step)) -> Option<(Place, Step)> {
    match step {
        (place, Step::JumpIf(Expression::Number(number), wanted, label)) => {
            if (*number != 0) == *wanted {
                Some((*place, Step::Jump(*label)))
            } else {
                None
            }
        }
        _ => Some(step.clone()),
    }
}

/// The label a step can jump to.
fn target(step: &Step) -> Option<Label> {
    match step {
        Step::Jump(label) | Step::JumpIf(_, _, label) | Step::Next(_, _, label) | Step::Gosub(label) => Some(*label),
        _ => None,
    }
}

/// Follow all paths from the first step on, and keep only what lies on them.
fn without_unreachable(steps: Vec<(Place, Step)>) -> Vec<(Place, Step)> {
    let mut labels: HashMap<Label, usize> = HashMap::new();
    for (index, (_, step)) in steps.iter().enumerate() {
        if let Step::Label(label) = step {
            labels.insert(*label, index);
        }
    }
    let mut reached = vec![false; steps.len()];
    let mut waiting = vec![0];
    while let Some(index) = waiting.pop() {
        match steps.get(index) {
            Some(_) if reached[index] => continue,
            Some((_, step)) => {
                reached[index] = true;
                waiting.extend(target(step).and_then(|label| labels.get(&label)));
                // `return` is not in this list: without a `gosub` the program goes on behind it.
                if !matches!(step, Step::Jump(_) | Step::Leave(_) | Step::End) {
                    waiting.push(index + 1);
                }
            }
            None => {}
        }
    }
    steps.into_iter().zip(reached).filter(|(_, reached)| *reached).map(|(step, _)| step).collect()
}

/// Leave out jumps that can be spared, and then the labels that no jump uses.
fn without_useless_jumps(steps: Vec<(Place, Step)>) -> Vec<(Place, Step)> {
    let mut kept: Vec<(Place, Step)> = Vec::new();
    for (place, step) in steps {
        if let Step::Label(label) = step {
            spare_jump(&mut kept, label);
        }
        kept.push((place, step));
    }
    let wanted: HashSet<Label> = kept.iter().filter_map(|(_, step)| target(step)).collect();
    kept.retain(|(_, step)| !matches!(step, Step::Label(label) if !wanted.contains(label)));
    kept
}

/// See whether a jump right in front of this label can be spared. Other labels may stand between them.
fn spare_jump(kept: &mut Vec<(Place, Step)>, label: Label) {
    let mut end = kept.len();
    while end > 0 && matches!(kept[end - 1].1, Step::Label(_)) {
        end -= 1;
    }
    let far = match kept[..end].last() {
        // A jump to the place right behind it does nothing.
        Some((_, Step::Jump(target))) if *target == label => {
            kept.remove(end - 1);
            return;
        }
        Some((_, Step::Jump(target))) => *target,
        _ => return,
    };
    // `if x then exit do` is "if not x, jump over the next step" and "jump to the end of the loop". One
    // jump does the same: "if x, jump to the end of the loop".
    if end < 2 {
        return;
    }
    if let (_, Step::JumpIf(_, wanted, near)) = &mut kept[end - 2] {
        if *near == label {
            *wanted = !*wanted;
            *near = far;
            kept.remove(end - 1);
        }
    }
}

/// The main program, and every procedure that is called from there, directly or through others.
fn used_parts(steps: &[Vec<(Place, Step)>]) -> Vec<usize> {
    let mut used = vec![0];
    let mut next = 0;
    // The list grows while the loop walks through it.
    while next < used.len() {
        let part = used[next];
        for (_, step) in &steps[part] {
            let mut called = Vec::new();
            if let Step::Call(number, _) = step {
                called.push(*number);
            }
            each_value(step, &mut |expression| {
                if let Expression::Call(number, _) = expression {
                    called.push(*number);
                }
            });
            for number in called {
                // Part 0 is the main program, so procedure 0 is part 1.
                if !used.contains(&(number + 1)) {
                    used.push(number + 1);
                }
            }
        }
        next += 1;
    }
    used
}

/// Look at every value in a step, the inner ones included. A variable that gets a value counts too.
///
/// `dyn FnMut` is a function that the caller brings along and that may change the caller's variables.
fn each_value(step: &Step, look: &mut dyn FnMut(&Expression)) {
    match step {
        Step::JumpIf(value, _, _) | Step::Leave(Some(value)) => each_inner(value, look),
        Step::Set(variable, value) => {
            look(&Expression::Variable(*variable));
            each_inner(value, look);
        }
        Step::SetElement(array, index, value) => {
            each_inner(&Expression::Element(*array, Box::new(index.clone())), look);
            each_inner(value, look);
        }
        Step::Next(variable, limit, _) => {
            look(&Expression::Variable(*variable));
            if let Limit::Variable(limit) = limit {
                look(&Expression::Variable(*limit));
            }
        }
        Step::Call(_, arguments) => {
            for argument in arguments {
                each_inner(argument, look);
            }
        }
        // As if it were a calculation, so that whoever looks finds all device functions in one place.
        Step::Device(description, arguments) => {
            each_inner(&Expression::Device(description, arguments.clone()), look);
        }
        Step::Label(_) | Step::Jump(_) | Step::Gosub(_) | Step::Return | Step::Restore(_) => {}
        Step::Leave(None) | Step::End => {}
    }
}

fn each_inner(expression: &Expression, look: &mut dyn FnMut(&Expression)) {
    look(expression);
    match expression {
        Expression::Element(_, value) | Expression::One(_, value) => each_inner(value, look),
        Expression::Call(_, arguments) | Expression::Device(_, arguments) => {
            for argument in arguments {
                each_inner(argument, look);
            }
        }
        Expression::Two(_, left, right) => {
            each_inner(left, look);
            each_inner(right, look);
        }
        Expression::Number(_) | Expression::Text(_) | Expression::Variable(_) | Expression::Read => {}
    }
}

/// The cells a part needs on the stack, including those of the procedures it calls. A procedure that
/// calls itself is counted once.
///
/// `path` holds the parts that wait for this one, and `known` the results so far. Without them, a program
/// whose procedures call each other in many layers would be measured again and again.
fn stack_of(
    part: usize,
    measured: &[Measured],
    outline: &Outline,
    path: &mut Vec<usize>,
    known: &mut Vec<Option<usize>>,
    recursive: &mut bool,
) -> usize {
    if path.contains(&part) {
        *recursive = true;
        return 0;
    }
    if let Some(needed) = known[part] {
        return needed;
    }
    // Find out whether the calls below lead back to a part that waits. Such a result is not the whole
    // truth about this part, so it is not kept.
    let recursive_before = std::mem::take(recursive);
    path.push(part);
    let mut needed = measured[part].deepest;
    for (called, depth) in &measured[part].calls {
        // The arguments, the own variables, and two cells for the way back.
        let frame = outline.parts[*called].arguments + measured[*called].own + 2;
        needed = needed.max(depth + frame + stack_of(*called, measured, outline, path, known, recursive));
    }
    path.pop();
    if !*recursive {
        known[part] = Some(needed);
    }
    *recursive |= recursive_before;
    needed
}

// ---- Writing instructions ----

impl Generator<'_> {
    /// Write one part of the program.
    fn part(&mut self, number: usize, steps: &[(Place, Step)]) -> Result<Measured, Complaint> {
        // `outline` is only borrowed, so this does not keep `self` busy.
        let outline = self.outline;
        let part: &Part = &outline.parts[number];
        self.depth = 0;
        self.measured = Measured::default();
        self.passed.clear();
        self.own = vec![Use::default(); part.own.len()];
        for (_, step) in steps {
            let own = &mut self.own;
            each_value(step, &mut |expression| {
                if let Expression::Variable(Variable::Own(number)) = expression {
                    own[*number].count += 1;
                }
            });
        }
        // The arguments keep their places, the other variables follow.
        for (index, argument) in self.own.iter_mut().enumerate().take(part.arguments) {
            argument.number = index;
        }
        self.measured.own = give_numbers(&mut self.own, part.arguments).len();
        let place = match steps.first() {
            Some((place, _)) => *place,
            None => Place::default(),
        };
        if part.arguments + self.measured.own > code::SLOTS {
            let (name, limit) = (&part.name, code::SLOTS);
            return Err(complaint(place, format!("`{name}` has more than {limit} parameters and variables")));
        }

        self.assembler.label(part_label(number));
        // A procedure begins with three bytes about its size. How deep its calculations go is only known
        // at the end.
        let shape = if number > 0 { Some(self.assembler.reserve(3)) } else { None };
        let mut current = None;
        let mut labels = 0;
        for (place, step) in steps {
            if current != Some(*place) {
                self.assembler.line(*place);
                current = Some(*place);
            }
            if let Step::Label(label) = step {
                labels = labels.max(*label + 1);
            }
            self.step(step);
        }
        self.first_label += labels;
        if let Some(reserved) = shape {
            let arguments = part.arguments as u8 | if part.gives_value { code::GIVES_VALUE } else { 0 };
            // More than 255 cells are noticed when the whole stack is measured.
            let bytes = [arguments, self.measured.own as u8, self.measured.deepest as u8];
            self.assembler.fill(reserved, &bytes);
        }
        Ok(std::mem::take(&mut self.measured))
    }

    fn push(&mut self) {
        self.depth += 1;
        self.measured.deepest = self.measured.deepest.max(self.depth);
    }

    fn pop(&mut self, count: usize) {
        self.depth -= count;
    }

    /// The byte that names a variable in the instructions.
    fn place(&self, variable: Variable) -> u8 {
        let place = match variable {
            Variable::Program(number) => code::place_of_variable(self.variables[number].number),
            Variable::Own(number) => code::place_of_slot(self.own[number].number),
        };
        place as u8
    }

    /// Write an instruction with its operand.
    fn instruction(&mut self, instruction: u8, operand: u8) {
        self.assembler.bytes(&with_operand(instruction, operand));
    }

    fn step(&mut self, step: &Step) {
        match step {
            Step::Label(label) => {
                self.passed.insert(*label);
                self.assembler.label(self.first_label + label);
            }
            Step::Jump(label) => self.assembler.jump(code::JUMP, self.first_label + label),
            Step::JumpIf(condition, wanted, label) => {
                let (condition, mut wanted) = without_zero(condition, *wanted);
                // Forward, `JUMP_ZERO` is the shortest one, and back it is `JUMP_NOT_ZERO`. Often the
                // opposite condition is as long as this one, and then the program can choose.
                let shortest = self.passed.contains(label);
                let turned = if wanted == shortest { None } else { opposite(condition) };
                match turned {
                    Some(turned) => {
                        self.value(&turned);
                        wanted = shortest;
                    }
                    None => self.value(condition),
                }
                self.pop(1);
                let instruction = if wanted { code::JUMP_NOT_ZERO } else { code::JUMP_ZERO };
                self.assembler.jump(instruction, self.first_label + label);
            }
            Step::Set(variable, value) => {
                let place = self.place(*variable);
                match (value, amount_added(*variable, value)) {
                    (Expression::Number(0), _) => self.instruction(code::CLEAR, place),
                    (_, Some(1)) => self.instruction(code::ADD_ONE, place),
                    (_, Some(amount)) => {
                        self.instruction(code::INCREASE, place);
                        self.assembler.bytes(&[amount as u8]);
                    }
                    (_, None) => {
                        self.value(value);
                        self.pop(1);
                        self.instruction(code::STORE, place);
                    }
                }
            }
            Step::SetElement(array, index, value) => {
                // The value comes first, then the index. If both call functions, the order matters, and
                // this is FreeBASIC's.
                self.value(value);
                self.value(index);
                self.pop(2);
                self.instruction(code::ELEMENT, self.arrays[*array].number as u8 * 2 + 1);
            }
            Step::Next(variable, limit, label) => {
                let limit = match limit {
                    Limit::Number(number) => LimitByte::Number(*number),
                    Limit::Variable(variable) => LimitByte::Place(self.place(*variable)),
                };
                // The long form calculates with two cells.
                self.push();
                self.push();
                self.pop(2);
                self.assembler.next(self.place(*variable), limit, self.first_label + label);
            }
            Step::Gosub(label) => self.assembler.far(code::GOSUB, self.first_label + label),
            Step::Return => self.assembler.bytes(&[code::RETURN]),
            Step::Call(procedure, arguments) => self.call(*procedure, arguments),
            Step::Device(description, arguments) => self.device(description, arguments),
            // Nothing reads, so nothing has to be found.
            Step::Restore(_) if !self.reads_data => {}
            Step::Restore(item) => {
                self.assembler.bytes(&[code::RESTORE]);
                self.assembler.address(self.first_value + item);
            }
            Step::Leave(None) => self.assembler.bytes(&[code::LEAVE]),
            Step::Leave(Some(value)) => {
                self.value(value);
                self.pop(1);
                self.assembler.bytes(&[code::LEAVE_WITH_VALUE]);
            }
            Step::End => self.assembler.bytes(&[code::END]),
        }
    }

    /// Write a calculation. Its result is then one more cell on the stack.
    fn value(&mut self, expression: &Expression) {
        match expression {
            Expression::Number(value) => {
                self.assembler.bytes(&number(*value));
                self.push();
            }
            Expression::Text(text) => {
                self.instruction(code::TEXT, text.len() as u8);
                self.assembler.bytes(text.as_bytes());
                self.push();
            }
            Expression::Variable(variable) => {
                self.instruction(code::LOAD, self.place(*variable));
                self.push();
            }
            Expression::Element(array, index) => {
                self.value(index);
                self.instruction(code::ELEMENT, self.arrays[*array].number as u8 * 2);
            }
            Expression::Read => {
                self.assembler.bytes(&[code::READ]);
                self.push();
            }
            Expression::Call(procedure, arguments) => {
                self.call(*procedure, arguments);
                self.push();
            }
            Expression::Device(description, arguments) => {
                self.device(description, arguments);
                self.push();
            }
            Expression::One(instruction, value) => {
                self.value(value);
                self.assembler.bytes(&[*instruction]);
            }
            Expression::Two(instruction, left, right) => {
                self.value(left);
                self.value(right);
                self.pop(1);
                self.assembler.bytes(&[*instruction]);
            }
        }
    }

    fn call(&mut self, procedure: usize, arguments: &[Expression]) {
        self.measured.calls.push((procedure + 1, self.depth));
        for argument in arguments {
            self.value(argument);
        }
        self.pop(arguments.len());
        self.assembler.far(code::CALL, part_label(procedure + 1));
    }

    fn device(&mut self, description: &'static Description, arguments: &[Expression]) {
        debug_assert!(arguments.len() == description.arguments.len());
        for argument in arguments {
            self.value(argument);
        }
        self.pop(arguments.len());
        // All of them were counted before, so this one is in the table.
        let index = self.functions.iter().position(|function| function.function == description.function);
        self.instruction(code::DEVICE, index.unwrap_or(0) as u8);
    }
}

/// `x <> 0` asks the same as `x`, and `x = 0` the opposite. Both comparisons can be left out.
fn without_zero(condition: &Expression, wanted: bool) -> (&Expression, bool) {
    match condition {
        Expression::Two(code::NOT_EQUAL, value, zero) if **zero == Expression::Number(0) => without_zero(value, wanted),
        Expression::Two(code::EQUAL, value, zero) if **zero == Expression::Number(0) => without_zero(value, !wanted),
        _ => (condition, wanted),
    }
}

/// For `x = x + 5`, `x = 5 + x` and `x = x - 5` the number that is added, if it is a small one.
fn amount_added(variable: Variable, value: &Expression) -> Option<i8> {
    let (instruction, left, right) = match value {
        Expression::Two(instruction, left, right) => (*instruction, left.as_ref(), right.as_ref()),
        _ => return None,
    };
    let itself = Expression::Variable(variable);
    let amount = match (instruction, left, right) {
        (code::ADD, left, Expression::Number(amount)) if *left == itself => *amount,
        (code::ADD, Expression::Number(amount), right) if *right == itself => *amount,
        (code::SUBTRACT, left, Expression::Number(amount)) if *left == itself => amount.wrapping_neg(),
        _ => return None,
    };
    match i8::try_from(amount) {
        Ok(amount) => Some(amount),
        Err(_) => None,
    }
}
