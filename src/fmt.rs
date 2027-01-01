//! `grizzly fmt`: the one style of the language, the style of the book's code,
//! printed from the tokens (research.md R7). The comments and the author's
//! line breaks are kept; what changes is the space between tokens, the
//! indentation, the place of braces and one statement per line.

use crate::diag::Diags;
use crate::lexer::{lex, lex_with_comments, Tok, Token};
use crate::parser::parse_with_angles;
use crate::span::{FileId, Span};

/// The text in the one style, or the errors that keep the file from being
/// read: a file that does not parse is not touched.
pub fn format(file: FileId, src: &str) -> Result<String, Diags> {
    let mut diags = Diags::default();
    let plain = lex(file, src, &mut diags);
    let (_, angles) = parse_with_angles(plain, &mut diags);
    if !diags.is_empty() {
        return Err(diags);
    }
    let mut toks = lex_with_comments(file, src, &mut diags);
    toks.retain(|t| t.tok != Tok::Eof);
    // The `>>` that closes two lists of template arguments is two `>`.
    let mut split = Vec::with_capacity(toks.len());
    for t in toks {
        if t.tok == Tok::Shr && angles.contains(&t.span.lo) {
            let mid = t.span.lo + 1;
            split.push(Token {
                tok: Tok::Gt,
                span: Span { hi: mid, ..t.span },
            });
            split.push(Token {
                tok: Tok::Gt,
                span: Span { lo: mid, ..t.span },
            });
        } else {
            split.push(t);
        }
    }
    let mut printer = Printer::new(src, split);
    printer.angle = printer
        .toks
        .iter()
        .map(|t| matches!(t.tok, Tok::Lt | Tok::Gt) && angles.contains(&t.span.lo))
        .collect();
    Ok(printer.print())
}

/// What the style says of the line that starts at `at`, by the brackets open
/// there, in a file that may not parse yet.
pub struct Line {
    /// The spaces before what goes inside the brackets.
    pub inside: usize,
    /// The spaces before the bracket that closes the last one.
    pub closing: usize,
    /// Whether the line before ends with the bracket it opens.
    pub opened: bool,
}

/// [`Line`], or `None` inside a comment, whose text is the author's.
pub fn line_at(src: &str, at: usize) -> Option<Line> {
    let toks = lex_with_comments(FileId(0), src, &mut Diags::default());
    let split = toks.partition_point(|t| (t.span.hi as usize) <= at && t.tok != Tok::Eof);
    let (before, after) = toks.split_at(split);
    if after.first().is_some_and(|t| (t.span.lo as usize) < at) {
        return None;
    }
    let mut open: Vec<usize> = Vec::new();
    for (i, t) in before.iter().enumerate() {
        match t.tok {
            Tok::LBrace | Tok::LParen | Tok::LBracket => open.push(i),
            Tok::RBrace | Tok::RParen | Tok::RBracket => {
                open.pop();
            }
            _ => {}
        }
    }
    // As in [`Printer::holds_a_closure`], `spawn(() => {` is one step.
    let body = |b: &usize| toks[*b].tok == Tok::LBrace && toks[*b - 1].tok == Tok::Arrow;
    let holds = |(n, group): &(usize, &usize)| {
        toks[**group].tok == Tok::LParen
            && open[n + 1..].iter().filter(|b| body(b)).any(|b| {
                let between = toks[**group].span.hi as usize..toks[*b].span.lo as usize;
                !src[between].contains('\n')
            })
    };
    let steps = open.len() - open.iter().enumerate().filter(holds).count();
    let code = before.iter().rposition(|t| t.tok != Tok::Comment);
    Some(Line {
        inside: 4 * steps,
        closing: 4 * steps.saturating_sub(1),
        opened: code.is_some() && code == open.last().copied(),
    })
}

/// What an opening bracket is.
#[derive(Clone, Copy, PartialEq)]
enum Open {
    /// `{` of a body: a function, a struct, an enum, a statement.
    Block,
    /// `{` of a value: `{ 1, 2 }`, `{ .x = 1 }`, `{}`.
    List,
    /// `(` or `[`.
    Group,
}

