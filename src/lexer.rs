//! Lexer: source text to tokens.

use crate::diag::Diags;
use crate::span::{FileId, Span};

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Ident(String),
    /// An integer literal; the value does not depend on a type yet.
    Int(u128),
    Float(f64),
    Char(char),
    Str(Vec<u8>),
    // Keywords.
    Import,
    Pub,
    Struct,
    Const,
    Ref,
    Auto,
    Void,
    If,
    Else,
    While,
    For,
    In,
    By,
    Rev,
    Break,
    Continue,
    Return,
    True,
    False,
    Enum,
    Switch,
    Select,
    Case,
    Default,
    Is,
    None,
    Try,
    Unsafe,
    Defer,
    Type,
    Where,
    Interface,
    Pool,
    Extend,
    Dyn,
    Fn,
    // Punctuation.
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Semi,
    Dot,
    DotDot,
    /// `=>`, between the parameters of a closure and its body.
    Arrow,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Bang,
    Question,
    At,
    Colon,
    Shl,
    Shr,
    AndAnd,
    OrOr,
    Eq,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    PercentEq,
    AmpEq,
    PipeEq,
    CaretEq,
    ShlEq,
    ShrEq,
    /// A comment, `//` to the end of the line or `/* ... */`; only
    /// [`lex_with_comments`] returns them, for `grizzly fmt`.
    Comment,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub tok: Tok,
    pub span: Span,
}

/// Whether a word is one of the language, and so cannot be a name.
pub fn is_keyword(s: &str) -> bool {
    keyword(s).is_some()
}

fn keyword(s: &str) -> Option<Tok> {
    Some(match s {
        "import" => Tok::Import,
        "pub" => Tok::Pub,
        "struct" => Tok::Struct,
        "const" => Tok::Const,
        "ref" => Tok::Ref,
        "auto" => Tok::Auto,
        "void" => Tok::Void,
        "if" => Tok::If,
        "else" => Tok::Else,
        "while" => Tok::While,
        "for" => Tok::For,
        "in" => Tok::In,
        "by" => Tok::By,
        "rev" => Tok::Rev,
        "break" => Tok::Break,
        "continue" => Tok::Continue,
        "return" => Tok::Return,
        "true" => Tok::True,
        "false" => Tok::False,
        "enum" => Tok::Enum,
        "switch" => Tok::Switch,
        "select" => Tok::Select,
        "case" => Tok::Case,
        "default" => Tok::Default,
        "is" => Tok::Is,
        "none" => Tok::None,
        "try" => Tok::Try,
        "unsafe" => Tok::Unsafe,
        "defer" => Tok::Defer,
        "type" => Tok::Type,
        "interface" => Tok::Interface,
        "pool" => Tok::Pool,
        "extend" => Tok::Extend,
        "dyn" => Tok::Dyn,
        "fn" => Tok::Fn,
        "where" => Tok::Where,
        _ => return None,
    })
}

/// Splits a file into tokens. Invalid characters and literals become `E0001`
/// and are skipped, so the parser still sees the rest of the file.
pub fn lex(file: FileId, src: &str, diags: &mut Diags) -> Vec<Token> {
    lex_mode(file, src, diags, false)
}

/// [`lex`], with every comment kept as a [`Tok::Comment`] whose span is its
/// text (research.md R7).
pub fn lex_with_comments(file: FileId, src: &str, diags: &mut Diags) -> Vec<Token> {
    lex_mode(file, src, diags, true)
}

