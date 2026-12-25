//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The bytes that come out of the translator.
//!
//! What a program *does* is tested in the emulator. Here is what an emulator cannot notice: that the
//! bytes themselves stay what they are, and that nothing superfluous is in them.

use mote_machine::function;
use mote_machine::instruction as code;
use mote_machine::program::Program;
use mote_translator::{translate, translate_as_written, Translation};

/// The only file there is: the names for the radio.
fn files(name: &str) -> Option<String> {
    match name {
        "names.txt" => Some(String::from("2 low\n200 value")),
        _ => None,
    }
}

fn translated(text: &str) -> Translation {
    match translate("test.bas", text, &files) {
        Ok(translation) => translation,
        Err(complaint) => panic!("{complaint}\n{text}"),
    }
}

/// The program as it is written: these tests are about the instructions, whatever the optimizer thinks of the program.
fn written(text: &str) -> Translation {
    match translate_as_written("test.bas", text, &files) {
        Ok(translation) => translation,
        Err(complaint) => panic!("{complaint}\n{text}"),
    }
}

/// The instructions alone, without header, tables, data and checksum.
fn instructions(text: &str) -> Vec<u8> {
    let bytes = translated(text).bytes;
    match Program::open(&bytes) {
        Ok(program) => bytes[program.start()..program.end()].to_vec(),
        Err(fault) => panic!("{fault:?}\n{text}"),
    }
}

/// **If this fails, sensors in the field can no longer run what the translator writes.** Until the
/// first one is deployed, that is allowed: check the change, and put the new bytes here.
#[test]
#[rustfmt::skip]
fn a_whole_program_byte_by_byte() {
    let text = "\
'$stub: adc.read 999
'$names: 'names.txt'
dim list(9)
for i = 1 to 8 : list(i) = adc.read(2) : next
restore more : read low
if list(8) < low then warn list(8) \\ 10
sleep 3600
data 5
more: data -300
sub warn (value)
  radio.send \"low\", value
end sub
";
    let mut expected: Vec<u8> = vec![
        0xa1, // a program, version 1
        56, 0, // length
        5, // stack: the argument of `warn`, two cells for its way back, and two to calculate
        0x11, // one stub, one array
        2, 0, // two variables
        12, 0, // and ten elements, so this is the first cell behind the array
        function::ADC_READ, 0xe7, 0x03, // 999 without adc.read
    ];
    // An instruction with its operand in one byte, and two instructions in one byte.
    let row = |instruction, operand| code::to_row(instruction, operand).unwrap();
    let pair = |first, second| code::pair(first, second).unwrap();
    // The first variables have the places 0, 1, 2, 4, 5, 6, 8 ... and the slots of a procedure 3, 7, 11 ...
    let (i, low, value) = (0, 1, 3);
    // An array's number is counted twice, and one is added to store into it.
    let (from_list, to_list) = (0, 1);
    expected.extend([
        code::RESTORE, 47, 0, // because the program reads data
        pair(row(code::NUMBER, 1), row(code::STORE, i)),
        pair(row(code::NUMBER, 2), row(code::DEVICE, function::ADC_READ)), // the next round begins here
        row(code::LOAD, i),
        row(code::ELEMENT, to_list),
        row(code::NUMBER, 8),
        row(code::NEXT, i), 250, // 6 bytes back
        code::RESTORE, 48, 0,
        code::READ,
        row(code::STORE, low),
        row(code::NUMBER, 8),
        row(code::ELEMENT, from_list),
        row(code::LOAD, low),
        pair(code::LESS, code::JUMP_ZERO), 6,
        row(code::NUMBER, 8),
        row(code::ELEMENT, from_list),
        row(code::NUMBER, 10),
        code::DIVIDE,
        code::CALL, 4,
        code::HUNDREDS, 36,
        row(code::DEVICE, function::TIME_SLEEP),
        code::END,
        1, 2 << 2, // `warn`: one argument, no variables of its own, two cells to calculate
        row(code::NUMBER, 2), // `low` in the list of names
        pair(row(code::LOAD, value), row(code::DEVICE, function::RADIO_SEND)),
        code::LEAVE,
        row(code::NUMBER, 5), // the data
        code::NUMBER_SHORT, 0xd4, 0xfe,
        code::END,
    ]);
    let checksum = mote_machine::program::checksum(&expected);
    expected.extend(checksum.to_le_bytes());
    let bytes = written(text).bytes;
    assert_eq!(bytes, expected);
    // The same once more in numbers: the names above would still fit if somebody changed a number.
    let numbers: Vec<String> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(
        numbers.join(" "),
        "a1 38 00 05 11 02 00 0c 00 04 e7 03 07 2f 00 e8 ca 60 99 38 a0 fa 07 30 00 01 81 38 98 61 d1 06 38 98 3a 25 0c \
         04 10 24 77 00 01 08 32 ab 03 35 05 d4 fe 00 7a 2f cd 16"
    );
}