struct Printer<'a> {
    src: &'a str,
    toks: Vec<Token>,
    /// For each opening bracket, the index of its closing one.
    close: Vec<Option<usize>>,
    /// For each closing bracket, the index of its opening one.
    open: Vec<Option<usize>>,
    kind: Vec<Option<Open>>,
    /// Whether each token is a `<` or `>` around the parameters or
    /// arguments of a template, written with no spaces.
    angle: Vec<bool>,
}

impl<'a> Printer<'a> {
    fn new(src: &'a str, toks: Vec<Token>) -> Printer<'a> {
        let n = toks.len();
        let mut close = vec![None; n];
        let mut open = vec![None; n];
        let kind = vec![None; n];
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..n {
            match toks[i].tok {
                Tok::LBrace | Tok::LParen | Tok::LBracket => stack.push(i),
                Tok::RBrace | Tok::RParen | Tok::RBracket => {
                    if let Some(o) = stack.pop() {
                        close[o] = Some(i);
                        open[i] = Some(o);
                    }
                }
                _ => {}
            }
        }
        let mut p = Printer {
            src,
            toks,
            close,
            open,
            kind,
            angle: vec![false; n],
        };
        let mut kind = vec![None; n];
        for i in 0..n {
            kind[i] = match p.toks[i].tok {
                Tok::LParen | Tok::LBracket => Some(Open::Group),
                Tok::LBrace => Some(p.brace_kind(i, &kind)),
                _ => None,
            };
        }
        p.kind = kind;
        p
    }

    fn text(&self, i: usize) -> &'a str {
        let s = self.toks[i].span;
        &self.src[s.lo as usize..s.hi as usize]
    }

    fn tok(&self, i: usize) -> &Tok {
        &self.toks[i].tok
    }

    /// Whether token `p` is in the head of an `extend`, before its `{`.
    fn in_extend(&self, p: usize) -> bool {
        let mut k = p;
        loop {
            match self.tok(k) {
                Tok::Extend => return true,
                Tok::LBrace | Tok::RBrace | Tok::Semi | Tok::Colon => return false,
                _ if k == 0 => return false,
                _ => k -= 1,
            }
        }
    }

    /// The token before `i` that is not a comment.
    fn before(&self, i: usize) -> Option<usize> {
        (0..i).rev().find(|&j| *self.tok(j) != Tok::Comment)
    }

    /// A `{` that starts a value follows `=`, `(`, `[`, `,`, `return` or
    /// another value's `{`; every other `{` starts a body.
    fn brace_kind(&self, i: usize, known: &[Option<Open>]) -> Open {
        match self.before(i) {
            Some(j) => match self.tok(j) {
                Tok::Eq | Tok::LParen | Tok::LBracket | Tok::Comma | Tok::Return => Open::List,
                Tok::LBrace if known[j] == Some(Open::List) => Open::List,
                _ => Open::Block,
            },
            None => Open::Block,
        }
    }

    /// The source between an opening bracket and its closing one spans lines.
    fn multiline(&self, o: usize) -> bool {
        match self.close[o] {
            Some(c) => {
                let lo = self.toks[o].span.hi as usize;
                let hi = self.toks[c].span.lo as usize;
                self.src[lo..hi].contains('\n')
            }
            None => false,
        }
    }

    /// The newlines of the source between token `i - 1` and token `i`.
    fn newlines(&self, i: usize) -> usize {
        let lo = self.toks[i - 1].span.hi as usize;
        let hi = self.toks[i].span.lo as usize;
        self.src[lo..hi].matches('\n').count()
    }

    fn is_block(&self, o: usize) -> bool {
        self.kind[o] == Some(Open::Block) && self.multiline(o)
    }

    /// The token ends a value: what follows it is a binary operator.
    fn ends_value(&self, j: usize) -> bool {
        matches!(
            self.tok(j),
            Tok::Ident(_)
                | Tok::Int(_)
                | Tok::Float(_)
                | Tok::Char(_)
                | Tok::Str(_)
                | Tok::True
                | Tok::False
                | Tok::None
                | Tok::Void
                | Tok::RParen
                | Tok::RBracket
                | Tok::RBrace
                | Tok::Question
        )
    }

    /// An operator written before its operand: `-x`, `!ok`, `~m`, `&a`.
    fn is_prefix(&self, i: usize) -> bool {
        matches!(
            self.tok(i),
            Tok::Minus | Tok::Bang | Tok::Tilde | Tok::Amp | Tok::Star
        ) && !self.before(i).is_some_and(|j| self.ends_value(j))
    }