fn lex_mode(file: FileId, src: &str, diags: &mut Diags, comments: bool) -> Vec<Token> {
    let b = src.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            let start = i;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            if comments {
                out.push(Token {
                    tok: Tok::Comment,
                    span: Span::new(file, start, i),
                });
            }
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let start = i;
            i += 2;
            loop {
                if i + 1 >= b.len() {
                    diags.error(
                        "E0001",
                        Span::new(file, start, start + 2),
                        "unterminated block comment",
                    );
                    i = b.len();
                    break;
                }
                if b[i] == b'*' && b[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                i += 1;
            }
            if comments {
                out.push(Token {
                    tok: Tok::Comment,
                    span: Span::new(file, start, i),
                });
            }
            continue;
        }
        let start = i;
        if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let word = &src[start..i];
            let tok = keyword(word).unwrap_or_else(|| Tok::Ident(word.to_string()));
            out.push(Token {
                tok,
                span: Span::new(file, start, i),
            });
            continue;
        }
        if c.is_ascii_digit() {
            let (tok, end) = number(src, start);
            i = end;
            let span = Span::new(file, start, i);
            match tok {
                Ok(t) => out.push(Token { tok: t, span }),
                Err(msg) => diags.error("E0001", span, msg),
            }
            continue;
        }
        if c == b'\'' {
            let (res, end) = char_lit(b, start);
            i = end;
            let span = Span::new(file, start, i);
            match res {
                Ok(v) => out.push(Token {
                    tok: Tok::Char(v),
                    span,
                }),
                Err(msg) => diags.error("E0001", span, msg),
            }
            continue;
        }
        if c == b'"' {
            let (res, end) = str_lit(b, start);
            i = end;
            let span = Span::new(file, start, i);
            match res {
                Ok(v) => out.push(Token {
                    tok: Tok::Str(v),
                    span,
                }),
                Err(msg) => diags.error("E0001", span, msg),
            }
            continue;
        }
        let three = src.get(i..i + 3).unwrap_or("");
        let two = src.get(i..i + 2).unwrap_or("");
        let (tok, len) = match three {
            "<<=" => (Tok::ShlEq, 3),
            ">>=" => (Tok::ShrEq, 3),
            _ => match two {
                ".." => (Tok::DotDot, 2),
                "<<" => (Tok::Shl, 2),
                ">>" => (Tok::Shr, 2),
                "&&" => (Tok::AndAnd, 2),
                "||" => (Tok::OrOr, 2),
                "==" => (Tok::EqEq, 2),
                "=>" => (Tok::Arrow, 2),
                "!=" => (Tok::NotEq, 2),
                "<=" => (Tok::Le, 2),
                ">=" => (Tok::Ge, 2),
                "+=" => (Tok::PlusEq, 2),
                "-=" => (Tok::MinusEq, 2),
                "*=" => (Tok::StarEq, 2),
                "/=" => (Tok::SlashEq, 2),
                "%=" => (Tok::PercentEq, 2),
                "&=" => (Tok::AmpEq, 2),
                "|=" => (Tok::PipeEq, 2),
                "^=" => (Tok::CaretEq, 2),
                _ => match c {
                    b'(' => (Tok::LParen, 1),
                    b')' => (Tok::RParen, 1),
                    b'{' => (Tok::LBrace, 1),
                    b'}' => (Tok::RBrace, 1),
                    b'[' => (Tok::LBracket, 1),
                    b']' => (Tok::RBracket, 1),
                    b',' => (Tok::Comma, 1),
                    b';' => (Tok::Semi, 1),
                    b'.' => (Tok::Dot, 1),
                    b'+' => (Tok::Plus, 1),
                    b'-' => (Tok::Minus, 1),
                    b'*' => (Tok::Star, 1),
                    b'/' => (Tok::Slash, 1),
                    b'%' => (Tok::Percent, 1),
                    b'&' => (Tok::Amp, 1),
                    b'|' => (Tok::Pipe, 1),
                    b'^' => (Tok::Caret, 1),
                    b'~' => (Tok::Tilde, 1),
                    b'!' => (Tok::Bang, 1),
                    b'?' => (Tok::Question, 1),
                    b'@' => (Tok::At, 1),
                    b':' => (Tok::Colon, 1),
                    b'=' => (Tok::Eq, 1),
                    b'<' => (Tok::Lt, 1),
                    b'>' => (Tok::Gt, 1),
                    _ => {
                        let ch = src[i..].chars().next().unwrap_or('?');
                        let len = ch.len_utf8();
                        diags.error(
                            "E0001",
                            Span::new(file, i, i + len),
                            format!("unexpected character `{ch}`"),
                        );
                        i += len;
                        continue;
                    }
                },
            },
        };
        out.push(Token {
            tok,
            span: Span::new(file, i, i + len),
        });
        i += len;
    }
    out.push(Token {
        tok: Tok::Eof,
        span: Span::new(file, b.len(), b.len()),
    });
    out
}

