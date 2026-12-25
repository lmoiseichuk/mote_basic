//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The ways through a program: what never runs, and jumps that can be spared.

use crate::complaint::Place;
use crate::tree::{Expression, Label, Step};
use std::collections::{HashMap, HashSet};

/// Leave out steps that no path leads to, labels that no jump uses, and jumps that go nowhere.
pub fn clean(steps: &[(Place, Step)]) -> Vec<(Place, Step)> {
    let mut steps: Vec<(Place, Step)> = steps.iter().filter_map(settle).collect();
    // One round can make more superfluous: without the jump, its label is not needed either.
    loop {
        let before = steps.len();
        steps = straightened(steps);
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

/// Where the program can go on after each step. A number behind the last step means that the part is over.
pub fn ways(steps: &[(Place, Step)]) -> Vec<Vec<usize>> {
    let labels = labels(steps);
    // A `return` goes on behind any `gosub`.
    let mut behind_gosubs = Vec::new();
    for (index, (_, step)) in steps.iter().enumerate() {
        if let Step::Gosub(_) = step {
            behind_gosubs.push(index + 1);
        }
    }
    let mut ways = Vec::new();
    for (index, (_, step)) in steps.iter().enumerate() {
        let next = index + 1;
        ways.push(match step {
            Step::Jump(label) | Step::Gosub(label) => vec![labels[label]],
            Step::JumpIf(_, _, label) | Step::Next(_, _, label) => vec![next, labels[label]],
            Step::Leave(_) | Step::End => Vec::new(),
            // Without a `gosub` it does nothing.
            Step::Return => [&[next], &behind_gosubs[..]].concat(),
            _ => vec![next],
        });
    }
    ways
}

/// Where each label stands.
fn labels(steps: &[(Place, Step)]) -> HashMap<Label, usize> {
    let mut labels = HashMap::new();
    for (index, (_, step)) in steps.iter().enumerate() {
        if let Step::Label(label) = step {
            labels.insert(*label, index);
        }
    }
    labels
}

/// Follow all paths from the first step on, and keep only what lies on them.
fn without_unreachable(steps: Vec<(Place, Step)>) -> Vec<(Place, Step)> {
    let labels = labels(&steps);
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

/// Let every jump lead to where the program really goes on. A jump to the end of the program or of a procedure becomes
/// this end itself, which is not longer.
fn straightened(steps: Vec<(Place, Step)>) -> Vec<(Place, Step)> {
    let labels = labels(&steps);
    // The first real step behind a label.
    let behind = |label: Label| {
        steps[labels[&label]..].iter().map(|(_, step)| step).find(|step| !matches!(step, Step::Label(_)))
    };
    // Follow jumps that lead to other jumps. An endless loop without anything in it leads back to itself.
    let last = |first: Label| {
        let mut label = first;
        for _ in 0..labels.len() {
            match behind(label) {
                Some(Step::Jump(next)) => label = *next,
                _ => return label,
            }
        }
        first
    };
    // Whether the program also comes to a label from above.
    let is_run_into = |label: Label| {
        let above =
            steps[..labels[&label]].iter().rev().map(|(_, step)| step).find(|step| !matches!(step, Step::Label(_)));
        !matches!(above, Some(Step::Jump(_) | Step::Leave(_) | Step::End))
    };
    let mut better = Vec::with_capacity(steps.len());
    for (place, step) in &steps {
        let better_step = match step {
            Step::Jump(label) => match behind(last(*label)) {
                Some(end @ (Step::End | Step::Leave(None))) => end.clone(),
                // A variable, or a small number, and the instruction to leave with it: as long as the jump.
                Some(end @ Step::Leave(Some(Expression::Variable(_) | Expression::Number(0..=15)))) => end.clone(),
                _ => Step::Jump(last(*label)),
            },
            // This jump can take a byte more if it goes further. It is worth it if the one between is not needed then.
            Step::JumpIf(condition, wanted, label) if !is_run_into(*label) => {
                Step::JumpIf(condition.clone(), *wanted, last(*label))
            }
            _ => step.clone(),
        };
        better.push((*place, better_step));
    }
    better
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