    /// The `!` of an error union, `u32!Error`, written with no spaces.
    fn is_union(&self, i: usize) -> bool {
        *self.tok(i) == Tok::Bang
            && self.before(i).is_some_and(|j| {
                matches!(
                    self.tok(j),
                    Tok::Ident(_) | Tok::Void | Tok::RBracket | Tok::Question
                ) || self.angle[j]
            })
    }

    /// The token ends an attribute: `@test`, or the `)` of `@trap(div)`.
    fn ends_attribute(&self, j: usize) -> bool {
        match self.tok(j) {
            Tok::Ident(_) => j > 0 && *self.tok(j - 1) == Tok::At,
            Tok::RParen => self.open[j].is_some_and(|o| o >= 2 && *self.tok(o - 2) == Tok::At),
            _ => false,
        }
    }

    /// The first token of the top-level item that ends at `j`.
    fn item_start(&self, j: usize, depth_zero: &[bool]) -> usize {
        let mut k = j;
        while k > 0 {
            let p = k - 1;
            if depth_zero[p] && matches!(self.tok(p), Tok::Semi | Tok::RBrace) {
                break;
            }
            k = p;
        }
        while k < j && *self.tok(k) == Tok::Comment {
            k += 1;
        }
        k
    }

    fn print(&self) -> String {
        let n = self.toks.len();
        // Whether each token is outside every bracket once it is written.
        let mut d = 0usize;
        let depth_zero: Vec<bool> = self
            .toks
            .iter()
            .map(|t| {
                match t.tok {
                    Tok::LBrace | Tok::LParen | Tok::LBracket => d += 1,
                    Tok::RBrace | Tok::RParen | Tok::RBracket => d = d.saturating_sub(1),
                    _ => {}
                }
                d == 0
            })
            .collect();
        let mut out = String::new();
        let mut stack: Vec<usize> = Vec::new();
        for i in 0..n {
            if i > 0 {
                let lines = self.lines_before(i, &stack, &depth_zero);
                if lines > 0 {
                    for _ in 0..lines {
                        out.push('\n');
                    }
                    let mut depth = stack.iter().filter(|&&o| self.indents(o)).count();
                    let closes_top =
                        matches!(self.tok(i), Tok::RBrace | Tok::RParen | Tok::RBracket)
                            && stack
                                .last()
                                .is_some_and(|&o| self.close[o] == Some(i) && self.indents(o));
                    if closes_top {
                        depth -= 1;
                    }
                    // `from(...)` on the line after a signature continues it
                    // (Chapter 18).
                    let from = matches!(self.tok(i), Tok::Ident(s) if s == "from")
                        && *self.tok(i - 1) == Tok::RParen
                        && i + 1 < n
                        && *self.tok(i + 1) == Tok::LParen;
                    if from {
                        depth += 1;
                    }
                    for _ in 0..depth {
                        out.push_str("    ");
                    }
                } else if self.space(i) {
                    out.push(' ');
                }
            }
            // A comment is the author's text, kept to the last space; only
            // the line ending is the file's.
            let text = self.text(i);
            if *self.tok(i) == Tok::Comment {
                out.push_str(&text.trim_end_matches('\r').replace("\r\n", "\n"));
            } else {
                out.push_str(text);
            }
            match self.tok(i) {
                Tok::LBrace | Tok::LParen | Tok::LBracket => stack.push(i),
                Tok::RBrace | Tok::RParen | Tok::RBracket
                    if stack.last().is_some_and(|&o| self.close[o] == Some(i)) =>
                {
                    stack.pop();
                }
                _ => {}
            }
        }
        out.push('\n');
        // A file written with CRLF, as Git checks it out on Windows, keeps it.
        if self.src.contains("\r\n") {
            out = out.replace('\n', "\r\n");
        }
        out
    }

    /// An opening bracket indents the lines inside it when they are lines of
    /// their own.
    fn indents(&self, o: usize) -> bool {
        self.multiline(o) && !self.holds_a_closure(o)
    }