fn number(src: &str, start: usize) -> (Result<Tok, String>, usize) {
    let b = src.as_bytes();
    let mut i = start;
    let (radix, digits_start) = if b[i] == b'0' && matches!(b.get(i + 1), Some(b'x' | b'X')) {
        (16, i + 2)
    } else if b[i] == b'0' && matches!(b.get(i + 1), Some(b'b' | b'B')) {
        (2, i + 2)
    } else {
        (10, i)
    };
    i = digits_start;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
        i += 1;
    }
    // A fractional part makes a decimal literal a floating-point one, but `0..10`
    // is a range, not `0.` followed by `.10`.
    let mut is_float = false;
    if radix == 10
        && i < b.len()
        && b[i] == b'.'
        && b.get(i + 1).is_some_and(|c| c.is_ascii_digit())
    {
        is_float = true;
        i += 1;
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
            i += 1;
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                i += 1;
            }
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
        }
    }
    let text: String = src[digits_start..i].chars().filter(|&c| c != '_').collect();
    if is_float {
        return match text.parse::<f64>() {
            Ok(v) => (Ok(Tok::Float(v)), i),
            Err(_) => (Err(format!("invalid number `{}`", &src[start..i])), i),
        };
    }
    if text.is_empty() || src[digits_start..i].starts_with('_') {
        return (Err(format!("invalid number `{}`", &src[start..i])), i);
    }
    match u128::from_str_radix(&text, radix) {
        Ok(v) if v <= u64::MAX as u128 => (Ok(Tok::Int(v)), i),
        Ok(_) => (Err(format!("number `{}` is too large", &src[start..i])), i),
        Err(_) => (Err(format!("invalid number `{}`", &src[start..i])), i),
    }
}

fn escape(c: u8) -> Option<u8> {
    Some(match c {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'0' => 0,
        b'\\' => b'\\',
        b'\'' => b'\'',
        b'"' => b'"',
        _ => return None,
    })
}

/// `'a'`: one letter, or an escape. The source is valid UTF-8, so a letter
/// outside ASCII is the bytes up to the next one that starts another.
fn char_lit(b: &[u8], start: usize) -> (Result<char, String>, usize) {
    let mut i = start + 1;
    let value = match b.get(i) {
        Some(b'\\') => {
            let e = b.get(i + 1).and_then(|&c| escape(c));
            i += 2;
            e.map(char::from)
        }
        Some(&c) if c != b'\'' && c != b'\n' => {
            let from = i;
            i += 1;
            while b.get(i).is_some_and(|c| c & 0xC0 == 0x80) {
                i += 1;
            }
            let letter = std::str::from_utf8(&b[from..i]).ok();
            letter.and_then(|s| s.chars().next())
        }
        _ => None,
    };
    if b.get(i) == Some(&b'\'') {
        if let Some(v) = value {
            return (Ok(v), i + 1);
        }
        return (Err("invalid character literal".into()), i + 1);
    }
    while i < b.len() && b[i] != b'\'' && b[i] != b'\n' {
        i += 1;
    }
    if b.get(i) == Some(&b'\'') {
        i += 1;
        if value.is_some() {
            let what = "one letter goes between `'`, and a text between `\"`";
            return (Err(what.into()), i);
        }
    }
    (Err("invalid character literal".into()), i)
}

