//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The optimizer must not change what a program does. These tests write programs by chance, translate each one
//! twice, with the optimizer and as it is written, and compare what the two do.

mod bench;

use bench::Bench;
use mote_machine::interpreter::Machine;
use mote_machine::program::Program;
use mote_translator::{translate, translate_as_written, Translation};
use std::fmt::Write;

/// Random numbers without a library: the xorshift generator of George Marsaglia. The same seed gives
/// the same numbers, so a failure can be repeated.
struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// A number from 0 to `limit` - 1.
    fn below(&mut self, limit: usize) -> usize {
        self.next() as usize % limit
    }

    /// True in so many of 100 cases.
    fn percent(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

/// A `sub` or a `function` that the program may call.
struct Procedure {
    name: String,
    parameters: usize,
    gives_value: bool,
}

/// Writes one program. Few names and few numbers, so that they meet again and again.
struct Author {
    random: Random,
    text: String,
    /// The procedure that is being written, or `None` for the main program.
    current: Option<usize>,
    procedures: Vec<Procedure>,
    /// The names of the loops around the next statement: `for` and `do`.
    loops: Vec<&'static str>,
    /// How many `gosub` parts there are, and which one is being written.
    parts: usize,
    part: Option<usize>,
    labels: usize,
    /// How many arrays it has. The first four have shorter instructions than the others.
    arrays: usize,
    /// A variable that has just got a value for the next statement.
    once: Option<String>,
}

impl Author {
    fn number(&mut self) -> &'static str {
        self.random.pick(&[
            "0", "0", "0", "1", "1", "1", "2", "3", "5", "10", "15", "16", "100", "255", "256", "1000", "4096", "-1",
            "-2", "-16", "-100", "70000&",
        ])
    }

    /// A name that can be set.
    fn target(&mut self) -> String {
        match self.random.below(10) {
            0..=4 => format!("v{}", self.random.below(3)),
            5..=8 => format!("s{}", self.random.below(2)),
            _ => self.element(),
        }
    }

    fn element(&mut self) -> String {
        let array = self.random.below(self.arrays);
        format!("list{array}({})", self.index())
    }

    fn index(&mut self) -> String {
        if self.random.percent(70) {
            // With a variable, it can be outside of the array.
            return self.random.pick(&["0", "1", "2", "3", "i0", "v0"]).to_string();
        }
        format!("{} and 3", self.value(1))
    }

    /// Something that has a value without a calculation.
    fn name(&mut self) -> String {
        if self.once.is_some() && self.random.percent(60) {
            return self.once.take().unwrap();
        }
        let parameters = self.current.map_or(0, |current| self.procedures[current].parameters);
        match self.random.below(12) {
            0..=4 => format!("v{}", self.random.below(3)),
            5..=8 => format!("s{}", self.random.below(2)),
            9 => format!("i{}", self.random.below(2)),
            10 => self.element(),
            _ if parameters > 0 => format!("p{}", self.random.below(parameters)),
            _ => String::from("v0"),
        }
    }

    /// A calculation with at most so many others inside each other.
    fn value(&mut self, depth: usize) -> String {
        if depth == 0 || self.random.percent(35) {
            return if self.random.percent(45) { self.number().to_string() } else { self.name() };
        }
        match self.random.below(14) {
            0..=4 => {
                let sign = self.random.pick(&["+", "+", "-", "-", "*"]);
                format!("({} {sign} {})", self.value(depth - 1), self.value(depth - 1))
            }
            // The translator refuses to divide by a zero that it can see.
            5 | 6 => {
                let sign = self.random.pick(&["\\", "mod"]);
                format!("({} {sign} {})", self.value(depth - 1), self.name())
            }
            7 => format!("(-{})", self.value(depth - 1)),
            8 => format!("{}({})", self.random.pick(&["abs", "sgn"]), self.value(depth - 1)),
            9 => format!("({})", self.condition(depth - 1)),
            // Eight channels are enough.
            10 | 11 => format!("{}({} and 7)", self.random.pick(&["adc.read", "pin.read"]), self.value(depth - 1)),
            _ => match self.callable(true) {
                Some(called) => {
                    let arguments = self.arguments(called, depth - 1);
                    format!("{}{arguments}", self.procedures[called].name)
                }
                None => self.name(),
            },
        }
    }

    fn condition(&mut self, depth: usize) -> String {
        match self.random.below(10) {
            0 | 1 if depth > 0 => {
                let word = self.random.pick(&["and", "or", "and", "or", "xor"]);
                format!("({} {word} {})", self.condition(depth - 1), self.condition(depth - 1))
            }
            // The translator refuses `not adc.read(1)`, so this one always has a comparison behind it.
            2 if depth > 0 => format!("not ({} = {})", self.value(depth - 1), self.value(0)),
            3 => self.value(depth),
            _ => {
                let sign = self.random.pick(&["=", "<>", "<", "<=", ">", ">="]);
                format!("({} {sign} {})", self.value(depth / 2), self.value(depth / 2))
            }
        }
    }

    /// A procedure that may be called from here: one that stands further down, so that nothing goes in circles.
    fn callable(&mut self, gives_value: bool) -> Option<usize> {
        let first = self.current.map_or(0, |current| current + 1);
        let number = first + self.random.below(self.procedures.len() + 1);
        match self.procedures.get(number) {
            Some(procedure) if procedure.gives_value == gives_value => Some(number),
            _ => None,
        }
    }

    fn arguments(&mut self, called: usize, depth: usize) -> String {
        let count = self.procedures[called].parameters;
        let arguments: Vec<String> = (0..count).map(|_| self.value(depth)).collect();
        format!("({})", arguments.join(", "))
    }

    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn block(&mut self, depth: usize) {
        for _ in 0..1 + self.random.below(3) {
            self.statement(depth);
        }
    }

    /// One statement. `depth` says how many blocks may still be inside each other.
    fn statement(&mut self, depth: usize) {
        match self.random.below(if depth == 0 { 30 } else { 44 }) {
            0..=6 => {
                let line = format!("{} = {}", self.target(), self.value(2));
                self.line(&line);
            }
            7 | 8 => {
                let line = format!("{} = {}", self.target(), self.number());
                self.line(&line);
            }
            9 | 10 => {
                let name = self.target();
                let line = format!("{name} = {name} {} {}", self.random.pick(&["+", "-"]), self.value(1));
                self.line(&line);
            }
            11 => {
                // Up to a limit and not above it.
                let (name, limit) = (self.target(), self.value(1));
                let sign = self.random.pick(&["<", "<=", ">", ">="]);
                self.line(&format!("if {name} {sign} {limit} then {name} = {limit}"));
            }
            12..=14 => {
                let line = format!("radio.send \"{}\", {}", self.random.pick(&["a", "bc", "def"]), self.value(1));
                self.line(&line);
            }
            15 => {
                let line =
                    format!("pin.write {}, {}", self.random.pick(&["4", "196"]), self.random.pick(&["0", "1", "v1"]));
                self.line(&line);
            }
            16 | 17 => {
                let end = self.random.pick(&["", ";"]);
                let line =
                    format!("print \"{}\"; {}; {}{end}", self.random.pick(&["x", "yz"]), self.value(1), self.name());
                self.line(&line);
            }
            18 | 19 => {
                if let Some(called) = self.callable(false) {
                    let arguments = self.arguments(called, 1);
                    let line = format!("call {}{arguments}", self.procedures[called].name);
                    self.line(&line);
                }
            }
            20 => {
                let line = format!("read {}", self.target());
                self.line(&line);
            }
            21 => {
                let line = self.random.pick(&["restore", "restore values", "time.pause 5"]);
                self.line(line);
            }
            22 => {
                // Only to a part further down.
                let first = self.part.map_or(0, |part| part + 1);
                if self.current.is_none() && first < self.parts {
                    let line = format!("gosub part{}", first + self.random.below(self.parts - first));
                    self.line(&line);
                }
            }
            23 => self.leave(),
            24 => {
                // Forward over a few statements.
                self.labels += 1;
                let (label, condition) = (self.labels, self.condition(1));
                self.line(&format!("if {condition} then goto label{label}"));
                self.block(0);
                self.line(&format!("label{label}:"));
            }
            25 => {
                let (condition, name) = (self.condition(1), self.target());
                let (one, other) = (self.number(), self.number());
                self.line(&format!("if {condition} then {name} = {one} else {name} = {other}"));
            }
            26..=29 => {
                // A value with a name, for the statement behind it. Most people write like that.
                self.labels += 1;
                let name = match self.random.below(3) {
                    0 => self.target(),
                    _ => format!("t{}", self.labels),
                };
                let line = format!("{name} = {}", self.value(2));
                self.line(&line);
                self.once = Some(name);
                self.statement(depth);
                self.once = None;
            }
            30..=34 => {
                let line = format!("if {} then", self.condition(2));
                self.line(&line);
                self.block(depth - 1);
                if self.random.percent(20) {
                    let line = format!("elseif {} then", self.condition(1));
                    self.line(&line);
                    self.block(depth - 1);
                }
                if self.random.percent(50) {
                    self.line("else");
                    self.block(depth - 1);
                }
                self.line("end if");
            }
            35..=37 => {
                // Loops inside each other have different variables. Only a few use one that procedures know, too.
                let name = match self.random.below(6) {
                    0 => format!("s{}", self.random.below(2)),
                    _ => format!("i{}", self.loops.len()),
                };
                let step = self.random.pick(&["", "", "", " step 2", " step -1"]);
                let last = match self.random.below(4) {
                    // The end must not depend on the variable of the loop itself, but a function there may read it.
                    0 => self.callable(true).map(|called| {
                        let arguments = vec!["2"; self.procedures[called].parameters].join(", ");
                        format!("{}({arguments})", self.procedures[called].name)
                    }),
                    _ => None,
                };
                let last = last.unwrap_or(self.random.pick(&["0", "2", "3", "8", "200", "v1", "v1 \\ 2"]).to_string());
                let first = self.value(1);
                self.line(&format!("for {name} = {first} to {last}{step}"));
                self.inside("for", depth);
                self.line("next");
            }
            38..=40 => {
                self.labels += 1;
                let (name, limit) = (format!("n{}", self.labels), 1 + self.random.below(4));
                let first = self.random.pick(&["0", "0", "v0"]);
                self.line(&format!("{name} = {first}"));
                let (word, at_the_top) = (self.random.pick(&["while", "until"]), self.random.percent(60));
                let sign = if word == "while" { "<" } else { ">=" };
                let test = format!(" {word} {name} {sign} {limit}");
                self.line(&format!("do{}", if at_the_top { &test } else { "" }));
                self.line(&format!("{name} = {name} + 1"));
                self.inside("do", depth);
                self.line(&format!("loop{}", if at_the_top { "" } else { &test }));
            }
            _ => {
                let line = format!("select case {}", if self.random.percent(70) { self.name() } else { self.value(1) });
                self.line(&line);
                for _ in 0..1 + self.random.below(3) {
                    let case = self.random.pick(&["0", "1", "2, 3", "4 to 100", "is > 1000", "is < 0, 5"]);
                    self.line(&format!("case {case}"));
                    self.block(depth - 1);
                }
                if self.random.percent(40) {
                    self.line("case else");
                    self.block(depth - 1);
                }
                self.line("end select");
            }
        }
    }

    fn inside(&mut self, word: &'static str, depth: usize) {
        self.loops.push(word);
        self.block(depth - 1);
        self.loops.pop();
    }

    /// `exit do`, `exit sub`, `return`, `end`: whatever fits here, behind a condition or not.
    fn leave(&mut self) {
        let word = match (self.loops.last(), self.current, self.part) {
            (Some(word), _, _) if self.random.percent(60) => format!("exit {word}"),
            (_, Some(current), _) if self.procedures[current].gives_value => String::from("exit function"),
            (_, Some(_), _) => String::from("exit sub"),
            (_, None, Some(_)) => String::from("return"),
            _ => String::from(self.random.pick(&["return", "end", "time.pause 1", "time.pause 2"])),
        };
        let line = if self.random.percent(85) { format!("if {} then {word}", self.condition(1)) } else { word };
        self.line(&line);
    }

    fn program(mut self) -> String {
        self.line("'$names: 'names.txt'");
        for number in 0..self.random.below(5) {
            let gives_value = self.random.percent(50);
            let word = if gives_value { "function" } else { "sub" };
            let parameters = self.random.below(3);
            self.procedures.push(Procedure { name: format!("{word}{number}"), parameters, gives_value });
        }
        self.parts = self.random.below(3);
        self.arrays = match self.random.below(4) {
            0 => 7,
            1 => 2,
            _ => 1,
        };
        for array in 0..self.arrays {
            self.line(&format!("dim shared list{array}(3)"));
        }
        self.line("dim shared s0, s1");
        let endless = self.random.percent(30);
        if endless {
            self.line("do");
            self.loops.push("do");
        }
        for _ in 0..2 + self.random.below(8) {
            self.statement(3);
        }
        if endless {
            self.loops.pop();
            self.line("sleep 1\nloop");
        }
        // What is printed at the end cannot be left out before.
        let mut names: Vec<String> = ["v0", "v1", "v2", "s0", "s1", "i0"].map(String::from).to_vec();
        for array in 0..self.arrays {
            names.push(format!("list{array}(0)"));
            names.push(format!("list{array}(1)"));
        }
        for name in names {
            if self.random.percent(40) {
                self.line(&format!("print \"{name}\"; {name}"));
            }
        }
        self.line("end");
        for part in 0..self.parts {
            self.part = Some(part);
            self.line(&format!("part{part}:"));
            self.block(2);
            self.line("return");
        }
        self.part = None;
        self.line("data 5, -7, 300\nvalues: data 100000, 0, 1");
        for number in 0..self.procedures.len() {
            self.current = Some(number);
            let Procedure { name, parameters, gives_value } = &self.procedures[number];
            let (name, parameters, gives_value) = (name.clone(), *parameters, *gives_value);
            let word = if gives_value { "function" } else { "sub" };
            let names: Vec<String> = (0..parameters).map(|parameter| format!("p{parameter}")).collect();
            self.line(&format!("{word} {name} ({})", names.join(", ")));
            for _ in 0..self.random.below(4) {
                self.statement(2);
                if gives_value && self.random.percent(50) {
                    let line = format!("{name} = {}", self.value(1));
                    self.line(&line);
                }
            }
            if parameters > 0 && !gives_value && self.random.percent(20) {
                // It calls itself a few times.
                let rest = vec!["1"; parameters - 1];
                let arguments = [vec!["p0 - 1"], rest].concat().join(", ");
                self.line(&format!("if p0 > 0 and p0 < 4 then call {name}({arguments})"));
            }
            self.line(&format!("end {word}"));
        }
        self.text
    }
}