    /// A call whose lines are only the body of the closure in it, as
    /// `workers.spawn(() => {`: the body has one step, and `});` none.
    fn holds_a_closure(&self, o: usize) -> bool {
        let Some(end) = self.close[o].filter(|_| *self.tok(o) == Tok::LParen) else {
            return false;
        };
        let together = |from: usize, to: usize| (from + 1..=to).all(|k| self.newlines(k) == 0);
        (o + 1..end)
            .take_while(|&k| self.newlines(k) == 0)
            .find(|&k| self.is_block(k) && self.multiline(k))
            .and_then(|b| self.close[b])
            .is_some_and(|b| together(b, end))
    }

    /// The number of line breaks before token `i`: 0 keeps it on the line, 2
    /// leaves one blank line.
    fn lines_before(&self, i: usize, stack: &[usize], depth_zero: &[bool]) -> usize {
        let p = i - 1;
        let source = self.newlines(i).min(2);
        let t = self.tok(i);
        let prev = self.tok(p);
        // A line comment ends its line.
        if *prev == Tok::Comment && self.text(p).starts_with("//") {
            return source.max(1);
        }
        // A comment at the end of a line stays there.
        if *t == Tok::Comment && source == 0 {
            return 0;
        }
        let opens_block = |j: usize| self.is_block(j);
        let closes_block = |j: usize| self.open[j].is_some_and(|o| self.is_block(o));
        // A body's brace stays on the line of its declaration, and `else`
        // on the line of the brace before it.
        // A block that is a statement of its own starts its line.
        let statement = matches!(prev, Tok::Semi | Tok::Comment)
            || (*prev == Tok::RBrace && closes_block(p))
            || (*prev == Tok::LBrace && opens_block(p));
        if *t == Tok::LBrace && self.kind[i] == Some(Open::Block) && !statement {
            return 0;
        }
        if *t == Tok::Else && *prev == Tok::RBrace {
            return 0;
        }
        let top = stack.last().copied();
        let in_body = top.is_none_or(opens_block);
        let mut forced = false;
        if *prev == Tok::LBrace && opens_block(p) {
            forced = true;
        }
        if *t == Tok::RBrace && closes_block(i) {
            forced = true;
        }
        if *prev == Tok::Semi && in_body {
            forced = true;
        }
        if *prev == Tok::RBrace
            && closes_block(p)
            && in_body
            && !matches!(t, Tok::Else | Tok::Semi | Tok::Comma | Tok::RParen)
        {
            forced = true;
        }
        if self.ends_attribute(p) && *t != Tok::LParen && top.is_none() {
            forced = true;
        }
        // No blank line just inside a body.
        let mut lines = if forced { source.max(1) } else { source };
        if (*prev == Tok::LBrace || *t == Tok::RBrace) && lines > 1 {
            lines = 1;
        }
        // At the top level, a blank line after a body and after the imports.
        if top.is_none() && depth_zero[p] && !matches!(t, Tok::Semi | Tok::Comment) {
            if *prev == Tok::RBrace && opens_block_closed(self, p) {
                lines = 2;
            }
            if *prev == Tok::Semi {
                let start = self.item_start(p, depth_zero);
                let next_import = *t == Tok::Import;
                if *self.tok(start) == Tok::Import && !next_import {
                    lines = 2;
                }
            }
        }
        lines
    }