/// What a program does not use takes no flash.
#[test]
fn what_is_not_used_is_left_out() {
    let text = "print \"a\" : end";
    let plain = translated(text).bytes;
    for superfluous in [
        "sub unused : print total : unused : end sub",
        "dim list(100)",
        "data 1, 2, 3",
        "const ten = 10",
        "'$stub: adc.read 999",
        "print \"never\" : goto nowhere\nnowhere: total = total + 1",
        "do : loop",
        "for i = 1 to 3 : print i : next : if x then print x else goto again\nagain:",
    ] {
        assert_eq!(translated(&format!("{text}\n{superfluous}\n")).bytes, plain, "{superfluous}");
    }
}

/// Different ways to write the same, and the same bytes.
#[test]
fn the_shortest_form_is_found() {
    for (long, short) in [
        ("x = x + 5 : print x", "x = 5 + x : print x"),
        ("x = x + (-5) : print x", "x = x - 5 : print x"),
        ("if x <> 0 then print x", "if x then print x"),
        ("if not (x = 5) then print x", "if x <> 5 then print x"),
        ("if (x + 5) = 0 then print x", "if not x + 5 <> 0 then print x"),
        ("print not not x; -(-x); not not not x", "print x; x; not x"),
        ("print 24& * 60 * 60", "print 86400"),
        ("const a = 5, b = a * 2 : print b + 1", "print 11"),
        ("if 1 then print \"a\" else print \"b\"", "print \"a\""),
        ("while 0 : print \"a\" : wend", ""),
        ("10 print 1\n20 print 2", "print 1 : print 2"),
        ("if x then goto 10 else goto 20\n10 print 1\n20 print 2", "if x then print 1\nprint 2"),
        ("do : x = x + 1 : if y then exit do\nprint x : loop", "10 x = x + 1 : if y = 0 then print x : goto 10"),
        ("let x = 5 : ? x", "x = 5 : print x"),
        // A `restore` is only for a program that reads. This one leads to the end of the values.
        ("restore : print 1\ndata 5", "print 1"),
        ("restore last : print 1\ndata 5\nlast:", "print 1"),
        ("call show(1, 2)\nsub show (a, b)\nprint a; b\nend sub", "show 1, 2\nsub show (x, y)\nprint x; y\nend sub"),
    ] {
        assert_eq!(instructions(long), instructions(short), "\n{long}\n{short}");
    }
    // One byte for a small number and for a small round one, then two, three, five.
    for (number, length) in [
        ("0", 1),
        ("15", 1),
        ("16", 2),
        ("100", 1),
        ("1600", 1),
        ("1700", 2),
        ("2047", 2),
        ("2048", 3),
        ("25500", 2),
        ("25600", 3),
        ("32767", 3),
        ("32769&", 5),
        // A number can also be the opposite one and one more instruction, if that is shorter.
        ("32768&", 4),
        ("-1", 2),
        ("-15", 2),
        ("-16", 3),
        ("-1600", 2),
        ("-1700", 3),
        ("-32768&", 3),
        ("-32769&", 5),
        ("-2147483647 - 1", 5),
    ] {
        // Some numbers share their byte with the instruction behind them, but not with this one. In front of the number:
        // number 2. Behind it: dac.write, end.
        assert_eq!(instructions(&format!("dac.write 2, {number}")).len(), length + 3, "{number}");
    }
    // With a changed sign -16 would take three bytes too, but two instructions.
    assert_eq!(instructions("print -16")[0], code::NUMBER_SHORT);
}