fn str_lit(b: &[u8], start: usize) -> (Result<Vec<u8>, String>, usize) {
    let mut i = start + 1;
    let mut out = Vec::new();
    let mut bad = false;
    while i < b.len() && b[i] != b'"' && b[i] != b'\n' {
        if b[i] == b'\\' {
            match b.get(i + 1).and_then(|&c| escape(c)) {
                Some(v) => out.push(v),
                None => bad = true,
            }
            i += 2;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    if b.get(i) != Some(&b'"') {
        return (Err("unterminated text literal".into()), i);
    }
    if bad {
        return (Err("invalid escape in text literal".into()), i + 1);
    }
    (Ok(out), i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(src: &str) -> (Vec<Tok>, usize) {
        let mut d = Diags::default();
        let t = lex(FileId(0), src, &mut d);
        (t.into_iter().map(|t| t.tok).collect(), d.list.len())
    }

    #[test]
    fn comments_are_kept_on_request() {
        let src = "a // one\n/* two */ b";
        let mut d = Diags::default();
        assert_eq!(lex(FileId(0), src, &mut d).len(), 3);
        let t = lex_with_comments(FileId(0), src, &mut d);
        let kept: Vec<&str> = t
            .iter()
            .filter(|t| t.tok == Tok::Comment)
            .map(|t| &src[t.span.lo as usize..t.span.hi as usize])
            .collect();
        assert_eq!(kept, ["// one", "/* two */"]);
        assert!(d.list.is_empty());
    }

    #[test]
    fn at_starts_an_attribute() {
        let (t, e) = toks("@test @trap(div)");
        assert_eq!(e, 0);
        assert_eq!(
            t,
            vec![
                Tok::At,
                Tok::Ident("test".into()),
                Tok::At,
                Tok::Ident("trap".into()),
                Tok::LParen,
                Tok::Ident("div".into()),
                Tok::RParen,
                Tok::Eof
            ]
        );
    }

    #[test]
    fn integers_in_three_bases_with_separators() {
        let (t, e) = toks("42 0xFF 0b1010 4_000_000_000");
        assert_eq!(e, 0);
        assert_eq!(
            t,
            vec![
                Tok::Int(42),
                Tok::Int(255),
                Tok::Int(10),
                Tok::Int(4_000_000_000),
                Tok::Eof
            ]
        );
    }

    #[test]
    fn the_words_of_stage_three_are_keywords() {
        let (t, e) = toks("enum switch case default is none try defer type where");
        assert_eq!(e, 0);
        assert_eq!(
            t,
            vec![
                Tok::Enum,
                Tok::Switch,
                Tok::Case,
                Tok::Default,
                Tok::Is,
                Tok::None,
                Tok::Try,
                Tok::Defer,
                Tok::Type,
                Tok::Where,
                Tok::Eof
            ]
        );
        // `some`, `ok` and `err` are names outside a pattern.
        let (t, _) = toks("some ok err");
        assert!(t[..3].iter().all(|t| matches!(t, Tok::Ident(_))));
    }

    #[test]
    fn a_range_is_not_a_float() {
        let (t, _) = toks("0..10 0.75");
        assert_eq!(
            t,
            vec![
                Tok::Int(0),
                Tok::DotDot,
                Tok::Int(10),
                Tok::Float(0.75),
                Tok::Eof
            ]
        );
    }

    #[test]
    fn character_literals_and_escapes() {
        let (t, e) = toks(r"'a' '\n' '\0' '\\' '\'' 'ã' '界'");
        assert_eq!(e, 0);
        assert_eq!(
            t,
            vec![
                Tok::Char('a'),
                Tok::Char('\n'),
                Tok::Char('\0'),
                Tok::Char('\\'),
                Tok::Char('\''),
                Tok::Char('ã'),
                Tok::Char('界'),
                Tok::Eof
            ]
        );
    }

    #[test]
    fn comments_are_skipped() {
        let (t, e) = toks("a // line\n/* block\n */ b");
        assert_eq!(e, 0);
        assert_eq!(
            t,
            vec![Tok::Ident("a".into()), Tok::Ident("b".into()), Tok::Eof]
        );
    }

    #[test]
    fn invalid_characters_and_literals_are_e0001() {
        let (_, e) = toks("a $ 0x 'ab'");
        assert_eq!(e, 3);
    }
}
