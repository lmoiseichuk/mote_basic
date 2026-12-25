//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The PC's half of an update: find out how to make the new program of the old one with the fewest bytes.
//!
//! The format is described where the sensor reads it, in `files/change.rs` of the modules.

use mote_modules::files::CHANGE;

/// The first bytes of a program, up to its length. The sensor writes them by itself.
const HEAD: usize = 3;
const CHECKSUM: usize = 4;
/// The largest number that a change can have.
const LARGEST: usize = 0x7fff;
/// How large the table in `middle` may become. Programs beyond that are too different for a short change.
const TABLE: usize = 100_000_000;

/// One round of a change: pass over, copy, and these new bytes.
#[derive(Default)]
struct Round {
    passed: usize,
    copied: usize,
    new: Vec<u8>,
}

/// One step on the way from the old program to the new one.
#[derive(Clone, Copy)]
enum Step {
    Copy,
    Pass,
    New(u8),
}

/// The change that makes the new program of the old one, or the whole new program if that is shorter.
pub fn change(old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut bytes = vec![CHANGE, new.len() as u8, (new.len() >> 8) as u8];
    for round in rounds(&steps(&old[HEAD..old.len() - CHECKSUM], &new[HEAD..])) {
        put(&mut bytes, round.passed);
        put(&mut bytes, round.copied);
        put(&mut bytes, round.new.len());
        bytes.extend(round.new);
    }
    if bytes.len() < new.len() {
        bytes
    } else {
        new.to_vec()
    }
}

fn put(bytes: &mut Vec<u8>, number: usize) {
    if number > 127 {
        bytes.push((number >> 8) as u8 | 128);
    }
    bytes.push(number as u8);
}

/// Put the steps together. Between two copied pieces it does not matter whether old bytes are passed over first or new
/// ones come first: the new ones belong to the round before, and passing over to the round behind.
fn rounds(steps: &[Step]) -> Vec<Round> {
    let mut rounds = Vec::new();
    let mut round = Round::default();
    let mut passed = 0;
    for step in steps {
        let is_full = match step {
            Step::Copy => passed > 0 || !round.new.is_empty() || round.copied == LARGEST,
            Step::Pass => passed == LARGEST,
            Step::New(_) => round.new.len() == LARGEST,
        };
        if is_full {
            // `replace` puts a new round there and gives the one that was there.
            rounds.push(std::mem::replace(&mut round, Round { passed, ..Round::default() }));
            passed = 0;
        }
        match step {
            Step::Copy => round.copied += 1,
            Step::Pass => passed += 1,
            Step::New(byte) => round.new.push(*byte),
        }
    }
    // What would still be passed over at the end is not needed.
    rounds.push(round);
    // If nothing was copied at the beginning, the first round is empty.
    rounds.retain(|round| round.passed + round.copied + round.new.len() > 0);
    rounds
}

/// The way from the old bytes to the new ones. The new ones end with the checksum, which is never the old one.
fn steps(old: &[u8], new: &[u8]) -> Vec<Step> {
    let (body, checksum) = new.split_at(new.len() - CHECKSUM);
    // Both begin alike and end alike, as far as nothing was changed.
    let front = old.iter().zip(body).take_while(|(old, new)| old == new).count();
    let (old, body) = (&old[front..], &body[front..]);
    let back = old.iter().rev().zip(body.iter().rev()).take_while(|(old, new)| old == new).count();
    let mut steps = vec![Step::Copy; front];
    steps.extend(middle(&old[..old.len() - back], &body[..body.len() - back]));
    steps.extend(vec![Step::Copy; back]);
    steps.extend(checksum.iter().map(|byte| Step::New(*byte)));
    steps
}

/// The cheapest way through the part where the programs differ.
///
/// Copying costs nothing. Whenever it stops, the next round costs three bytes for its numbers, and every new byte costs
/// itself. The table holds, for each place in the old and in the new program, what the rest of the way costs at least:
/// once while copying, and once after it has stopped.
fn middle(old: &[u8], new: &[u8]) -> Vec<Step> {
    let width = new.len() + 1;
    if (old.len() + 1) * width > TABLE {
        let mut steps = vec![Step::Pass; old.len()];
        steps.extend(new.iter().map(|byte| Step::New(*byte)));
        return steps;
    }
    let mut copying = vec![0_u32; (old.len() + 1) * width];
    let mut stopped = copying.clone();
    for i in (0..=old.len()).rev() {
        // At the end of the new program nothing costs anything, so that column stays 0.
        for j in (0..new.len()).rev() {
            let at = i * width + j;
            let is_same = i < old.len() && old[i] == new[j];
            let copy = if is_same { copying[at + width + 1] } else { u32::MAX };
            let pass = if i < old.len() { stopped[at + width] } else { u32::MAX };
            stopped[at] = copy.min(pass).min(stopped[at + 1] + 1);
            copying[at] = copy.min(stopped[at] + 3);
        }
    }
    let mut steps = Vec::new();
    let (mut i, mut j, mut has_stopped) = (0, 0, false);
    while j < new.len() {
        let at = i * width + j;
        let cost = if has_stopped { stopped[at] } else { copying[at] };
        if i < old.len() && old[i] == new[j] && cost == copying[at + width + 1] {
            steps.push(Step::Copy);
            (i, j, has_stopped) = (i + 1, j + 1, false);
        } else if i < old.len() && stopped[at] == stopped[at + width] {
            steps.push(Step::Pass);
            (i, has_stopped) = (i + 1, true);
        } else {
            steps.push(Step::New(new[j]));
            (j, has_stopped) = (j + 1, true);
        }
    }
    // What is left of the old part is not needed.
    steps.extend(vec![Step::Pass; old.len() - i]);
    steps
}