/// The variables that are used most have the short instructions, wherever they stand in the program.
#[test]
fn the_most_used_variables_come_first() {
    let mut text = String::new();
    for number in 0..40 {
        text.push_str(&format!("v{number} = {number} : print v{number}\n"));
    }
    for _ in 0..5 {
        text.push_str("print v39\n");
    }
    assert_eq!(translated(&text).variables[0], "v39");
}

/// Only the first variables have bytes that stand for two instructions. One that needs them comes first, even if others
/// are used more.
#[test]
fn a_variable_gets_the_number_that_makes_the_program_shortest() {
    let mut text = String::from("do\n");
    for name in ["a", "b", "c", "d", "e", "f"] {
        // Nothing here has such a byte: read, store, and load for `dac.write`.
        text.push_str(&format!("read {name} : dac.write {name}, {name} : dac.write {name}, {name}\n"));
    }
    text.push_str("counter = counter + 1 : if counter = 1 then sleep 60\nloop\ndata 1");
    let translation = translated(&text);
    let place = translation.variables.iter().position(|name| name == "counter").unwrap();
    assert!(place < 6, "counter has place {place}");
    let one = code::to_row(code::NUMBER, 1).unwrap();
    let add = code::to_row(code::ADD_TO, code::place_of_variable(place) as u8).unwrap();
    assert!(translation.bytes.contains(&code::pair(one, add).unwrap()));
}

/// `const debug = 0` switches a part of the program off completely, loops and calls included.
#[test]
fn what_never_runs_is_left_out() {
    let text = |debug: i32| {
        format!(
            "'$names: 'names.txt'
             const debug = {debug}
             do
               if debug then
                 for i = 1 to 3 : show i : next
                 do while x < 5 : x = x + 1 : loop
               end if
               print \"a\" : sleep 1
             loop
             sub show (value)
               radio.send \"value\", value
             end sub"
        )
    };
    assert_eq!(translated(&text(0)).bytes, translated("do : print \"a\" : sleep 1 : loop").bytes);
    assert!(translated(&text(1)).bytes.len() > translated(&text(0)).bytes.len());
}

/// Two instructions that often follow each other share a byte, but never with a label between them.
#[test]
fn two_instructions_in_one_byte() {
    let row = |instruction, operand| code::to_row(instruction, operand).unwrap();
    let (load, one) = (row(code::LOAD, 0), row(code::NUMBER, 1));
    let counts = instructions("do : x = x + 1 : dac.write 5, x and 1 : loop");
    assert_eq!(counts[0], code::pair(one, row(code::ADD_TO, 0)).unwrap());
    assert!(counts.contains(&code::pair(load, one).unwrap()));
    // Both branches end in the same way here, so one of them jumps to the `1` of the other one, and it stands alone.
    let bits = "do : x = pin.read(1) : y = pin.read(2)
                if pin.read(3) then dac.write 5, x and 1 else dac.write 5, y and 1
                loop";
    assert!(instructions(bits).contains(&one));
    // A number below zero is made of two instructions, and the pair would skip the second one.
    let below_zero = instructions("do : dac.write 5, adc.read(-5) : loop");
    let read = row(code::DEVICE, function::ADC_READ);
    assert!(below_zero.windows(3).any(|three| three == [row(code::NUMBER, 5), code::NEGATIVE, read]));
    // A comparison shares its byte with a jump forward, but not with one that needs two bytes for the distance.
    let forward = |lines: usize| {
        instructions(&format!("do\nx = pin.read(1)\nif x < 3 then\n{}end if\nloop", "print x\n".repeat(lines)))
    };
    let both = code::pair(code::LESS, code::JUMP_ZERO).unwrap();
    assert!(forward(5).contains(&both));
    assert!(!forward(100).contains(&both));
    assert!(forward(100).windows(2).any(|two| two == [code::LESS, code::JUMP_ZERO_LONG]));
}

