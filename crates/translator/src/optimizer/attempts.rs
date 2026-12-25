//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! Changes that make one program shorter and another one longer. Each of them is tried, and stays if the whole program
//! gets shorter by it.

use super::effects::{self, comes_before, of_value, Effects};
use super::{new_label, shorten};
use crate::complaint::Place;
use crate::generator::generate;
use crate::tree::{Exchanges, Expression, Outline, Step, Variable};

/// Write procedures in the place of their calls, wherever that is shorter: a procedure that is called only once, or one
/// that is hardly longer than its call.
pub fn put_procedures_in_place(outline: &mut Outline) {
    let Some(mut size) = size_of(outline) else { return };
    // From the last one to the first: those that others call often stand further down.
    for procedure in (1..outline.parts.len()).rev() {
        let mut attempt = outline.clone();
        let Some(callers) = in_place(&mut attempt, procedure) else { continue };
        shorten(&mut attempt, &callers);
        if let Some(new) = size_of(&attempt) {
            if new < size {
                *outline = attempt;
                size = new;
            }
        }
    }
}

/// The most used variables and arrays have the smallest numbers, because the instructions with these are the shortest.
/// Which of them should be the very first also depends on what stands beside them: only for these there are bytes that
/// stand for two instructions, such as `x = 0`. So this exchanges the numbers of two of them, wherever that makes the
/// program shorter.
pub fn exchange_numbers(outline: &mut Outline) {
    let Some(mut size) = size_of(outline) else { return };
    let (variables, arrays) = (outline.variables.len(), outline.arrays.len());
    loop {
        let before = size;
        // The first 6 variables have bytes that stand for two instructions, and the first 12 have instructions of one
        // byte. For the arrays it is the first one, and the first 4.
        size = exchange(outline, |exchanges| &mut exchanges.variables, [6, 12], variables, size);
        size = exchange(outline, |exchanges| &mut exchanges.arrays, [1, 4], arrays, size);
        if size == before {
            return;
        }
    }
}

/// Try it with any two of them. Gives the new length of the program.
///
/// `list` is a function that finds the right list, so that this one works for variables and for arrays. `groups` says
/// where the second and the third group of numbers begin. Within a group all of them are worth the same.
fn exchange(
    outline: &mut Outline,
    list: fn(&mut Exchanges) -> &mut Vec<(usize, usize)>,
    groups: [usize; 2],
    count: usize,
    mut size: usize,
) -> usize {
    let [second, third] = groups;
    // What stands far behind is used so little that it would gain nothing.
    let count = count.min(third + 4);
    for one in 0..third.min(count) {
        let next_group = if one < second { second } else { third };
        for other in next_group..count {
            list(&mut outline.exchanges).push((one, other));
            match size_of(outline) {
                Some(new) if new < size => size = new,
                _ => {
                    list(&mut outline.exchanges).pop();
                }
            }
        }
    }
    size
}

/// The length of the finished program, without shared ends, because they take longer to find than all the rest. `None`
/// if there cannot be a program, because it is too large, for example.
fn size_of(outline: &Outline) -> Option<usize> {
    match generate(outline, false) {
        Ok(translation) => Some(translation.bytes.len()),
        Err(_) => None,
    }
}

/// Put a procedure in the place of all its calls. Gives the parts that called it, or `None` if that was not possible.
fn in_place(outline: &mut Outline, procedure: usize) -> Option<Vec<usize>> {
    if effects::calls_itself(outline, procedure) {
        return None;
    }
    // What a part does stays the same if a procedure stands in it instead of being called.
    let effects = effects::of_parts(outline);
    let mut callers = Vec::new();
    for part in 0..outline.parts.len() {
        // A step can hold several calls, so the search begins at the same place again.
        let mut index = 0;
        while index < outline.parts[part].steps.len() {
            match call_in(&outline.parts[part].steps[index].1, procedure, &effects) {
                Call::None => index += 1,
                Call::Buried => return None,
                Call::Found(arguments) => {
                    put_here(outline, part, index, procedure, arguments);
                    if callers.last() != Some(&part) {
                        callers.push(part);
                    }
                }
            }
        }
    }
    match callers.is_empty() {
        true => None,
        false => Some(callers),
    }
}

/// Whether a step calls a procedure, and with what.
enum Call {
    None,
    /// It does, and nothing in the step has to happen before the call.
    Found(Vec<Expression>),
    /// It does, but something else in the step comes first.
    Buried,
}