/// What a program prints in so many instructions, and whether it came to its end.
fn run(translation: &Translation, instructions: usize) -> (String, bool) {
    let program = Program::open(&translation.bytes).ok().unwrap();
    let mut output = Vec::new();
    let mut bench = Bench::new(&mut output);
    let mut cells = vec![0; 2048];
    let mut machine = Machine::new(program, &mut cells).ok().unwrap();
    let mut ended = false;
    for _ in 0..instructions {
        if bench.is_over() || !machine.step(&mut bench) {
            ended = true;
            break;
        }
    }
    (String::from_utf8(output).unwrap(), ended)
}

/// The first line that differs, and the program, for the message of a failed test.
fn difference(one: &str, other: &str) -> String {
    let mut text = String::new();
    for (number, (left, right)) in one.lines().zip(other.lines()).enumerate() {
        if left != right {
            let _ = write!(text, "line {}: `{left}` as written, `{right}` optimized", number + 1);
            return text;
        }
    }
    let _ = write!(text, "{} lines as written, {} lines optimized", one.lines().count(), other.lines().count());
    text
}

/// The names for the radio.
fn names(_: &str) -> Option<String> {
    Some(String::from("0 a\n77 bc\n255 def"))
}

/// See that both forms of a program do the same. Gives their sizes in bytes.
fn compare(name: &str, source: &str) -> (usize, usize) {
    let translated = |result: Result<Translation, String>| match result {
        Ok(translation) => translation,
        Err(complaint) => panic!("{name}: {complaint}\n{source}"),
    };
    let plain = translated(translate_as_written("test.bas", source, &names));
    let short = translated(translate("test.bas", source, &names));
    let (wanted, ended) = run(&plain, 20_000);
    // The optimized one may take a few instructions more, but it gets to the same place.
    let (found, found_end) = run(&short, 30_000);
    // Without an end, both have to print the same as far as the first one came.
    let same = if ended { found_end && wanted == found } else { found.starts_with(&wanted) };
    assert!(same, "{name}: {}\n{source}", difference(&wanted, &found));
    assert!(short.bytes.len() <= plain.bytes.len(), "{name} has become longer\n{source}");
    (plain.bytes.len(), short.bytes.len())
}