    /// Whether one space separates token `i` from the one before it on the
    /// same line.
    fn space(&self, i: usize) -> bool {
        let p = i - 1;
        let t = self.tok(i);
        let prev = self.tok(p);
        if *t == Tok::Comment || *prev == Tok::Comment {
            return true;
        }
        match (prev, t) {
            (Tok::LBrace, Tok::RBrace) => return false,
            (Tok::LBrace, _) | (_, Tok::RBrace) => return true,
            (Tok::LParen | Tok::LBracket, _) | (_, Tok::RParen | Tok::RBracket) => return false,
            // `enum Baud : u32`, unlike `case X:`.
            (Tok::Ident(_), Tok::Colon) if p > 0 && *self.tok(p - 1) == Tok::Enum => return true,
            // `struct Ring : Zero`, `struct Queue<T, usize N> : Zero`,
            // `pool Tasks : Task[16]`.
            (Tok::Ident(_), Tok::Colon)
                if p > 0 && matches!(self.tok(p - 1), Tok::Struct | Tok::Pool) =>
            {
                return true
            }
            (Tok::Gt, Tok::Colon) if self.angle[p] => return true,
            // `extend u32 : Sensor`, `extend clock.Tick : Sensor`.
            (_, Tok::Colon) if self.in_extend(p) => return true,
            (_, Tok::Comma | Tok::Semi | Tok::Colon | Tok::Question) => return false,
            (Tok::Comma | Tok::Semi | Tok::Colon, _) => return true,
            (Tok::At, _) => return false,
            (Tok::DotDot, _) | (_, Tok::DotDot) => return false,
            (Tok::Dot, _) => return false,
            (_, Tok::Dot) => return false,
            _ => {}
        }
        // `Queue<u8, 4>`, `pick<u32>(...)`.
        if self.angle[i] || (self.angle[p] && *prev == Tok::Lt) {
            return false;
        }
        // `pick<u32>(...)`, `Entry<K, V>[N]`, `Box<u8>!E`.
        if self.angle[p] && matches!(t, Tok::LParen | Tok::LBracket | Tok::Bang) {
            return false;
        }
        if self.is_union(i) || (p > 0 && self.is_union(p)) {
            return false;
        }
        if self.is_prefix(p) {
            return false;
        }
        // `[job] () => ...`, unlike the call `handlers[0](...)`.
        if *t == Tok::LParen && *prev == Tok::RBracket {
            let after = self.close[i]
                .map(|c| c + 1)
                .filter(|c| *c < self.toks.len());
            return after.is_some_and(|c| *self.tok(c) == Tok::Arrow);
        }
        match t {
            // A piece of a constant text: `"ação"[0..2]`.
            Tok::LBracket if matches!(prev, Tok::Str(_)) => false,
            Tok::LParen | Tok::LBracket => !matches!(
                prev,
                Tok::Ident(_) | Tok::RParen | Tok::RBracket | Tok::Void | Tok::Fn
            ),
            _ => true,
        }
    }
}

/// The `}` at `p` closes a body that spans lines.
fn opens_block_closed(pr: &Printer, p: usize) -> bool {
    pr.open[p].is_some_and(|o| pr.is_block(o))
}

#[cfg(test)]
mod tests {
    use super::format;
    use crate::span::FileId;

    fn fmt(src: &str) -> String {
        let out = format(FileId(0), src).unwrap_or_else(|_| panic!("does not parse:\n{src}"));
        // Formatting twice changes nothing.
        let again = format(FileId(0), &out).expect("its own output parses");
        assert_eq!(out, again, "not idempotent");
        out
    }

    #[test]
    fn a_piece_of_a_constant_text_has_no_space() {
        let src = "void main() {\n    str s = \"one\"[0..2];\n}\n";
        assert_eq!(fmt(src), src);
    }

    #[test]
    fn the_messy_program_of_chapter_2() {
        assert_eq!(
            fmt("import std.io;\nvoid main(){\nio.println(\"Olá, mundo!\");}\n"),
            "import std.io;\n\nvoid main() {\n    io.println(\"Olá, mundo!\");\n}\n"
        );
    }

    #[test]
    fn from_on_its_own_line_continues_the_signature() {
        assert_eq!(
            fmt("void add(ref L items, str name)\nfrom(items: name) {\n}\n"),
            "void add(ref L items, str name)\n    from(items: name) {\n}\n"
        );
    }

    #[test]
    fn spaces_around_operators_and_after_commas() {
        assert_eq!(
            fmt("void main() {\n    i32 x=add(1,2)*-3;\n    bool b=!(x<2)&&x!=4;\n}\n"),
            "void main() {\n    i32 x = add(1, 2) * -3;\n    bool b = !(x < 2) && x != 4;\n}\n"
        );
    }

    #[test]
    fn ranges_unions_optionals_and_fields_stay_tight() {
        assert_eq!(
            fmt("u32 ? find(const u8 [] xs) {\n    for (i in 0 .. xs . len()) {\n        u8 c = xs [ i ];\n    }\n    return none;\n}\nvoid ! E go() {\n}\n"),
            "u32? find(const u8[] xs) {\n    for (i in 0..xs.len()) {\n        u8 c = xs[i];\n    }\n    return none;\n}\n\nvoid!E go() {\n}\n"
        );
    }