/// Every jump takes as few bytes as it can: two or three.
#[test]
fn jumps_grow_only_when_they_have_to() {
    // `print 1` is three bytes with the end of the line, and `print 16` is three as well: here the number takes two
    // bytes, and one of them stands for two instructions.
    let ones = |count: usize| "print 1\n".repeat(count);
    let last = |bytes: &[u8], count: usize| bytes[bytes.len() - count..].to_vec();
    let length = |text: &str| instructions(text).len() - 1;
    assert_eq!((length("print 1"), length("print 16"), length("print")), (3, 3, 1));

    // Forward over 255 and 256 bytes, behind the two bytes of the condition.
    let forward = |inside: &str| instructions(&format!("if pin.read(1) then\n{inside}end if"))[2..5].to_vec();
    assert_eq!(forward(&ones(85))[..2], [code::JUMP_ZERO, 255]);
    assert_eq!(forward(&format!("{}print\n", ones(85))), [code::JUMP_ZERO_LONG, 0, 1]);

    // Back over 256 and 257 bytes, which includes the jump itself. There is no `end`, because the loop has none
    // either.
    let near = instructions(&format!("do\n{}print : print\nloop", ones(84)));
    let far = instructions(&format!("do\n{}loop", ones(85)));
    assert_eq!(last(&near, 2), [code::JUMP_BACK, 0]);
    assert_eq!(last(&far, 3), [code::JUMP_LONG, 0xfe, 0xfe]);

    // The end of a `for`, over 256 and 257 bytes: the limit and the `next` belong to them. The long form is made of
    // single instructions.
    let near = instructions(&format!("for i = 1 to 9\n{}print\nnext", ones(84)));
    let row = |instruction, operand| code::to_row(instruction, operand).unwrap();
    assert_eq!(last(&near, 4), [row(code::NUMBER, 9), row(code::NEXT, 0), 0, code::END]);
    let far = instructions(&format!("for i = 1 to 9\n{}print : print\nnext", ones(84)));
    let one = code::pair(row(code::NUMBER, 1), row(code::ADD_TO, 0)).unwrap();
    assert_eq!(
        last(&far, 8)[..5],
        [row(code::NUMBER, 9), one, row(code::LOAD, 0), code::GREATER_OR_EQUAL, code::JUMP_NOT_ZERO_LONG]
    );

    // A long jump does not make the short one inside it longer.
    let inside = instructions(&format!("do\nif pin.read(1) then print 2\n{}loop", ones(90)));
    assert_eq!(inside[2..4], [code::JUMP_ZERO, 3]);
}

/// A call takes two bytes as long as the procedure is near, on either side.
#[test]
fn calls_are_short() {
    let bytes = |lines: usize| {
        let body = "print n\n".repeat(lines);
        instructions(&format!(
            "do : a 1 : a 2 : loop\nsub a (n)\n{body}if n > 5 then b n\nend sub\nsub b (n)\n{body}a n\na n\nend sub"
        ))
    };
    assert!(bytes(5).contains(&code::CALL) && bytes(5).contains(&code::CALL_BACK));
    assert!(!bytes(5).contains(&code::CALL_LONG));
    assert!(bytes(90).contains(&code::CALL_LONG));
}