/// Write one program and compare its two forms.
fn try_program(seed: u32) -> (usize, usize) {
    let author = Author {
        random: Random(u32::wrapping_mul(seed, 2_654_435_761) | 1),
        text: String::new(),
        current: None,
        procedures: Vec::new(),
        loops: Vec::new(),
        parts: 0,
        part: None,
        labels: 0,
        once: None,
        arrays: 1,
    };
    compare(&format!("program {seed}"), &author.program())
}

#[test]
fn the_optimizer_changes_nothing_but_the_size() {
    // `RANDOM_PROGRAMS=1000000 cargo test --release` tries more of them.
    let count: u32 = std::env::var("RANDOM_PROGRAMS").map_or(1_000, |count| count.parse().unwrap());
    let first: u32 = std::env::var("RANDOM_FIRST").map_or(1, |first| first.parse().unwrap());
    let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get());
    // Everything inside `scope` is finished when it returns, and a thread that fails lets the test fail.
    let sums: Vec<(usize, usize)> = std::thread::scope(|scope| {
        let mut running = Vec::new();
        for thread in 0..threads {
            // Each thread takes the next program that is not taken by the others: 0, 16, 32 ... and 1, 17, 33 ...
            running.push(scope.spawn(move || {
                let mut sum = (0, 0);
                for seed in (first..first + count).skip(thread).step_by(threads) {
                    let (plain, short) = try_program(seed);
                    sum = (sum.0 + plain, sum.1 + short);
                }
                sum
            }));
        }
        running.into_iter().map(|thread| thread.join().unwrap()).collect()
    });
    let before: usize = sums.iter().map(|sum| sum.0).sum();
    let after: usize = sums.iter().map(|sum| sum.1).sum();
    println!("{count} programs: {before} bytes as written, {after} optimized");
}