    #[test]
    fn one_statement_per_line_and_braces_on_the_declaration() {
        assert_eq!(
            fmt("void main()\n{\n    u8 a = 1; u8 b = 2;\n    if (a < b)\n    {\n        a = b; }\n    else { b = a;\n    }\n}\n"),
            "void main() {\n    u8 a = 1;\n    u8 b = 2;\n    if (a < b) {\n        a = b;\n    } else {\n        b = a;\n    }\n}\n"
        );
    }

    #[test]
    fn a_body_on_one_line_stays_on_one_line() {
        let src = "struct Point { i32 x; i32 y; }\nstruct Size { i32 w; }\n\nvoid main() {\n    for (p in ps) { io.print(\"{} \", p); }\n}\n";
        assert_eq!(fmt(src), src);
    }

    #[test]
    fn values_in_braces() {
        assert_eq!(
            fmt("void main() {\n    u8[3] a={1,2,3};\n    u8[3] z={ };\n    Alarm w={.at={.hour=6},.on=true};\n}\n"),
            "void main() {\n    u8[3] a = { 1, 2, 3 };\n    u8[3] z = {};\n    Alarm w = { .at = { .hour = 6 }, .on = true };\n}\n"
        );
    }

    #[test]
    fn comments_and_blank_lines_are_kept() {
        assert_eq!(
            fmt("// top  \nimport std.io;\n\n\n\n/* a\n   block */\nvoid main() {\n\n    // inside\n    f(); // after\n\n\n    g();\n\n}\n"),
            "// top  \nimport std.io;\n\n/* a\n   block */\nvoid main() {\n    // inside\n    f(); // after\n\n    g();\n}\n"
        );
    }

    #[test]
    fn attributes_switches_and_enums() {
        assert_eq!(
            fmt("@trap ( div ) @test void t(){\nswitch(c){\ncase Cmd.On:f();\ncase - 1 : g();\n}\n}\nenum Baud:u32 { Slow = 9600 }\n"),
            "@trap(div)\n@test\nvoid t() {\n    switch (c) {\n        case Cmd.On: f();\n        case -1: g();\n    }\n}\n\nenum Baud : u32 { Slow = 9600 }\n"
        );
    }

    #[test]
    fn templates_keep_their_angles_tight() {
        assert_eq!(
            fmt("pub struct Queue < T , usize N >:Zero where N>0 { T[N] data; }\nvoid f(){ Box < Pair < u8 , u16 >> b = {}; u32 x = pick < u32 > (a < b, c); }\n"),
            "pub struct Queue<T, usize N> : Zero where N > 0 { T[N] data; }\nvoid f() { Box<Pair<u8, u16>> b = {}; u32 x = pick<u32>(a < b, c); }\n"
        );
    }

    #[test]
    fn interfaces_and_extend() {
        assert_eq!(
            fmt("struct Pair<T>:Show if T:Show { T a; }\nextend u32:Sensor { }\nextend clock.Tick:Sensor { }\nvoid log(ref dyn Sensor s) { }\n"),
            "struct Pair<T> : Show if T: Show { T a; }\nextend u32 : Sensor {}\nextend clock.Tick : Sensor {}\nvoid log(ref dyn Sensor s) {}\n"
        );
    }

    #[test]
    fn a_file_with_crlf_keeps_it() {
        let src = "import std.io; // top\r\n\r\nvoid main() {\r\n    io.println(\"x\");\r\n}\r\n";
        assert_eq!(fmt(src), src);
        assert_eq!(
            fmt("void main(){\r\nf();}\r\n"),
            "void main() {\r\n    f();\r\n}\r\n"
        );
    }

    #[test]
    fn an_array_of_an_instance_keeps_its_brackets_on_the_type() {
        assert_eq!(
            fmt("struct S {\n    Entry<K, V> [N] entries;\n}\n"),
            "struct S {\n    Entry<K, V>[N] entries;\n}\n"
        );
    }

    #[test]
    fn the_body_of_a_closure_in_a_call_has_one_step() {
        let src = "void main() {\n    workers.spawn([tx] () => {\n        select {\n            case tx.send(1) {\n                f();\n            } else {\n                return;\n            }\n            default {\n            }\n        }\n    });\n    each(xs,\n        b => {\n            f();\n        });\n    held[0](1);\n}\n";
        assert_eq!(fmt(src), src);
    }

    #[test]
    fn a_file_that_does_not_parse_is_refused() {
        assert!(format(FileId(0), "void main() { if (true) return; }").is_err());
    }
}