/// The opposite condition is as long as the condition itself. So a jump can nearly always ask for the false one, which
/// may share its byte with a comparison.
#[test]
fn conditions_turn_around() {
    for (text, shorter) in [
        ("do : x = x + 1 : loop until x > 5", "do : x = x + 1 : loop while x <= 5"),
        ("do until x = 5 : x = x + 1 : loop", "do while x <> 5 : x = x + 1 : loop"),
        (
            "do : x = x + 1 : if x > 5 or y < 3 then exit do\nloop",
            "do : x = x + 1 : if not (x <= 5 and y >= 3) then exit do\nloop",
        ),
        ("if not (x = 5 and y = 3) then print x", "if x <> 5 or y <> 3 then print x"),
    ] {
        assert_eq!(instructions(text), instructions(shorter), "\n{text}\n{shorter}");
    }
    let jumps = |text: &str, code: u8| instructions(text).contains(&code);
    assert!(jumps("do : loop while adc.read(1) > 5", code::JUMP_ZERO_BACK));
    assert!(jumps("do : loop until adc.read(1)", code::JUMP_ZERO_BACK));
    // Bits have no opposite that is as short: 2 and 1 are both true, and `2 and 1` is false.
    assert!(jumps("if (adc.read(1) and 1) = 0 then print 5", code::JUMP_NOT_ZERO));
}

/// Everything counts in two bytes, so there is an end. It is found here and not on the sensor.
#[test]
fn a_program_can_be_too_large() {
    // Every line takes five bytes.
    let text = |lines: usize| format!("do\n{}loop\n", "print 10001\n".repeat(lines));
    assert!(translate("test.bas", &text(6_000), &|_| None).is_ok());
    match translate("test.bas", &text(7_000), &|_| None) {
        Ok(_) => panic!("35 KB back in one jump"),
        Err(complaint) => assert_eq!(complaint, "test.bas:1: the program is too large"),
    }
    let straight = "print 10001\n".repeat(14_000);
    match translate("test.bas", &straight, &|_| None) {
        Ok(_) => panic!("70 KB"),
        Err(complaint) => assert_eq!(complaint, "test.bas:1: the program is too large"),
    }
}

/// What a program may have at most. One more is refused, and never cut off without a word.
#[test]
fn limits() {
    // names(3) is "v0, v1, v2".
    let names = |count: usize| (0..count).map(|number| format!("v{number}")).collect::<Vec<_>>().join(", ");
    let variables = |count| format!("read {0} : print {1}\ndata 1", names(count), names(count).replace(',', ";"));
    let parameters = |count| {
        let ones = vec!["1"; count].join(", ");
        format!("show {ones}\nsub show ({0})\nprint {1}\nend sub", names(count), names(count).replace(',', ";"))
    };
    let arrays = |count| {
        let lines: Vec<String> = (0..count).map(|number| format!("dim a{number}(0) : read a{number}(0)")).collect();
        format!("{}\ndata 1", lines.join("\n"))
    };
    // The second array has one cell, and the first all the others.
    let cells = |count: usize| format!("dim a({}), b(0) : read a(0), b(0)\ndata 1", count - 2);
    // Calls inside each other: each one waits for its last argument with 14 others and one more value.
    // The innermost one has fewer arguments, two cells for the way back, and one to calculate.
    let waiting = |count: usize| {
        let few = count - 16 * 15 - 4;
        let ones = |count: usize| vec!["1"; count].join(", ");
        let mut text = format!("x + few({})", ones(few));
        for _ in 0..16 {
            text = format!("x + many({}, {text})", ones(14));
        }
        let many = format!("function many ({})\nmany = v0\nend function", names(15));
        let few = format!("function few ({})\nfew = v0\nend function", names(few));
        format!("read x : print {text}\ndata 1\n{many}\n{few}")
    };
    // One value waits in front of every bracket, and the innermost sum has two.
    let deep = |count: usize| {
        let sum = format!("{}n{}", "n + (".repeat(count - 1), ")".repeat(count - 1));
        format!("show 1 : show 2\nsub show (n)\nprint {sum}\nend sub")
    };
    let own = |count: usize| {
        let lines: Vec<String> = (0..count).map(|number| format!("read v{number}")).collect();
        let sum = names(count).replace(',', ";");
        format!("show : show\nsub show\n{}\nprint {sum}\nend sub\ndata 1", lines.join("\n"))
    };
    let brackets = |count| format!("read x : print {}x{}\ndata 1", "(".repeat(count - 1), ")".repeat(count - 1));
    let values = |count| format!("read x : print x{}\ndata 1", " + x".repeat(count - 1));
    let choices = |count| format!("read x : print x{}\ndata 1", " xor x".repeat(count - 1));
    let text = |count| format!("print \"{}\"", "a".repeat(count));

    let too_long = "this calculation is too long. Put a part of it into a variable first";
    // What makes a program of a given size, the limit, and the end of the complaint about one more. `dyn`,
    // because every closure has a type of its own, and a list needs one type for all.
    type Limit<'a> = (&'a dyn Fn(usize) -> String, usize, &'a str);
    let programs: [Limit; 11] = [
        (&variables, 192, "the program has 193 variables, and 192 is the limit"),
        (&parameters, 15, "`show` has 16 parameters, and 15 is the limit"),
        (&own, 63, "`show` has more than 63 parameters and variables"),
        (&deep, 31, "a calculation in `show` holds more than 31 values at once"),
        (&arrays, 15, "the program has 16 arrays, and 15 is the limit"),
        (&cells, 65_535, "the arrays are too large"),
        (&waiting, 255, "the calculations and procedures hold more than 255 values at once"),
        (&brackets, 50, too_long),
        (&values, 500, too_long),
        (&choices, 500, too_long),
        (&text, 255, "a text can have 255 letters"),
    ];
    for (program, limit, words) in programs {
        translated(&program(limit));
        match translate("test.bas", &program(limit + 1), &|_| None) {
            Ok(_) => panic!("{} should be too many: {words}", limit + 1),
            Err(complaint) => assert!(complaint.ends_with(words), "{complaint}"),
        }
    }
}

