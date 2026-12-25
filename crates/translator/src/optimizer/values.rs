//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! What variables hold, and variables that can be spared.

use super::effects::{of_step, of_value, without_inner, Effects};
use super::paths::ways;
use crate::assembler::number;
use crate::complaint::Place;
use crate::generator::{length, length_of_value};
use crate::tree::{one, two, Expression, Outline, Step, Variable};
use mote_machine::instruction as code;
use std::collections::{HashMap, HashSet};

// ---- What is known ----

/// What is known about some variables at one place of the program: a variable holds a fixed number, or the same as
/// another variable.
type Known = HashMap<Variable, Expression>;

/// Put in what is known about a variable instead of reading it, and leave out steps that change nothing.
pub fn use_known(outline: &mut Outline, effects: &[Effects]) {
    for part in 0..outline.parts.len() {
        let before = known_before(outline, part, effects);
        let mut kept = Vec::new();
        for ((place, step), known) in outline.parts[part].steps.iter().zip(before) {
            let mut step = step.clone();
            // `None`: nothing leads here.
            if let Some(known) = known {
                let known = known_inside(&step, known, effects);
                let mut better = step.clone();
                for value in better.values_mut() {
                    *value = put_in(outline, value, &known);
                }
                // `x = x + 1` is a single instruction, and `x = 5` is two.
                if length(outline, &better) <= length(outline, &step) {
                    step = better;
                }
                if let Step::Set(variable, value) = &step {
                    let already = known.get(variable);
                    let same = fixed(value, &known).is_some_and(|number| already == Some(&Expression::Number(number)));
                    if same || already == Some(value) || *value == Expression::Variable(*variable) {
                        continue;
                    }
                }
            }
            kept.push((*place, step));
        }
        outline.parts[part].steps = kept;
    }
}

/// What is known in front of every step of a part. `None` for a step to which nothing leads.
///
/// Where several ways come together, only that is known which is the same on all of them. So this follows the ways
/// until nothing changes any more: with every round a little less is known.
fn known_before(outline: &Outline, part: usize, effects: &[Effects]) -> Vec<Option<Known>> {
    let steps = &outline.parts[part].steps;
    let ways = ways(steps);
    let mut before: Vec<Option<Known>> = vec![None; steps.len()];
    if steps.is_empty() {
        return before;
    }
    before[0] = Some(known_at_start(outline, part, effects));
    let mut waiting = vec![0];
    while let Some(index) = waiting.pop() {
        let Some(known) = before[index].clone() else { continue };
        let step = &steps[index].1;
        let after = known_after(outline, step, known, effects);
        for (number, next) in ways[index].iter().enumerate() {
            let mut arriving = after.clone();
            if let Step::JumpIf(condition, wanted, _) = step {
                // The first way is the one without the jump.
                learn(condition, (number == 1) == *wanted, &mut arriving);
            }
            match before.get_mut(*next) {
                Some(Some(earlier)) => {
                    let count = earlier.len();
                    earlier.retain(|variable, value| arriving.get(variable) == Some(value));
                    if earlier.len() < count {
                        waiting.push(*next);
                    }
                }
                Some(place) => {
                    *place = Some(arriving);
                    waiting.push(*next);
                }
                None => {}
            }
        }
    }
    before
}

/// Every variable begins with 0. In a procedure that is true for its own ones, without the arguments, and for those of
/// the program that nothing ever changes.
fn known_at_start(outline: &Outline, part: usize, effects: &[Effects]) -> Known {
    let mut known = Known::new();
    for number in 0..outline.variables.len() {
        let variable = Variable::Program(number);
        if part == 0 || !effects.iter().any(|effects| effects.changes.contains(&variable)) {
            known.insert(variable, Expression::Number(0));
        }
    }
    for number in outline.parts[part].arguments..outline.parts[part].own.len() {
        known.insert(Variable::Own(number), Expression::Number(0));
    }
    known
}

/// What is known during a step: a procedure that is called in it may change some variables, and nobody knows whether
/// they are read before or behind that.
fn known_inside(step: &Step, mut known: Known, effects: &[Effects]) -> Known {
    for value in step.values() {
        for variable in of_value(value, effects).changes {
            forget(&mut known, variable);
        }
    }
    known
}

/// What is known behind a step.
fn known_after(outline: &Outline, step: &Step, known: Known, effects: &[Effects]) -> Known {
    let mut known = known_inside(step, known, effects);
    let new = match step {
        Step::Set(_, value) => match (fixed(value, &known), put_in(outline, value, &known)) {
            (Some(number), _) => Some(Expression::Number(number)),
            (None, Expression::Variable(other)) => Some(Expression::Variable(other)),
            _ => None,
        },
        _ => None,
    };
    for variable in of_step(step, effects).changes {
        forget(&mut known, variable);
    }
    if let (Step::Set(variable, _), Some(new)) = (step, new) {
        if new != Expression::Variable(*variable) {
            known.insert(*variable, new);
        }
    }
    known
}