fn call_in(step: &Step, procedure: usize, effects: &[Effects]) -> Call {
    if let Step::Call(called, arguments) = step {
        if called + 1 == procedure {
            // The arguments could call it as well.
            return match arguments.iter().any(|argument| first_call(argument, procedure).is_some()) {
                true => Call::Buried,
                false => Call::Found(arguments.clone()),
            };
        }
    }
    for value in step.values() {
        if let Some(call) = first_call(value, procedure) {
            let Expression::Call(_, arguments) = call else { return Call::Buried };
            // What the step does before the call will come behind it.
            let mut before = Effects::default();
            for value in step.values() {
                if comes_before(value, call, effects, &mut before) {
                    break;
                }
            }
            return match before.can_swap_with(&of_value(call, effects)) {
                true => Call::Found(arguments.clone()),
                false => Call::Buried,
            };
        }
    }
    Call::None
}

/// The first call of a procedure in a calculation. Its arguments come before the call itself.
fn first_call(value: &Expression, procedure: usize) -> Option<&Expression> {
    for inner in value.inner() {
        if let Some(call) = first_call(inner, procedure) {
            return Some(call);
        }
    }
    match value {
        Expression::Call(called, _) if called + 1 == procedure => Some(value),
        _ => None,
    }
}

/// Copy the steps of a procedure to one of its calls.
fn put_here(outline: &mut Outline, part: usize, index: usize, procedure: usize, arguments: Vec<Expression>) {
    let body = outline.parts[procedure].clone();
    let place = outline.parts[part].steps[index].0;
    // Its variables become variables of the part that calls it.
    let mut variables = Vec::new();
    for name in &body.own {
        let name = format!("{}.{name}", body.name);
        variables.push(match part {
            0 => {
                outline.variables.push(name);
                Variable::Program(outline.variables.len() - 1)
            }
            _ => {
                outline.parts[part].own.push(name);
                Variable::Own(outline.parts[part].own.len() - 1)
            }
        });
    }
    let mut steps: Vec<(Place, Step)> = Vec::new();
    // The arguments get their values, and all other variables begin with 0, every time.
    let count = arguments.len();
    let values = arguments.iter().cloned().chain(std::iter::repeat(Expression::Number(0)));
    for (variable, value) in variables.iter().zip(values) {
        steps.push((place, Step::Set(*variable, value)));
    }
    let first_label = new_label(&outline.parts[part].steps);
    let exit = first_label + new_label(&body.steps);
    // The result, if there is one, stands behind the arguments.
    let result = if body.gives_value { variables.get(count).copied() } else { None };
    for (place, step) in &body.steps {
        let mut step = step.clone();
        for value in step.values_mut() {
            rename(value, &variables);
        }
        let step = match step {
            Step::Label(label) => Step::Label(first_label + label),
            Step::Jump(label) => Step::Jump(first_label + label),
            Step::JumpIf(condition, wanted, label) => Step::JumpIf(condition, wanted, first_label + label),
            Step::Next(variable, limit, label) => Step::Next(renamed(variable, &variables), limit, first_label + label),
            Step::Set(variable, value) => Step::Set(renamed(variable, &variables), value),
            Step::Leave(value) => {
                if let (Some(result), Some(value)) = (result, value) {
                    steps.push((*place, Step::Set(result, value)));
                }
                Step::Jump(exit)
            }
            step => step,
        };
        steps.push((*place, step));
    }
    steps.push((place, Step::Label(exit)));

    // The step that called it: nothing is left of a statement, and a calculation takes the result.
    let caller = &mut outline.parts[part].steps[index].1;
    let is_statement = matches!(caller, Step::Call(called, _) if *called + 1 == procedure);
    if !is_statement {
        let call = Expression::Call(procedure - 1, arguments);
        let result = result.map_or(Expression::Number(0), Expression::Variable);
        for value in caller.values_mut() {
            if value.replace(&call, &result) {
                break;
            }
        }
    }
    let end = if is_statement { index + 1 } else { index };
    outline.parts[part].steps.splice(index..end, steps);
}

/// The variable of the caller that stands for one of the procedure.
fn renamed(variable: Variable, variables: &[Variable]) -> Variable {
    match variable {
        Variable::Own(number) => variables[number],
        Variable::Program(_) => variable,
    }
}

fn rename(value: &mut Expression, variables: &[Variable]) {
    if let Expression::Variable(variable) = value {
        *variable = renamed(*variable, variables);
    }
    for inner in value.inner_mut() {
        rename(inner, variables);
    }
}