/// Thirty procedures, and each one calls the next one three times. The stack is measured once for each,
/// not once for each of the 200 billion paths.
#[test]
fn many_layers_of_procedures() {
    let mut text = String::from("print f0(1)\n");
    for number in 0..30 {
        let next = number + 1;
        text.push_str(&format!(
            "function f{number} (n)\nf{number} = f{next}(n) + f{next}(n) + f{next}(n)\nend function\n"
        ));
    }
    text.push_str("function f30 (n)\nf30 = n\nend function\n");
    let translation = written(&text);
    assert!(!translation.recursive);
    match Program::open(&translation.bytes) {
        // Every layer holds the way back, its argument, and one sum that waits. The innermost one
        // calculates with one cell, and the outermost call waits for nothing.
        Ok(program) => assert_eq!(program.stack(), 31 * 3 + 30 + 1),
        Err(fault) => panic!("{fault:?}"),
    }
    let circle =
        "print f(1)\nfunction f (n)\nif n then f = g(n - 1)\nend function\nfunction g (n)\ng = f(n)\nend function";
    assert!(translated(circle).recursive);
}

/// The cells that a program asks for: enough for everything, and not one more.
#[test]
fn the_stack_is_as_large_as_it_has_to_be() {
    let stack = |text: &str| match Program::open(&written(text).bytes) {
        Ok(program) => program.stack(),
        Err(fault) => panic!("{fault:?}"),
    };
    assert_eq!(stack("print 1 + 2 * adc.read(3)"), 3);
    // The argument, two cells for the way back, and two to calculate.
    assert_eq!(stack("print f(1)\nfunction f (n)\nf = n + 1\nend function"), 5);
    // Now the result has a place of its own. Each way out leaves nothing behind for the lines below it.
    let ways = "if n = 5 then exit function\n".repeat(3);
    assert_eq!(stack(&format!("print f(1)\nfunction f (n)\nf = 1\n{ways}f = n + 1\nend function")), 6);
    // A procedure that calls itself is counted until it does so. The machine looks after the rest.
    assert_eq!(stack("show 1\nsub show (n)\nif n < 5 then show n + 1\nend sub"), 2 * (1 + 2));
}