fn forget(known: &mut Known, variable: Variable) {
    known.remove(&variable);
    known.retain(|_, value| *value != Expression::Variable(variable));
}

/// Behind `if x = 5` it is known what `x` is, as long as the condition was true.
fn learn(condition: &Expression, is_true: bool, known: &mut Known) {
    let (variable, number) = match condition {
        Expression::Variable(variable) if !is_true => (*variable, 0),
        Expression::Two(comparison, left, right) => {
            let equal = matches!((*comparison, is_true), (code::EQUAL, true) | (code::NOT_EQUAL, false));
            match (left.as_ref(), right.as_ref()) {
                (Expression::Variable(variable), Expression::Number(number)) if equal => (*variable, *number),
                _ => return,
            }
        }
        _ => return,
    };
    forget(known, variable);
    known.insert(variable, Expression::Number(number));
}

/// The result of a calculation, if everything in it is known.
fn fixed(value: &Expression, known: &Known) -> Option<i32> {
    match value {
        Expression::Number(number) => Some(*number),
        Expression::Variable(variable) => match known.get(variable) {
            Some(Expression::Number(number)) => Some(*number),
            _ => None,
        },
        Expression::One(instruction, value) => match one(*instruction, Expression::Number(fixed(value, known)?)) {
            Expression::Number(number) => Some(number),
            _ => None,
        },
        Expression::Two(instruction, left, right) => {
            let (left, right) = (Expression::Number(fixed(left, known)?), Expression::Number(fixed(right, known)?));
            match two(*instruction, left, right) {
                Expression::Number(number) => Some(number),
                _ => None,
            }
        }
        _ => None,
    }
}

/// The same calculation with everything put in that is known and no longer than what it replaces.
fn put_in(outline: &Outline, value: &Expression, known: &Known) -> Expression {
    if let Some(result) = fixed(value, known) {
        if number(result).len() <= length_of_value(outline, value) {
            return Expression::Number(result);
        }
    }
    let mut better = value.clone();
    for inner in better.inner_mut() {
        *inner = put_in(outline, inner, known);
    }
    match better {
        Expression::Variable(variable) => match known.get(&variable) {
            Some(Expression::Variable(other)) => Expression::Variable(*other),
            _ => better,
        },
        // Once more through these two, because they know simpler forms.
        Expression::One(instruction, value) => one(instruction, *value),
        Expression::Two(instruction, left, right) => two(instruction, *left, *right),
        _ => better,
    }
}

// ---- What is needed ----

/// The variables that somebody may still read before they get a new value.
type Needed = HashSet<Variable>;

/// The variables that are needed behind every step of a part. This follows the ways against their direction, until no
/// step needs more than is known already.
fn needed_after(outline: &Outline, part: usize, effects: &[Effects]) -> Vec<Needed> {
    let steps = &outline.parts[part].steps;
    let ways = ways(steps);
    // Behind a procedure the program goes on, and nobody knows here where. Behind the main program is nothing.
    let mut at_the_end = Needed::new();
    if part > 0 {
        for effects in effects {
            at_the_end.extend(&effects.reads);
        }
    }
    let own: Vec<Effects> = steps.iter().map(|(_, step)| of_step(step, effects)).collect();
    let mut before = vec![Needed::new(); steps.len() + 1];
    let mut after = vec![Needed::new(); steps.len()];
    loop {
        let mut changed = false;
        for (index, (_, step)) in steps.iter().enumerate().rev() {
            if let Step::Leave(_) = step {
                after[index].extend(&at_the_end);
            }
            for next in &ways[index] {
                after[index].extend(&before[*next]);
            }
            let mut needed = after[index].clone();
            if let Step::Set(variable, _) = step {
                needed.remove(variable);
            }
            needed.extend(&own[index].reads);
            if needed.len() > before[index].len() {
                before[index] = needed;
                changed = true;
            }
        }
        if !changed {
            return after;
        }
    }
}

/// Leave out steps that set a variable nobody reads any more.
pub fn spare_unread(outline: &mut Outline, effects: &[Effects]) {
    for part in 0..outline.parts.len() {
        let needed = needed_after(outline, part, effects);
        let mut needed = needed.iter();
        outline.parts[part].steps.retain(|(_, step)| {
            let needed = needed.next();
            match (step, needed) {
                (Step::Set(variable, value), Some(needed)) => {
                    needed.contains(variable) || !of_value(value, effects).changes_nothing()
                }
                _ => true,
            }
        });
    }
}

