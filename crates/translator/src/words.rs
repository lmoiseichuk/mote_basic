//! mote_basic project, Copyright (c) 2026 Leonid Moiseichuk under MIT License
//!
//! The words of QuickBASIC. None of them can be the name of a variable, whether this translator knows
//! the word or not, because a program for a sensor should stay a program for QuickBASIC.

/// The words this translator understands.
const KNOWN: &[&str] = &[
    "abs", "and", "as", "call", "case", "const", "data", "declare", "deflng", "dim", "do", "else", "elseif", "end",
    "endif", "exit", "for", "function", "gosub", "goto", "if", "is", "let", "long", "loop", "mod", "next", "not", "or",
    "print", "read", "rem", "restore", "return", "run", "select", "sgn", "shared", "static", "step", "sub", "then",
    "to", "until", "wend", "while", "xor",
];

/// The words it may learn later: they are only work for the translator.
const LATER: &[&str] = &[
    "andalso", "byref", "byval", "cint", "clng", "common", "defint", "enum", "eqv", "erase", "imp", "integer",
    "lbound", "on", "option", "orelse", "stop", "swap", "type", "ubound",
];

/// Words for numbers with a fraction, which would cost the interpreter about 2.6 KB.
const FRACTIONS: &[&str] = &[
    "atn",
    "cdbl",
    "cos",
    "csng",
    "defdbl",
    "defsng",
    "double",
    "exp",
    "fix",
    "int",
    "log",
    "randomize",
    "rnd",
    "sin",
    "single",
    "sqr",
    "tan",
    "timer",
];

/// Words for text variables, which would need memory that a small sensor does not have.
const TEXTS: &[&str] = &[
    "asc", "chr", "defstr", "instr", "lcase", "len", "lset", "ltrim", "mid", "rset", "rtrim", "spc", "str", "string",
    "tab", "ucase", "using", "val",
];

/// Words that make no sense on a sensor: files, printers, the graphics of a PC, pointers, errors.
const FOREIGN: &[&str] = &[
    "access", "alias", "any", "append", "beep", "binary", "bload", "bsave", "cdecl", "chain", "chdir", "circle",
    "clear", "close", "cls", "color", "csrlin", "cvd", "cvi", "cvl", "cvs", "defined", "draw", "dynamic", "eof", "erl",
    "err", "error", "field", "fre", "freefile", "get", "inp", "input", "kill", "lib", "line", "loc", "local", "locate",
    "lock", "lof", "lpos", "lprint", "mkd", "mkdir", "mki", "mkl", "mks", "name", "open", "out", "output", "paint",
    "palette", "pascal", "pcopy", "peek", "pmap", "point", "poke", "pos", "preserve", "preset", "pset", "put",
    "random", "redim", "reset", "resume", "rmdir", "sadd", "screen", "seek", "shell", "stdcall", "stick", "strig",
    "strptr", "system", "unlock", "varptr", "view", "wait", "width", "window", "write",
];

/// Whether the translator understands this word.
pub fn is_known(word: &str) -> bool {
    KNOWN.contains(&word)
}

/// Why a word of QuickBASIC cannot be used here, or `None` if it is not such a word.
pub fn reason(word: &str) -> Option<&'static str> {
    if LATER.contains(&word) {
        return Some("mote_basic does not have this word yet");
    }
    if FRACTIONS.contains(&word) {
        return Some("this word belongs to numbers with a fraction, and mote_basic has only whole ones");
    }
    if TEXTS.contains(&word) {
        return Some("this word belongs to text variables, which mote_basic does not have");
    }
    if FOREIGN.contains(&word) {
        return Some("this word of QuickBASIC has no meaning on a sensor, and it cannot be a name either");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_word_is_in_two_lists() {
        let mut all = Vec::new();
        for list in [KNOWN, LATER, FRACTIONS, TEXTS, FOREIGN] {
            for word in list {
                assert!(!all.contains(word), "{word}");
                all.push(word);
            }
        }
    }
}