/// Where a variable gets a value that is read only once, calculate it right there: `t = adc.read(2) : print t` becomes
/// `print adc.read(2)`. Nothing has to be stored then.
pub fn use_directly(outline: &mut Outline, effects: &[Effects]) {
    for part in 0..outline.parts.len() {
        let needed = needed_after(outline, part, effects);
        let mut steps = outline.parts[part].steps.clone();
        let mut gone = vec![false; steps.len()];
        for index in 0..steps.len() {
            let Step::Set(variable, value) = steps[index].1.clone() else { continue };
            let Some(reader) = only_reader(&steps, &gone, index, variable, &value, &needed, effects) else { continue };
            let mut better = steps[reader].1.clone();
            for place in better.values_mut() {
                replace(place, variable, &value);
            }
            let before = length(outline, &steps[index].1) + length(outline, &steps[reader].1);
            let cells = better.values().iter().map(|value| cells(value)).max().unwrap_or(0);
            // `x = x + 1` is a short instruction, and `print x + 1` can be longer than the two.
            if length(outline, &better) < before && cells <= MOST_CELLS {
                steps[reader].1 = better;
                gone[index] = true;
            }
        }
        let mut gone = gone.iter();
        steps.retain(|_| gone.next() == Some(&false));
        outline.parts[part].steps = steps;
    }
}

/// Values that are calculated in one go wait on the stack for each other. A variable that is spared is not worth more
/// memory there.
const MOST_CELLS: usize = 6;

/// The step that takes the value of a variable which is set in the step `index`, if it is the only one, and if the
/// calculation can wait until then.
fn only_reader(
    steps: &[(Place, Step)],
    gone: &[bool],
    index: usize,
    variable: Variable,
    value: &Expression,
    needed: &[Needed],
    effects: &[Effects],
) -> Option<usize> {
    let calculation = of_value(value, effects);
    for reader in index + 1..steps.len() {
        if gone[reader] {
            continue;
        }
        let step = &steps[reader].1;
        let count: usize = step.values().iter().map(|value| count_reads(value, variable)).sum();
        let all = of_step(step, effects);
        if count == 1 {
            // Behind it nobody needs the variable, or it gets another value there.
            let sets_it = matches!(step, Step::Set(set, _) if *set == variable);
            if needed[reader].contains(&variable) && !sets_it {
                return None;
            }
            // A procedure that is called in this step may read it or change it, too.
            let mut rest = step.clone();
            for place in rest.values_mut() {
                replace(place, variable, &Expression::Number(0));
            }
            let rest = match &rest {
                Step::Set(_, value) => of_value(value, effects),
                rest => of_step(rest, effects),
            };
            if rest.reads.contains(&variable) || rest.changes.contains(&variable) {
                return None;
            }
            // What the step does before it reads the variable will come before the calculation.
            let mut before = Effects::default();
            for value in step.values() {
                if comes_before(value, variable, effects, &mut before) {
                    break;
                }
            }
            return if before.can_swap_with(&calculation) { Some(reader) } else { None };
        }
        // Nothing may lead here from anywhere else, and the program must not go anywhere else either.
        let goes_on = matches!(step, Step::Set(..) | Step::SetElement(..) | Step::Call(..) | Step::Device(..));
        if !goes_on || all.reads.contains(&variable) || all.changes.contains(&variable) {
            return None;
        }
        if !all.can_swap_with(&calculation) {
            return None;
        }
    }
    None
}

/// Collect what the machine does in a calculation before it reads the variable. Gives whether it does read it.
fn comes_before(value: &Expression, variable: Variable, effects: &[Effects], before: &mut Effects) -> bool {
    if *value == Expression::Variable(variable) {
        return true;
    }
    for inner in value.inner() {
        if comes_before(inner, variable, effects, before) {
            return true;
        }
    }
    before.add(&without_inner(value, effects));
    false
}

fn count_reads(value: &Expression, variable: Variable) -> usize {
    let inner: usize = value.inner().iter().map(|inner| count_reads(inner, variable)).sum();
    inner + usize::from(*value == Expression::Variable(variable))
}

/// Put a calculation in the place of a variable.
fn replace(place: &mut Expression, variable: Variable, value: &Expression) {
    if *place == Expression::Variable(variable) {
        *place = value.clone();
        return;
    }
    for inner in place.inner_mut() {
        replace(inner, variable, value);
    }
}

/// How many cells of the stack a calculation takes, with its result.
fn cells(value: &Expression) -> usize {
    let mut most = 1;
    // Each result waits for those behind it.
    for (waiting, inner) in value.inner().iter().enumerate() {
        most = most.max(waiting + cells(inner));
    }
    most
}
