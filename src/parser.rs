//! Parser: tokens to the untyped tree. Recursive descent for items and
//! statements, Pratt parsing for expressions. After an error it recovers at the
//! next `;` or `}`, so independent errors are all reported.

use crate::ast::*;
use crate::diag::{Diagnostic, Diags};
use crate::lexer::{Tok, Token};
use crate::span::Span;

pub fn parse(tokens: Vec<Token>, diags: &mut Diags) -> Module {
    parse_with_angles(tokens, diags).0
}

/// [`parse`] for a module made of a header of C, or one of the library that
/// has other names of types: a function may have no body, and
/// `pub type name = T;` is allowed.
pub fn parse_header(tokens: Vec<Token>, diags: &mut Diags) -> Module {
    let mut p = Parser::new(tokens, diags);
    p.header = true;
    p.module()
}

/// The module, and the offsets of the `<` and `>` that enclose the
/// parameters or arguments of a template, for `grizzly fmt`.
pub fn parse_with_angles(tokens: Vec<Token>, diags: &mut Diags) -> (Module, Vec<u32>) {
    let mut p = Parser::new(tokens, diags);
    let mut m = p.module();
    m.unsafes = std::mem::take(&mut p.marks);
    (m, p.angles)
}

struct Parser<'d> {
    toks: Vec<Token>,
    /// The `unsafe` of the file read so far.
    marks: Unsafes,
    /// The `unsafe` before the function being read.
    word: Option<Span>,
    pos: usize,
    diags: &'d mut Diags,
    angles: Vec<u32>,
    /// The language server asks what goes at the cursor, which one of the
    /// files has as a name.
    has_cursor: bool,
    /// The cursor was read in this statement: what is missing to close it is
    /// not an error, so the checks reach the cursor with all that is around
    /// it (BUG-031).
    forgive: bool,
    /// The cursor was read: a brace that is still missing after it may leave
    /// the rest of the file inside the item that has it.
    passed: bool,
    /// Inside the error of a `T!E`, where `fn` starts the type of a function
    /// that gives the `T!E` and not one the error is.
    no_fn_type: bool,
    /// The struct being read and the names of the pools declared in it.
    inner: Option<(String, Vec<String>)>,
    /// The module is made of a header of C.
    header: bool,
    /// How much code is around what is being read: statements, expressions
    /// and types.
    inside: usize,
    /// How deep the tree of the expression or the type read so far goes,
    /// counted from the file.
    deepest: usize,
    /// How many errors there were when the item being read passed a limit. Its
    /// reading ended there, as if the file did, so what is said after it is
    /// not of the program.
    ended: Option<usize>,
}

/// How many pieces of code may be inside one another (Appendix C, `E0005`).
const NESTED: usize = 256;

impl<'d> Parser<'d> {
    fn new(toks: Vec<Token>, diags: &'d mut Diags) -> Self {
        Parser {
            toks,
            pos: 0,
            diags,
            angles: Vec::new(),
            has_cursor: crate::names::has_cursor(),
            forgive: false,
            passed: false,
            no_fn_type: false,
            inner: None,
            header: false,
            inside: 0,
            deepest: 0,
            ended: None,
            marks: Unsafes::default(),
            word: None,
        }
    }
}

/// A syntax error already reported; the caller recovers.
struct Bail;

type PResult<T> = Result<T, Bail>;

fn binop_of(t: &Tok) -> Option<(BinOp, u8)> {
    Some(match t {
        Tok::OrOr => (BinOp::Or, 1),
        Tok::AndAnd => (BinOp::And, 2),
        Tok::EqEq => (BinOp::Eq, 3),
        Tok::NotEq => (BinOp::Ne, 3),
        Tok::Lt => (BinOp::Lt, 3),
        Tok::Le => (BinOp::Le, 3),
        Tok::Gt => (BinOp::Gt, 3),
        Tok::Ge => (BinOp::Ge, 3),
        Tok::Shl => (BinOp::Shl, 4),
        Tok::Shr => (BinOp::Shr, 4),
        Tok::Amp => (BinOp::BitAnd, 4),
        Tok::Caret => (BinOp::BitXor, 4),
        Tok::Pipe => (BinOp::BitOr, 4),
        Tok::Plus => (BinOp::Add, 5),
        Tok::Minus => (BinOp::Sub, 5),
        Tok::Star => (BinOp::Mul, 6),
        Tok::Slash => (BinOp::Div, 6),
        Tok::Percent => (BinOp::Rem, 6),
        _ => return None,
    })
}

fn assign_op(t: &Tok) -> Option<Option<BinOp>> {
    Some(match t {
        Tok::Eq => None,
        Tok::PlusEq => Some(BinOp::Add),
        Tok::MinusEq => Some(BinOp::Sub),
        Tok::StarEq => Some(BinOp::Mul),
        Tok::SlashEq => Some(BinOp::Div),
        Tok::PercentEq => Some(BinOp::Rem),
        Tok::AmpEq => Some(BinOp::BitAnd),
        Tok::PipeEq => Some(BinOp::BitOr),
        Tok::CaretEq => Some(BinOp::BitXor),
        Tok::ShlEq => Some(BinOp::Shl),
        Tok::ShrEq => Some(BinOp::Shr),
        _ => return None,
    })
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("`{s}`"),
        Tok::Int(v) => format!("`{v}`"),
        Tok::Float(v) => format!("`{v}`"),
        Tok::Char(_) => "a character literal".into(),
        Tok::Str(_) => "a text literal".into(),
        Tok::Eof => "the end of the file".into(),
        other => format!("`{}`", token_text(other)),
    }
}

fn token_text(t: &Tok) -> &'static str {
    match t {
        Tok::Import => "import",
        Tok::Pub => "pub",
        Tok::Struct => "struct",
        Tok::Const => "const",
        Tok::Ref => "ref",
        Tok::Auto => "auto",
        Tok::Void => "void",
        Tok::If => "if",
        Tok::Else => "else",
        Tok::While => "while",
        Tok::For => "for",
        Tok::In => "in",
        Tok::By => "by",
        Tok::Rev => "rev",
        Tok::Break => "break",
        Tok::Continue => "continue",
        Tok::Return => "return",
        Tok::True => "true",
        Tok::False => "false",
        Tok::Enum => "enum",
        Tok::Switch => "switch",
        Tok::Select => "select",
        Tok::Case => "case",
        Tok::Default => "default",
        Tok::Is => "is",
        Tok::Try => "try",
        Tok::Unsafe => "unsafe",
        Tok::Defer => "defer",
        Tok::Type => "type",
        Tok::Interface => "interface",
        Tok::Pool => "pool",
        Tok::Extend => "extend",
        Tok::Dyn => "dyn",
        Tok::Fn => "fn",
        Tok::Arrow => "=>",
        Tok::Where => "where",
        Tok::None => "none",
        Tok::Question => "?",
        Tok::At => "@",
        Tok::Comment => "//",
        Tok::Colon => ":",
        Tok::LParen => "(",
        Tok::RParen => ")",
        Tok::LBrace => "{",
        Tok::RBrace => "}",
        Tok::LBracket => "[",
        Tok::RBracket => "]",
        Tok::Comma => ",",
        Tok::Semi => ";",
        Tok::Dot => ".",
        Tok::DotDot => "..",
        Tok::Plus => "+",
        Tok::Minus => "-",
        Tok::Star => "*",
        Tok::Slash => "/",
        Tok::Percent => "%",
        Tok::Amp => "&",
        Tok::Pipe => "|",
        Tok::Caret => "^",
        Tok::Tilde => "~",
        Tok::Bang => "!",
        Tok::Shl => "<<",
        Tok::Shr => ">>",
        Tok::AndAnd => "&&",
        Tok::OrOr => "||",
        Tok::Eq => "=",
        Tok::EqEq => "==",
        Tok::NotEq => "!=",
        Tok::Lt => "<",
        Tok::Le => "<=",
        Tok::Gt => ">",
        Tok::Ge => ">=",
        Tok::PlusEq => "+=",
        Tok::MinusEq => "-=",
        Tok::StarEq => "*=",
        Tok::SlashEq => "/=",
        Tok::PercentEq => "%=",
        Tok::AmpEq => "&=",
        Tok::PipeEq => "|=",
        Tok::CaretEq => "^=",
        Tok::ShlEq => "<<=",
        Tok::ShrEq => ">>=",
        _ => "?",
    }
}

impl Parser<'_> {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, n: usize) -> &Tok {
        let i = (self.pos + n).min(self.toks.len() - 1);
        &self.toks[i].tok
    }

    fn span(&self) -> Span {
        self.toks[self.pos].span
    }

    fn prev_span(&self) -> Span {
        self.toks[self.pos.saturating_sub(1)].span
    }

    fn bump(&mut self) -> Token {
        let t = self.toks[self.pos].clone();
        if self.has_cursor {
            let cursor = crate::names::CURSOR;
            self.forgive |= match &t.tok {
                Tok::Ident(n) => n == cursor,
                // Inside the braces of a format.
                Tok::Str(s) => s.windows(cursor.len()).any(|w| w == cursor.as_bytes()),
                _ => false,
            };
            self.passed |= self.forgive;
        }
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek() == t {
            self.bump();
            true
        } else {
            false
        }
    }

    fn syntax_error(&mut self, expected: &str) -> Bail {
        let found = describe(self.peek());
        self.diags.push(
            Diagnostic::new(
                "E0002",
                self.span(),
                format!("expected {expected}, found {found}"),
            )
            .label(format!("expected {expected}")),
        );
        Bail
    }

    fn expect(&mut self, t: Tok) -> PResult<Span> {
        if self.peek() == &t {
            Ok(self.bump().span)
        } else if self.forgive
            && matches!(
                t,
                Tok::Semi | Tok::RParen | Tok::RBracket | Tok::RBrace | Tok::Colon
            )
        {
            Ok(self.prev_span())
        } else if t == Tok::Semi && self.pos > 0 {
            // Point just after the statement, where the `;` is missing.
            let prev = self.prev_span();
            let at = Span {
                file: prev.file,
                lo: prev.hi,
                hi: prev.hi + 1,
            };
            self.diags.push(
                Diagnostic::new("E0002", at, "expected `;` after this statement")
                    .label("add `;` here")
                    .edit(Span { hi: prev.hi, ..at }, ";"),
            );
            Err(Bail)
        } else {
            Err(self.syntax_error(&format!("`{}`", token_text(&t))))
        }
    }

    fn ident(&mut self, what: &str) -> PResult<(String, Span)> {
        if let Tok::Ident(s) = self.peek().clone() {
            let sp = self.bump().span;
            Ok((s, sp))
        } else {
            Err(self.syntax_error(what))
        }
    }

    /// Skips to the end of the statement: past the next `;` at this nesting
    /// level, or up to the `}` that closes the block.
    fn recover_stmt(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.peek() {
                Tok::Eof => return,
                Tok::Semi if depth == 0 => {
                    self.bump();
                    return;
                }
                Tok::LBrace => depth += 1,
                Tok::RBrace => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                    if depth == 0 {
                        self.bump();
                        return;
                    }
                }
                _ => {}
            }
            self.bump();
        }
    }

    /// Skips to the start of the next item at the top level.
    fn recover_item(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.peek() {
                Tok::Eof => return,
                Tok::LBrace => depth += 1,
                Tok::RBrace => {
                    depth -= 1;
                    if depth <= 0 {
                        self.bump();
                        return;
                    }
                }
                Tok::Semi if depth == 0 => {
                    self.bump();
                    return;
                }
                _ => {}
            }
            self.bump();
        }
    }

    fn module(&mut self) -> Module {
        let mut m = Module {
            unsafes: Unsafes::default(),
            imports: Vec::new(),
            items: Vec::new(),
            aliases: Vec::new(),
        };
        while self.peek() != &Tok::Eof {
            if self.peek() == &Tok::Import {
                match self.import() {
                    Ok(i) => m.imports.push(i),
                    Err(Bail) => self.recover_item(),
                }
                continue;
            }
            if self.header && self.peek_at(1) == &Tok::Type {
                match self.alias() {
                    Ok(a) => m.aliases.push(a),
                    Err(Bail) => self.recover_item(),
                }
                continue;
            }
            let start = self.pos;
            match self.item() {
                Ok(it) => m.items.push(it),
                Err(Bail) => self.recover_item(),
            }
            if let Some(errors) = self.ended.take() {
                self.diags.list.truncate(errors);
                self.pos = start;
                self.deepest = 0;
                self.recover_item();
            }
            self.forgive = false;
        }
        m
    }

    /// Reads with `read` what is inside the code being read.
    fn within<T>(&mut self, read: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        if self.inside == NESTED {
            return Err(self.too_deep(format!(
                "more than {NESTED} levels of code, one inside the other"
            )));
        }
        self.inside += 1;
        self.deepest = self.deepest.max(self.inside);
        let out = match crate::room::fits(self.deepest) {
            true => read(self),
            false => Err(self.too_long()),
        };
        self.inside -= 1;
        out
    }

    /// Reads with `read` an expression or a type that goes on to the right:
    /// each step puts what was read inside the next one.
    fn chain<T>(&mut self, read: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        let around = std::mem::replace(&mut self.deepest, self.inside);
        let out = read(self);
        self.deepest = self.deepest.max(around);
        out
    }

    /// One more step of a [`Self::chain`].
    fn step(&mut self) -> PResult<()> {
        self.deepest += 1;
        match crate::room::fits(self.deepest) {
            true => Ok(()),
            false => Err(self.too_long()),
        }
    }

    fn too_long(&mut self) -> Bail {
        self.too_deep(format!(
            "more than {} operations in a row",
            crate::room::MOST
        ))
    }

    /// The code passed a limit: its item is read no further.
    fn too_deep(&mut self, what: String) -> Bail {
        if self.ended.is_none() {
            self.diags.push(
                Diagnostic::new("E0005", self.span(), what)
                    .label("give a part of it a name, or a function of its own"),
            );
            self.ended = Some(self.diags.list.len());
            self.pos = self.toks.len() - 1;
        }
        Bail
    }

    /// `pub type int = i32;`, at the `pub`.
    fn alias(&mut self) -> PResult<Alias> {
        self.bump();
        self.bump();
        let (name, name_span) = self.ident("a type name")?;
        self.expect(Tok::Eq)?;
        let ty = self.type_expr()?;
        self.expect(Tok::Semi)?;
        Ok(Alias {
            name,
            name_span,
            ty,
        })
    }

    fn import(&mut self) -> PResult<Import> {
        let start = self.bump().span;
        if let (Tok::Ident(c), Tok::Str(file)) = (self.peek(), self.peek_at(1)) {
            if c == "c" {
                let file = String::from_utf8_lossy(file).into_owned();
                self.bump();
                let at = self.bump().span;
                return self.import_header(start, (file, at));
            }
        }
        let mut path = vec![self.ident("a module name")?.0];
        while self.eat(&Tok::Dot) {
            path.push(self.ident("a module name")?.0);
        }
        let alias = if matches!(self.peek(), Tok::Ident(a) if a == "as") {
            self.bump();
            Some(self.ident("the name of the module")?)
        } else {
            None
        };
        let (names, end) = self.import_names()?;
        Ok(Import {
            path,
            c: None,
            alias,
            names,
            span: start.to(end),
        })
    }

    /// ` as crc: a, b;`, after the file of a header.
    fn import_header(&mut self, start: Span, file: (String, Span)) -> PResult<Import> {
        if !matches!(self.peek(), Tok::Ident(a) if a == "as") {
            return Err(self.syntax_error("`as` and the name of the module"));
        }
        self.bump();
        let alias = self.ident("the name of the module")?;
        let (names, end) = self.import_names()?;
        Ok(Import {
            path: vec![alias.0.clone()],
            c: Some(file),
            alias: Some(alias),
            names,
            span: start.to(end),
        })
    }

    /// `: a, b;` at the end of an import, or only the `;`.
    fn import_names(&mut self) -> PResult<(Vec<(String, Span)>, Span)> {
        let mut names = Vec::new();
        if self.eat(&Tok::Colon) {
            loop {
                names.push(self.ident("a name to import")?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
        }
        Ok((names, self.expect(Tok::Semi)?))
    }

    fn item(&mut self) -> PResult<Item> {
        let item = self.item_inside();
        self.unsafe_left();
        item
    }

    /// `unsafe` before a function, for `fn_rest_or_decl`.
    fn unsafe_word(&mut self) {
        self.unsafe_left();
        self.word = (self.peek() == &Tok::Unsafe).then(|| self.bump().span);
    }

    /// `E0801`: the word was before what is not a function.
    fn unsafe_left(&mut self) {
        if let Some(word) = self.word.take() {
            self.diags.push(
                Diagnostic::new("E0801", word, "`unsafe` signs a function or an expression")
                    .label("not before a function"),
            );
        }
    }

    fn item_inside(&mut self) -> PResult<Item> {
        let attrs = self.attrs()?;
        let is_pub = self.eat(&Tok::Pub);
        self.unsafe_word();
        let is_ref = self.peek() == &Tok::Ref && self.peek_at(1) == &Tok::Struct;
        if is_ref {
            self.bump();
        }
        let asserts = matches!(self.peek(), Tok::Ident(n) if n == "assert")
            && self.peek_at(1) == &Tok::LParen;
        if !attrs.is_empty()
            && (asserts
                || !matches!(
                    self.peek(),
                    Tok::Void | Tok::Ident(_) | Tok::Struct | Tok::Ref
                ))
        {
            for a in &attrs {
                self.diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not allowed here", a.name),
                    )
                    .label("only a function takes attributes in this stage"),
                );
            }
        }
        match self.peek() {
            _ if asserts => {
                let word = self.bump().span;
                if is_pub {
                    let msg = "an `assert` has no name for another module to use";
                    self.diags
                        .push(Diagnostic::new("E0002", word, msg).label("without `pub`"));
                }
                self.bump();
                let condition = self.expr()?;
                self.expect(Tok::RParen)?;
                self.expect(Tok::Semi)?;
                Ok(Item::Assert(condition))
            }
            Tok::Struct => {
                self.bump();
                let (name, name_span) = self.ident("a struct name")?;
                let generics = if self.peek() == &Tok::Lt {
                    self.generic_params()?
                } else {
                    Vec::new()
                };
                let ifaces = if self.eat(&Tok::Colon) {
                    self.iface_decls()?
                } else {
                    Vec::new()
                };
                let (conds, bounds) = self.where_clause()?;
                self.expect(Tok::LBrace)?;
                let mut fields = Vec::new();
                let mut fns = Vec::new();
                let mut pools = Vec::new();
                self.inner = Some((name.clone(), self.pools_ahead()));
                while self.peek() != &Tok::RBrace && self.peek() != &Tok::Eof {
                    if self.peek() == &Tok::Pool
                        || self.peek() == &Tok::Pub && self.peek_at(1) == &Tok::Pool
                    {
                        let is_pub = self.eat(&Tok::Pub);
                        let pool = self.pool_decl(is_pub)?;
                        fields.push(FieldDecl {
                            is_pub,
                            ty: TypeExpr {
                                kind: TypeKind::Named(None, format!("{name}.{}", pool.name)),
                                span: pool.name_span,
                            },
                            name: pool.name.clone(),
                            span: pool.name_span,
                            mode: ParamMode::Value,
                            attrs: Vec::new(),
                        });
                        pools.push(pool);
                        continue;
                    }
                    match self.struct_member(&mut fields, &mut fns) {
                        Ok(()) => {}
                        Err(Bail) if self.passed => break,
                        Err(Bail) => return Err(Bail),
                    }
                }
                self.inner = None;
                self.end_of_members()?;
                Ok(Item::Struct(StructDecl {
                    is_pub,
                    is_ref,
                    name,
                    name_span,
                    generics,
                    ifaces,
                    conds,
                    bounds,
                    fields,
                    pools,
                    fns,
                    attrs,
                }))
            }
            Tok::Enum => self.enum_decl(is_pub),
            Tok::Interface => {
                self.bump();
                let (name, name_span) = self.ident("an interface name")?;
                let generics = if self.peek() == &Tok::Lt {
                    self.generic_params()?
                } else {
                    Vec::new()
                };
                self.expect(Tok::LBrace)?;
                let mut fns = Vec::new();
                let mut required = Vec::new();
                while self.peek() != &Tok::RBrace && self.peek() != &Tok::Eof {
                    let attrs = self.attrs()?;
                    let ret = self.type_expr()?;
                    let (fname, span) = self.ident("a function name")?;
                    let (mut f, has_body) = self.fn_rest_or_decl(false, ret, fname, span, true)?;
                    f.attrs = attrs;
                    fns.push(f);
                    required.push(!has_body);
                }
                self.expect(Tok::RBrace)?;
                Ok(Item::Interface(InterfaceDecl {
                    is_pub,
                    name,
                    name_span,
                    generics,
                    fns,
                    required,
                }))
            }
            Tok::Pool => Ok(Item::Pool(self.pool_decl(is_pub)?)),
            Tok::Extend => {
                let start = self.bump().span;
                let ty = self.type_expr()?;
                self.expect(Tok::Colon)?;
                let mut ifaces = self.iface_decls()?;
                if ifaces.len() != 1 {
                    let sp = ifaces[1].span;
                    self.diags
                        .error("E0002", sp, "`extend` gives one interface at a time");
                    return Err(Bail);
                }
                let iface = ifaces.remove(0);
                self.expect(Tok::LBrace)?;
                let mut fns = Vec::new();
                while self.peek() != &Tok::RBrace && self.peek() != &Tok::Eof {
                    match self.member_fn() {
                        Ok(f) => fns.push(f),
                        Err(Bail) if self.passed => break,
                        Err(Bail) => return Err(Bail),
                    }
                }
                let end = self.end_of_members()?;
                Ok(Item::Extend(ExtendDecl {
                    ty,
                    iface,
                    fns,
                    span: start.to(end),
                }))
            }
            Tok::Type => {
                self.bump();
                let (name, name_span) = self.ident("a type name")?;
                self.expect(Tok::Eq)?;
                let base = self.type_expr()?;
                self.expect(Tok::In)?;
                let lo = self.expr()?;
                self.expect(Tok::DotDot)?;
                let hi = self.expr()?;
                self.expect(Tok::Semi)?;
                Ok(Item::Range(RangeDecl {
                    is_pub,
                    name,
                    name_span,
                    base,
                    lo,
                    hi,
                }))
            }
            Tok::Ref | Tok::Const if self.peek_at(1) == &Tok::Ref || self.peek() == &Tok::Ref => {
                let ret = self.type_expr()?;
                let (name, name_span) = self.ident("a function name")?;
                if !matches!(self.peek(), Tok::LParen | Tok::Lt) {
                    self.diags.push(
                        Diagnostic::new("E0201", ret.span, "a constant is not a reference")
                            .label("a reference to one value is only a result, a local or a field of a struct"),
                    );
                    return Err(Bail);
                }
                let mut f = self.fn_rest(is_pub, ret, name, name_span)?;
                f.attrs = attrs;
                Ok(Item::Fn(f))
            }
            Tok::Const => {
                let start = self.bump().span;
                let ty = self.type_expr()?;
                let (name, name_span) = self.ident("a constant name")?;
                // `const T[] name(...)`: a function that returns a read-only
                // slice, not a constant.
                if self.peek() == &Tok::LParen {
                    let ret = self.read_only(start, ty)?;
                    let mut f = self.fn_rest(is_pub, ret, name, name_span)?;
                    f.attrs = attrs;
                    return Ok(Item::Fn(f));
                }
                self.expect(Tok::Eq)?;
                let value = self.expr()?;
                self.expect(Tok::Semi)?;
                Ok(Item::Const(ConstDecl {
                    is_pub,
                    global: false,
                    ty,
                    name,
                    name_span,
                    value,
                }))
            }
            Tok::Void | Tok::Ident(_) => {
                let ret = self.type_expr()?;
                let (name, name_span) = self.ident("a function name")?;
                if self.eat(&Tok::Eq) {
                    let value = self.expr()?;
                    self.expect(Tok::Semi)?;
                    return Ok(Item::Const(ConstDecl {
                        is_pub,
                        global: true,
                        ty: ret,
                        name,
                        name_span,
                        value,
                    }));
                }
                let mut f = self.fn_rest(is_pub, ret, name, name_span)?;
                f.attrs = attrs;
                Ok(Item::Fn(f))
            }
            _ => {
                Err(self.syntax_error("a function, `struct`, `enum`, `type`, `const` or `import`"))
            }
        }
    }

    /// `enum Name : repr { variants, functions }`, after `pub`.
    /// A field of a struct, or a function written inside it.
    fn struct_member(&mut self, fields: &mut Vec<FieldDecl>, fns: &mut Vec<FnDecl>) -> PResult<()> {
        let fattrs = self.attrs()?;
        let fpub = self.eat(&Tok::Pub);
        self.unsafe_word();
        // `const ref dyn I name;` or `ref dyn I name;`: a field
        // that is a reference to a value of any type that is an
        // `I` (Chapter 16).
        let is_const = self.peek() == &Tok::Const && self.peek_at(1) == &Tok::Ref;
        if is_const {
            self.bump();
            self.bump();
        }
        let mode = match (is_const, self.peek() == &Tok::Ref) {
            (true, _) => ParamMode::ConstRef,
            (false, true) => ParamMode::Ref,
            _ => ParamMode::Value,
        };
        if mode == ParamMode::Ref && !is_const {
            self.bump();
        }
        let mstart = self.span();
        let optional = mode != ParamMode::Value && self.eat(&Tok::Question);
        let ty = self.type_expr()?;
        // With the cursor in the type, the name may not be written yet.
        let named = matches!(self.peek(), Tok::Ident(_)) || !self.forgive;
        let (fname, span) = match named {
            true => self.ident("a field name")?,
            false => (String::new(), self.prev_span()),
        };
        // `ref T name(...)`: a function that returns a reference.
        let is_fn = matches!(self.peek(), Tok::LParen | Tok::Lt);
        if is_fn && mode != ParamMode::Value {
            let rspan = mstart.to(ty.span);
            let ret = TypeExpr {
                kind: TypeKind::Ref(Box::new(ty), mode == ParamMode::Ref, optional),
                span: rspan,
            };
            let mut f = self.fn_rest(fpub, ret, fname, span)?;
            f.attrs = fattrs;
            fns.push(f);
            return Ok(());
        }
        if optional {
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    span,
                    "a field is not a reference that may be missing",
                )
                .label("`ref?` is only a result or a local"),
            );
        }
        if is_fn {
            let mut f = self.fn_rest(fpub, ty, fname, span)?;
            f.attrs = fattrs;
            fns.push(f);
            return Ok(());
        }
        self.expect(Tok::Semi)?;
        self.unsafe_left();
        fields.push(FieldDecl {
            is_pub: fpub,
            ty,
            name: fname,
            span,
            mode,
            attrs: fattrs,
        });
        Ok(())
    }

    /// A function written inside an enum or an `extend`.
    fn member_fn(&mut self) -> PResult<FnDecl> {
        let is_pub = self.eat(&Tok::Pub);
        self.unsafe_word();
        let ret = self.type_expr()?;
        let (name, span) = self.ident("a function name")?;
        self.fn_rest(is_pub, ret, name, span)
    }

    /// The `}` of a struct, an enum, an `extend` or a `switch`.
    fn end_of_members(&mut self) -> PResult<Span> {
        if self.passed && self.peek() != &Tok::RBrace {
            return Ok(self.prev_span());
        }
        self.expect(Tok::RBrace)
    }

    /// `pool Name : T[N];` or `pool Name : T[] in mem.heap;`: the last
    /// brackets are the length.
    fn pool_decl(&mut self, is_pub: bool) -> PResult<PoolDecl> {
        let start = self.bump().span;
        let (name, name_span) = self.ident("a pool name")?;
        self.expect(Tok::Colon)?;
        let first = self.pos;
        self.type_expr()?;
        let last = self.pos;
        let mut open = last;
        let mut depth = 0;
        for k in (first..last).rev() {
            match self.toks[k].tok {
                Tok::RBracket => depth += 1,
                Tok::LBracket => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                open = k;
                break;
            }
        }
        if self.toks[open].tok != Tok::LBracket {
            let span = self.toks[first].span.to(self.prev_span());
            self.diags.push(
                Diagnostic::new("E0002", span, "a pool needs its number of places")
                    .label("no length after the type")
                    .help(format!(
                        "write it in brackets, as in `pool {name} : Task[16];`"
                    )),
            );
            return Err(Bail);
        }
        let brackets = self.toks[open].span.to(self.toks[last - 1].span);
        let len = self.toks[open + 1..last - 1].to_vec();
        let size = match (len.is_empty(), self.eat(&Tok::In)) {
            (false, false) => PoolSize::Fixed(len),
            (true, true) => PoolSize::Grows(self.allocator()?),
            (true, false) => {
                self.diags.push(
                    Diagnostic::new(
                        "E0002",
                        brackets,
                        "a pool that grows says where its memory comes from",
                    )
                    .label("no number of places")
                    .help(format!(
                        "write `pool {name} : Task[] in mem.heap;`, or a number in the brackets"
                    )),
                );
                return Err(Bail);
            }
            (false, true) => {
                self.diags.push(
                    Diagnostic::new(
                        "E0002",
                        self.prev_span(),
                        "a pool with a number of places asks for no memory",
                    )
                    .label("only a pool that grows has an allocator")
                    .help("leave out the number, or the allocator"),
                );
                return Err(Bail);
            }
        };
        let end = self.expect(Tok::Semi)?;
        Ok(PoolDecl {
            is_pub,
            name,
            name_span,
            value: self.toks[first..open].to_vec(),
            size,
            span: start.to(end),
        })
    }

    /// The allocator of a pool that grows, by its name: `alloc` or
    /// `mem.heap`.
    fn allocator(&mut self) -> PResult<Vec<Token>> {
        let first = self.pos;
        self.ident("the name of an allocator")?;
        while self.eat(&Tok::Dot) {
            self.ident("the name of an allocator")?;
        }
        Ok(self.toks[first..self.pos].to_vec())
    }

    /// The names of the pools declared in the struct whose fields begin here.
    fn pools_ahead(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut depth = 0;
        for w in self.toks[self.pos..].windows(2) {
            match (&w[0].tok, &w[1].tok) {
                (Tok::LBrace, _) => depth += 1,
                (Tok::RBrace, _) if depth == 0 => break,
                (Tok::RBrace, _) => depth -= 1,
                (Tok::Pool, Tok::Ident(n)) if depth == 0 => out.push(n.clone()),
                _ => {}
            }
        }
        out
    }

    /// The struct whose pool a name is, where the name is followed by the
    /// one of a type of the pool: `Nodes.Id` inside `struct Document` is
    /// `Document.Nodes.Id`.
    fn owner_of_pool(&self, name: &str) -> Option<String> {
        let (owner, pools) = self.inner.as_ref()?;
        let of_type = matches!((self.peek(), self.peek_at(1)),
            (Tok::Dot, Tok::Ident(t)) if crate::pools::is_type(t));
        (of_type && pools.iter().any(|p| p == name)).then(|| owner.clone())
    }

    fn enum_decl(&mut self, is_pub: bool) -> PResult<Item> {
        self.bump();
        let (name, name_span) = self.ident("an enum name")?;
        let repr = if self.eat(&Tok::Colon) {
            Some(self.type_expr()?)
        } else {
            None
        };
        self.expect(Tok::LBrace)?;
        let mut variants = Vec::new();
        let mut fns = Vec::new();
        // The variants come first: a name followed by `(`, `=`, `,` or `}`.
        while matches!(self.peek(), Tok::Ident(_))
            && matches!(
                self.peek_at(1),
                Tok::LParen | Tok::Eq | Tok::Comma | Tok::RBrace
            )
        {
            let (vname, span) = self.ident("a variant name")?;
            let mut fields = Vec::new();
            if self.eat(&Tok::LParen) {
                loop {
                    let ty = self.type_expr()?;
                    let (fname, fspan) = self.ident("the name of the data")?;
                    fields.push(FieldDecl {
                        is_pub: true,
                        ty,
                        name: fname,
                        span: fspan,
                        mode: ParamMode::Value,
                        attrs: Vec::new(),
                    });
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
                self.expect(Tok::RParen)?;
            }
            let value = if self.eat(&Tok::Eq) {
                Some(self.expr()?)
            } else {
                None
            };
            variants.push(VariantDecl {
                name: vname,
                span,
                fields,
                value,
            });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        while self.peek() != &Tok::RBrace && self.peek() != &Tok::Eof {
            match self.member_fn() {
                Ok(f) => fns.push(f),
                Err(Bail) if self.passed => break,
                Err(Bail) => return Err(Bail),
            }
        }
        self.end_of_members()?;
        Ok(Item::Enum(EnumDecl {
            is_pub,
            name,
            name_span,
            repr,
            variants,
            fns,
        }))
    }

    /// The parameters and body of a function, after its name.
    /// `I1, I2 if T: I`: the interfaces after `:` in a struct or an `extend`.
    fn iface_decls(&mut self) -> PResult<Vec<IfaceDecl>> {
        let mut ifaces = Vec::new();
        loop {
            let (first, sp) = self.ident("an interface name")?;
            let (module, name, span) = if self.eat(&Tok::Dot) {
                let (second, sp2) = self.ident("an interface name")?;
                (Some(first), second, sp.to(sp2))
            } else {
                (None, first, sp)
            };
            let args = self.iface_args()?;
            let mut cond = Vec::new();
            if self.eat(&Tok::If) {
                loop {
                    cond.push(self.bound()?);
                    if !self.eat(&Tok::Comma) || self.peek() == &Tok::LBrace {
                        break;
                    }
                }
            }
            ifaces.push(IfaceDecl {
                module,
                name,
                span,
                args,
                cond,
            });
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        Ok(ifaces)
    }

    fn fn_rest(
        &mut self,
        is_pub: bool,
        ret: TypeExpr,
        name: String,
        name_span: Span,
    ) -> PResult<FnDecl> {
        let header = self.header;
        Ok(self
            .fn_rest_or_decl(is_pub, ret, name, name_span, header)?
            .0)
    }

    /// The rest of a function after its name; in an interface, `;` in place
    /// of the body declares a function every type needs. Returns whether it
    /// has a body.
    fn fn_rest_or_decl(
        &mut self,
        is_pub: bool,
        ret: TypeExpr,
        name: String,
        name_span: Span,
        decl_only: bool,
    ) -> PResult<(FnDecl, bool)> {
        let word = self.word.take();
        if let Some(word) = word {
            self.marks.fns.push((word, name_span));
        }
        let generics = if self.peek() == &Tok::Lt {
            self.generic_params()?
        } else {
            Vec::new()
        };
        self.expect(Tok::LParen)?;
        let mut params = Vec::new();
        if self.peek() != &Tok::RParen {
            loop {
                params.push(self.param()?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
        }
        self.expect(Tok::RParen)?;
        let from = self.origins_clause()?;
        let (contract, bounds) = self.where_clause()?;
        if decl_only && self.peek() == &Tok::Semi {
            let end = self.bump().span;
            let f = FnDecl {
                owner: None,
                is_pub,
                is_unsafe: word.is_some(),
                ret,
                name,
                name_span,
                generics,
                bounds,
                params,
                contract,
                body: Block {
                    stmts: Vec::new(),
                    span: end,
                },
                attrs: Vec::new(),
                from,
            };
            return Ok((f, false));
        }
        let body = match self.peek() {
            Tok::LBrace => self.block(),
            // With the cursor before it, the body may not be written yet.
            _ if self.forgive => Block {
                stmts: Vec::new(),
                span: self.prev_span(),
            },
            _ => return Err(self.syntax_error("`{`")),
        };
        Ok((
            FnDecl {
                owner: None,
                is_pub,
                is_unsafe: word.is_some(),
                ret,
                name,
                name_span,
                generics,
                bounds,
                params,
                contract,
                body,
                attrs: Vec::new(),
                from,
            },
            true,
        ))
    }

    /// `<T, usize N, S: Sensor>`: the parameters of a template.
    fn generic_params(&mut self) -> PResult<Vec<GenericParam>> {
        let lt = self.expect(Tok::Lt)?;
        self.angles.push(lt.lo);
        let mut out = Vec::new();
        loop {
            if matches!(self.peek(), Tok::Ident(_)) && matches!(self.peek_at(1), Tok::Ident(_)) {
                let ty = self.type_expr()?;
                let (name, span) = self.ident("a parameter name")?;
                out.push(GenericParam {
                    name,
                    span,
                    value_ty: Some(ty),
                    bounds: Vec::new(),
                });
            } else {
                let (name, span) = self.ident("a type parameter")?;
                let mut bounds = Vec::new();
                if self.eat(&Tok::Colon) {
                    bounds = self.bound_list()?;
                }
                out.push(GenericParam {
                    name,
                    span,
                    value_ty: None,
                    bounds,
                });
            }
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.close_angle()?;
        Ok(out)
    }

    /// `Eq + Show`, or `mem.Allocator`.
    fn bound_list(&mut self) -> PResult<Vec<BoundTy>> {
        let mut out = Vec::new();
        loop {
            if self.starts_fn_type() {
                let ty = self.type_expr()?;
                out.push(BoundTy {
                    name: String::new(),
                    span: ty.span,
                    args: Vec::new(),
                    func: Some(Box::new(ty)),
                });
                if !self.eat(&Tok::Plus) {
                    break;
                }
                continue;
            }
            let (first, sp) = self.ident("an interface name")?;
            let (name, span) = if self.eat(&Tok::Dot) {
                let (second, sp2) = self.ident("an interface name")?;
                (format!("{first}.{second}"), sp.to(sp2))
            } else {
                (first, sp)
            };
            let args = self.iface_args()?;
            out.push(BoundTy {
                name,
                span,
                args,
                func: None,
            });
            if !self.eat(&Tok::Plus) {
                break;
            }
        }
        Ok(out)
    }

    /// `<u64>` after the name of an interface.
    fn iface_args(&mut self) -> PResult<Vec<TypeExpr>> {
        if self.peek() == &Tok::Lt {
            return self.generic_args();
        }
        Ok(Vec::new())
    }

    /// Whether the tokens start the type of a function, `bool fn(u8)`.
    fn starts_fn_type(&self) -> bool {
        let start = match self.peek() {
            Tok::Const => 1,
            _ => 0,
        };
        self.type_end(start)
            .is_some_and(|end| self.peek_at(end - 1) == &Tok::RParen)
    }

    /// `T: Eq + Show`.
    fn bound(&mut self) -> PResult<Bound> {
        let (param, span) = self.ident("a type parameter")?;
        self.expect(Tok::Colon)?;
        let ifaces = self.bound_list()?;
        Ok(Bound {
            param,
            span,
            ifaces,
        })
    }

    /// `where c1, c2`: conditions on values, and `T: I` conditions on types.
    /// `from(a, it.rest, dest: origin)` after the parameters (Chapter 18).
    /// `from` is not a keyword: a type may have a function named `from`.
    fn origins_clause(&mut self) -> PResult<Option<Origins>> {
        if !(matches!(self.peek(), Tok::Ident(s) if s == "from") && self.peek_at(1) == &Tok::LParen)
        {
            return Ok(None);
        }
        let start = self.bump().span;
        self.expect(Tok::LParen)?;
        let mut from = Origins {
            result: Vec::new(),
            stores: Vec::new(),
            span: start,
        };
        loop {
            let first = self.origin_path()?;
            if self.eat(&Tok::Colon) {
                let origin = self.origin_path()?;
                from.stores.push((first, origin));
            } else {
                from.result.push(first);
            }
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        let end = self.expect(Tok::RParen)?;
        from.span = start.to(end);
        Ok(Some(from))
    }

    fn origin_path(&mut self) -> PResult<FromPath> {
        let (name, span) = self.ident("a parameter")?;
        let mut path = FromPath {
            parts: vec![name],
            span,
        };
        while self.eat(&Tok::Dot) {
            let (name, s) = self.ident("a field")?;
            path.parts.push(name);
            path.span = span.to(s);
        }
        Ok(path)
    }

    fn where_clause(&mut self) -> PResult<(Vec<Expr>, Vec<Bound>)> {
        let mut conds = Vec::new();
        let mut bounds = Vec::new();
        if self.eat(&Tok::Where) {
            loop {
                if matches!(self.peek(), Tok::Ident(_)) && self.peek_at(1) == &Tok::Colon {
                    bounds.push(self.bound()?);
                } else {
                    conds.push(self.expr()?);
                }
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
        }
        Ok((conds, bounds))
    }

    /// The `>` that closes a list of template parameters or arguments. A `>>`
    /// closes two lists: the first `>` is taken and the second stays.
    fn close_angle(&mut self) -> PResult<Span> {
        let gt = self.split_angle()?;
        self.angles.push(gt.lo);
        Ok(gt)
    }

    fn split_angle(&mut self) -> PResult<Span> {
        if self.peek() == &Tok::Shr {
            let t = self.toks[self.pos].clone();
            let mid = t.span.lo + 1;
            self.toks[self.pos] = Token {
                tok: Tok::Gt,
                span: Span {
                    file: t.span.file,
                    lo: mid,
                    hi: t.span.hi,
                },
            };
            return Ok(Span {
                file: t.span.file,
                lo: t.span.lo,
                hi: mid,
            });
        }
        self.expect(Tok::Gt)
    }

    /// `<u8, 4>`: the arguments of a template in a type.
    fn generic_args(&mut self) -> PResult<Vec<TypeExpr>> {
        let lt = self.expect(Tok::Lt)?;
        self.angles.push(lt.lo);
        let mut out = Vec::new();
        loop {
            let span = self.span();
            match self.peek().clone() {
                Tok::Int(v) => {
                    self.bump();
                    out.push(TypeExpr {
                        kind: TypeKind::Value(Box::new(Expr {
                            kind: ExprKind::Int(v),
                            span,
                            paren: false,
                        })),
                        span,
                    });
                }
                Tok::LParen | Tok::Minus | Tok::True | Tok::False => {
                    let e = self.unary()?;
                    let span = e.span;
                    out.push(TypeExpr {
                        kind: TypeKind::Value(Box::new(e)),
                        span,
                    });
                }
                Tok::Auto => {
                    self.bump();
                    out.push(TypeExpr {
                        kind: TypeKind::Named(None, "auto".into()),
                        span,
                    });
                }
                // `Ptr<const u8>`: which templates take it is not known here.
                Tok::Const if self.peek_at(1) != &Tok::Ref => {
                    self.bump();
                    let inner = self.type_expr()?;
                    out.push(match slice_at_top(&inner) {
                        true => self.read_only(span, inner)?,
                        false => TypeExpr {
                            span: span.to(inner.span),
                            kind: TypeKind::Const(Box::new(inner)),
                        },
                    });
                }
                _ => out.push(self.type_expr()?),
            }
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        self.close_angle()?;
        Ok(out)
    }

    /// Whether the tokens from `i` are `<` ... `>` holding only what the
    /// arguments of a template may hold; returns the position after `>`.
    fn angle_args_end(&self, mut i: usize) -> Option<usize> {
        if self.peek_at(i) != &Tok::Lt {
            return None;
        }
        i += 1;
        let mut depth = 1;
        let mut parens = 0;
        loop {
            match self.peek_at(i) {
                Tok::Lt if parens == 0 => depth += 1,
                Tok::Gt if parens == 0 => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                Tok::Shr if parens == 0 => {
                    if depth <= 2 {
                        return if depth == 2 { Some(i + 1) } else { None };
                    }
                    depth -= 2;
                }
                // What `generic_args` accepts: types, and values such as
                // `-1`, `(N + 1)` or `true`.
                Tok::Ident(_)
                | Tok::Int(_)
                | Tok::Comma
                | Tok::Dot
                | Tok::LBracket
                | Tok::RBracket
                | Tok::Question
                | Tok::Bang
                | Tok::Auto
                | Tok::Const
                | Tok::Ref
                | Tok::Fn
                | Tok::Void
                | Tok::True
                | Tok::False
                | Tok::Minus => {}
                Tok::LParen => parens += 1,
                Tok::RParen => {
                    if parens == 0 {
                        return None;
                    }
                    parens -= 1;
                }
                Tok::Plus | Tok::Star | Tok::Slash | Tok::Percent if parens > 0 => {}
                _ => return None,
            }
            i += 1;
        }
    }

    /// The attributes before an item: `@name` or `@name(arguments)`. The
    /// arguments are kept when they are one name; others are skipped to the
    /// closing parenthesis and judged by the checker.
    fn attrs(&mut self) -> PResult<Vec<Attr>> {
        let mut attrs = Vec::new();
        while self.peek() == &Tok::At {
            let start = self.bump().span;
            let (name, name_span) = self.ident("an attribute name")?;
            let mut end = name_span;
            let mut arg = None;
            let mut number = None;
            let mut text = None;
            let mut names = Vec::new();
            let mut numbers = Vec::new();
            let mut has_args = false;
            let mut cond = None;
            if name == "after" && self.eat(&Tok::LParen) {
                // What holds when a function of the library returns: one
                // condition over its parameters.
                has_args = true;
                cond = Some(Box::new(self.expr()?));
                end = self.expect(Tok::RParen)?;
            } else if self.eat(&Tok::LParen) {
                has_args = true;
                let first = self.pos;
                let mut depth = 1;
                while depth > 0 && self.peek() != &Tok::Eof {
                    match self.peek() {
                        Tok::LParen => depth += 1,
                        Tok::RParen => depth -= 1,
                        _ => {}
                    }
                    end = self.bump().span;
                }
                if depth > 0 {
                    return Err(self.syntax_error("`)`"));
                }
                if self.pos == first + 2 {
                    let at = self.toks[first].span;
                    match &self.toks[first].tok {
                        Tok::Ident(n) => arg = Some((n.clone(), at)),
                        Tok::Int(n) => number = Some((*n, at)),
                        Tok::Str(s) => text = String::from_utf8(s.clone()).ok(),
                        _ => {}
                    }
                }
                names = attr_names(&self.toks[first..self.pos - 1]);
                numbers = attr_numbers(&self.toks[first..self.pos - 1]);
            }
            attrs.push(Attr {
                name,
                arg,
                number,
                numbers,
                text,
                names,
                has_args,
                cond,
                span: start.to(end),
            });
        }
        Ok(attrs)
    }

    /// `T x`, `ref T x`, `const ref T x` or `const T[] x`.
    fn param(&mut self) -> PResult<Param> {
        let start = self.span();
        let mut is_const = self.eat(&Tok::Const);
        let is_ref = self.eat(&Tok::Ref);
        if is_ref && self.peek() == &Tok::Question {
            let at = start.to(self.bump().span);
            self.diags.push(
                Diagnostic::new(
                    "E0201",
                    at,
                    "a parameter is not a reference that may be missing",
                )
                .label("`ref?` is only a result or a local")
                .help("take a `ref` and let the caller decide, or take a `T?`"),
            );
        }
        let mode_span = (is_const && is_ref).then(|| start.to(self.prev_span()));
        let mode = match (is_const, is_ref) {
            (_, false) => ParamMode::Value,
            (false, true) => ParamMode::Ref,
            (true, true) => ParamMode::ConstRef,
        };
        let mut ty = self.type_expr()?;
        if !is_ref {
            ty = self.read_only_result(start, ty, &mut is_const)?;
        }
        let (name, span) = self.ident("a parameter name")?;
        Ok(Param {
            mode,
            is_const: is_const && !is_ref,
            ty,
            name,
            span,
            mode_span,
        })
    }

    fn type_expr(&mut self) -> PResult<TypeExpr> {
        self.within(|p| p.chain(Self::type_inside))
    }

    fn type_inside(&mut self) -> PResult<TypeExpr> {
        let start = self.span();
        // `ref T`, `const ref T`, `ref? T` and `const ref? T`: the `?` comes
        // right after `ref`, since `ref T?` is a reference to an optional.
        let konst = self.peek() == &Tok::Const && self.peek_at(1) == &Tok::Ref;
        if konst || self.peek() == &Tok::Ref {
            if konst {
                self.bump();
            }
            self.bump();
            let optional = self.eat(&Tok::Question);
            let inner = self.type_expr()?;
            let span = start.to(inner.span);
            return Ok(TypeExpr {
                kind: TypeKind::Ref(Box::new(inner), !konst, optional),
                span,
            });
        }
        if self.eat(&Tok::Const) {
            let inner = self.type_expr()?;
            return self.read_only(start, inner);
        }
        let mut ty = if self.eat(&Tok::Void) {
            TypeExpr {
                kind: TypeKind::Void,
                span: start,
            }
        } else if self.eat(&Tok::Dyn) {
            let (first, sp) = self.ident("an interface name")?;
            let (module, name, end) = if self.eat(&Tok::Dot) {
                let (second, sp2) = self.ident("an interface name")?;
                (Some(first), second, sp2)
            } else {
                (None, first, sp)
            };
            let args = self.iface_args()?;
            let end = if args.is_empty() {
                end
            } else {
                self.prev_span()
            };
            TypeExpr {
                kind: TypeKind::Dyn(module, name, args),
                span: start.to(end),
            }
        } else {
            let (first, sp) = self.ident("a type")?;
            let owner = self.owner_of_pool(&first);
            let (module, name, span) = if self.peek() == &Tok::Dot {
                self.bump();
                let (mut name, mut end) = self.ident("a type name")?;
                // `sched.Tasks.Id`, the handle of a pool of a module, and
                // `doc.Document.Nodes.Id`, of one of a struct.
                while self.peek() == &Tok::Dot && matches!(self.peek_at(1), Tok::Ident(_)) {
                    self.bump();
                    let (next, at) = self.ident("a type name")?;
                    name = format!("{name}.{next}");
                    end = at;
                }
                match owner {
                    Some(owner) => (Some(owner), format!("{first}.{name}"), sp.to(end)),
                    None => (Some(first), name, sp.to(end)),
                }
            } else {
                (None, first, sp)
            };
            if self.peek() == &Tok::Lt {
                let args = self.generic_args()?;
                let end = self.prev_span();
                TypeExpr {
                    kind: TypeKind::Generic(module, name, args),
                    span: span.to(end),
                }
            } else {
                TypeExpr {
                    kind: TypeKind::Named(module, name),
                    span,
                }
            }
        };
        let mut steps = 0;
        loop {
            if steps > 0 {
                self.step()?;
            }
            if steps == NESTED {
                return Err(self.too_deep(format!("a type of more than {NESTED} levels")));
            }
            steps += 1;
            if self.peek() == &Tok::Fn && !self.no_fn_type {
                ty = self.fn_type(ty)?;
                continue;
            }
            if self.peek() == &Tok::Bang && matches!(self.peek_at(1), Tok::Ident(_)) {
                self.bump();
                // The error is a name: `u32!Error fn()` is a function.
                let outer = std::mem::replace(&mut self.no_fn_type, true);
                let err = self.type_expr();
                self.no_fn_type = outer;
                let err = err?;
                let span = ty.span.to(err.span);
                ty = TypeExpr {
                    kind: TypeKind::Res(Box::new(ty), Box::new(err)),
                    span,
                };
                if self.peek() == &Tok::Fn && !self.no_fn_type {
                    continue;
                }
                break;
            }
            if !matches!(self.peek(), Tok::LBracket | Tok::Question) {
                break;
            }
            if self.peek() == &Tok::Question {
                let end = self.bump().span;
                let span = ty.span.to(end);
                ty = TypeExpr {
                    kind: TypeKind::Opt(Box::new(ty)),
                    span,
                };
                continue;
            }
            self.bump();
            if self.peek() == &Tok::RBracket {
                let end = self.bump().span;
                let span = ty.span.to(end);
                ty = TypeExpr {
                    kind: TypeKind::Slice(Box::new(ty)),
                    span,
                };
                continue;
            }
            let n = match (self.peek().clone(), self.peek_at(1)) {
                (Tok::Int(v), Tok::RBracket) => {
                    self.bump();
                    ArrayLen::Lit(v as u64)
                }
                (Tok::Int(_) | Tok::Ident(_) | Tok::LParen, _) => {
                    ArrayLen::Expr(Box::new(self.expr()?))
                }
                _ => return Err(self.syntax_error("the array length")),
            };
            let end = self.expect(Tok::RBracket)?;
            let span = ty.span.to(end);
            ty = TypeExpr {
                kind: TypeKind::Array(Box::new(ty), n),
                span,
            };
        }
        Ok(ty)
    }

    /// `fn(u8, ref Wave)` after the type of the result.
    fn fn_type(&mut self, ret: TypeExpr) -> PResult<TypeExpr> {
        self.bump();
        self.expect(Tok::LParen)?;
        let outer = std::mem::replace(&mut self.no_fn_type, false);
        let params = self.fn_type_params();
        self.no_fn_type = outer;
        let params = params?;
        let end = self.expect(Tok::RParen)?;
        let span = ret.span.to(end);
        Ok(TypeExpr {
            kind: TypeKind::Fn(Box::new(FnTypeExpr { ret, params })),
            span,
        })
    }

    fn fn_type_params(&mut self) -> PResult<Vec<(ParamMode, TypeExpr)>> {
        let mut params = Vec::new();
        while self.peek() != &Tok::RParen {
            let konst = self.peek() == &Tok::Const && self.peek_at(1) == &Tok::Ref;
            if konst {
                self.bump();
            }
            let mode = match (konst, self.eat(&Tok::Ref)) {
                (true, _) => ParamMode::ConstRef,
                (false, true) => ParamMode::Ref,
                _ => ParamMode::Value,
            };
            params.push((mode, self.type_expr()?));
            if !self.eat(&Tok::Comma) {
                break;
            }
        }
        Ok(params)
    }

    /// `const u8[] fn(u32) next`: the `const` is of the slice the function
    /// gives, and not of the variable.
    fn read_only_result(
        &mut self,
        start: Span,
        ty: TypeExpr,
        is_const: &mut bool,
    ) -> PResult<TypeExpr> {
        let slice = matches!(&ty.kind, TypeKind::Fn(f) if slice_at_top(&f.ret));
        if slice && std::mem::take(is_const) {
            return self.read_only(start, ty);
        }
        Ok(ty)
    }

    /// `const` written at `start` before `inner`: only a slice, alone or
    /// under `?` or `!E`, can be read only.
    fn read_only(&mut self, start: Span, inner: TypeExpr) -> PResult<TypeExpr> {
        if !slice_at_top(&inner) {
            self.diags.push(
                Diagnostic::new("E0002", start, "`const` before a type that is not a slice")
                    .label("only a slice is read only by its type, as in `const u8[]`"),
            );
            return Err(Bail);
        }
        let span = start.to(inner.span);
        if let TypeKind::Fn(f) = inner.kind {
            let ret = self.read_only(start, f.ret)?;
            return Ok(TypeExpr {
                kind: TypeKind::Fn(Box::new(FnTypeExpr { ret, ..*f })),
                span,
            });
        }
        Ok(TypeExpr {
            kind: TypeKind::Const(Box::new(inner)),
            span,
        })
    }

    /// The position after `[ length ]` when the tokens from `i` are a length
    /// that can be written in a type: a number, a name, a name of a module
    /// (`lim.CAP`), and arithmetic of those in parentheses or not. `None`
    /// for anything else, such as `[]` or an index with a call.
    fn length_end(&self, i: usize) -> Option<usize> {
        if self.peek_at(i) != &Tok::LBracket {
            return None;
        }
        let mut j = i + 1;
        let mut depth = 0usize;
        let mut operand = false;
        loop {
            match self.peek_at(j) {
                Tok::Int(_) | Tok::Ident(_) => operand = true,
                Tok::Dot if operand && matches!(self.peek_at(j + 1), Tok::Ident(_)) => {}
                Tok::Plus | Tok::Minus | Tok::Star | Tok::Slash | Tok::Percent => operand = false,
                Tok::LParen => depth += 1,
                Tok::RParen if depth > 0 => depth -= 1,
                Tok::RBracket if depth == 0 && operand => return Some(j + 1),
                _ => return None,
            }
            j += 1;
        }
    }

    /// `T x`, `a.T x` or `T[N] x` at the start of a statement.
    fn looks_like_decl(&self) -> bool {
        // `ring.` and `handler.uart.` before a line that starts with a name
        // are not types.
        if self.has_cursor {
            let mut end = 0;
            while self.peek_at(end + 1) == &Tok::Dot {
                end += 2;
            }
            if matches!(self.peek_at(end), Tok::Ident(n) if n == crate::names::CURSOR) {
                return false;
            }
        }
        if matches!(self.peek(), Tok::Auto | Tok::Const | Tok::Ref) {
            return true;
        }
        let Some(i) = self.type_end(0) else {
            return false;
        };
        if !matches!(self.peek_at(i), Tok::Ident(_)) {
            return false;
        }
        // `u32 primes[5] = ...`, the C way: parsed as a declaration so that
        // the error can show the Grizzly way.
        let mut j = i + 1;
        while self.peek_at(j) == &Tok::LBracket
            && matches!(self.peek_at(j + 1), Tok::Int(_))
            && self.peek_at(j + 2) == &Tok::RBracket
        {
            j += 3;
        }
        matches!(self.peek_at(j), Tok::Eq | Tok::Semi)
    }

    /// The position after the type that the tokens from `i` may be, when
    /// they may be one.
    fn type_end(&self, mut i: usize) -> Option<usize> {
        match self.peek_at(i) {
            Tok::Void if self.peek_at(i + 1) == &Tok::Fn => i += 1,
            Tok::Void
                if self.peek_at(i + 1) == &Tok::Bang
                    && matches!(self.peek_at(i + 2), Tok::Ident(_)) =>
            {
                i += 1
            }
            Tok::Ident(_) => i += 1,
            _ => return None,
        }
        for _ in 0..3 {
            if self.peek_at(i) == &Tok::Dot && matches!(self.peek_at(i + 1), Tok::Ident(_)) {
                i += 2;
            }
        }
        if let Some(end) = self.angle_args_end(i) {
            i = end;
        }
        loop {
            if let Some(end) = self.length_end(i) {
                i = end;
            } else if self.peek_at(i) == &Tok::LBracket && self.peek_at(i + 1) == &Tok::RBracket {
                i += 2;
            } else if self.peek_at(i) == &Tok::Question {
                i += 1;
            } else if self.peek_at(i) == &Tok::Bang && matches!(self.peek_at(i + 1), Tok::Ident(_))
            {
                i += 2;
                for _ in 0..2 {
                    if self.peek_at(i) == &Tok::Dot && matches!(self.peek_at(i + 1), Tok::Ident(_))
                    {
                        i += 2;
                    }
                }
            } else if self.peek_at(i) == &Tok::Fn && self.peek_at(i + 1) == &Tok::LParen {
                i = self.group_end(i + 1)?;
            } else {
                return Some(i);
            }
        }
    }

    /// The position after the `)` that closes the `(` at `i`.
    fn group_end(&self, mut i: usize) -> Option<usize> {
        let mut depth = 0usize;
        loop {
            match self.peek_at(i) {
                Tok::LParen => depth += 1,
                Tok::RParen if depth == 1 => return Some(i + 1),
                Tok::RParen => depth -= 1,
                Tok::Eof | Tok::Semi | Tok::LBrace | Tok::RBrace => return None,
                _ => {}
            }
            i += 1;
        }
    }

    /// A block. Errors inside are reported and the block still comes back.
    fn block(&mut self) -> Block {
        let start = self.span();
        if self.expect(Tok::LBrace).is_err() {
            self.recover_stmt();
            return Block {
                stmts: Vec::new(),
                span: start,
            };
        }
        let mut stmts = Vec::new();
        while self.peek() != &Tok::RBrace && self.peek() != &Tok::Eof {
            let before = self.pos;
            match self.stmt() {
                Ok(s) => stmts.push(s),
                Err(Bail) => {
                    self.recover_stmt();
                    if self.pos == before {
                        self.bump();
                    }
                }
            }
            self.forgive = false;
        }
        let end = self.span();
        let _ = self.expect(Tok::RBrace);
        Block {
            stmts,
            span: start.to(end),
        }
    }

    /// The body a statement with the cursor does not have yet.
    fn no_block(&self) -> Block {
        Block {
            stmts: Vec::new(),
            span: self.prev_span(),
        }
    }

    /// The body of `if`, `else`, `while` and `for` must be a block (FR-031).
    fn body(&mut self, after: &str) -> PResult<Block> {
        if self.peek() != &Tok::LBrace {
            if self.forgive {
                return Ok(self.no_block());
            }
            self.diags.push(
                Diagnostic::new(
                    "E0003",
                    self.span(),
                    format!("the body of `{after}` must be between braces"),
                )
                .label("expected `{`"),
            );
            return Err(Bail);
        }
        Ok(self.block())
    }

    fn stmt(&mut self) -> PResult<Stmt> {
        self.within(Self::stmt_inside)
    }

    fn stmt_inside(&mut self) -> PResult<Stmt> {
        let start = self.span();
        match self.peek() {
            Tok::LBrace => Ok(Stmt::Block(self.block())),
            Tok::If => self.if_stmt(),
            Tok::While => {
                self.bump();
                self.expect(Tok::LParen)?;
                let cond = self.expr()?;
                self.expect(Tok::RParen)?;
                let body = self.body("while")?;
                Ok(Stmt::While {
                    cond,
                    span: start.to(body.span),
                    body,
                })
            }
            Tok::For => {
                self.bump();
                self.expect(Tok::LParen)?;
                let (var, var_span) = self.ident("the loop variable")?;
                self.expect(Tok::In)?;
                let rev = self.eat(&Tok::Rev);
                let start_e = self.binary(4)?;
                if !rev
                    && (self.peek() == &Tok::RParen || self.forgive && self.peek() != &Tok::DotDot)
                {
                    self.expect(Tok::RParen)?;
                    let body = self.body("for")?;
                    return Ok(Stmt::ForEach {
                        var,
                        var_span,
                        iter: start_e,
                        span: start.to(body.span),
                        body,
                    });
                }
                if rev && self.peek() == &Tok::RParen {
                    self.diags.push(
                        Diagnostic::new(
                            "E0201",
                            start_e.span,
                            "`rev` goes over a range, as `rev 0..n`",
                        )
                        .label("not a range")
                        .help("for the elements of `xs` from the last one, write `for (i in rev 0..xs.len())`"),
                    );
                    return Err(Bail);
                }
                self.expect(Tok::DotDot)?;
                let end_e = self.binary(4)?;
                let step = if self.eat(&Tok::By) {
                    Some(self.binary(4)?)
                } else {
                    None
                };
                self.expect(Tok::RParen)?;
                let body = self.body("for")?;
                Ok(Stmt::For {
                    var,
                    var_span,
                    rev,
                    start: start_e,
                    end: end_e,
                    step,
                    span: start.to(body.span),
                    body,
                })
            }
            Tok::Switch => self.switch_stmt(),
            Tok::Select => self.select_stmt(),
            Tok::Break => {
                self.bump();
                self.expect(Tok::Semi)?;
                Ok(Stmt::Break(start))
            }
            Tok::Continue => {
                self.bump();
                self.expect(Tok::Semi)?;
                Ok(Stmt::Continue(start))
            }
            Tok::Defer => {
                self.bump();
                let s = self.stmt()?;
                Ok(Stmt::Defer(Box::new(s), start))
            }
            Tok::Return => {
                self.bump();
                if self.eat(&Tok::Semi) {
                    return Ok(Stmt::Return(None, start));
                }
                let e = self.expr()?;
                self.expect(Tok::Semi)?;
                Ok(Stmt::Return(Some(e), start))
            }
            Tok::Ident(n) if n == "_" && self.peek_at(1) == &Tok::Eq => {
                self.bump();
                self.bump();
                let value = self.expr()?;
                let end = self.expect(Tok::Semi)?;
                Ok(Stmt::Discard(value, start.to(end)))
            }
            _ if self.looks_like_decl() => self.decl(),
            _ => {
                let target = self.expr()?;
                if let Some(op) = assign_op(self.peek()) {
                    self.bump();
                    let value = self.expr()?;
                    let (els, end) = self.or_else()?;
                    return Ok(Stmt::Assign {
                        target,
                        op,
                        value,
                        els,
                        span: start.to(end),
                    });
                }
                if self.peek() == &Tok::Else {
                    if let ExprKind::Try(inner) = target.kind {
                        let (els, end) = self.or_else()?;
                        let els = els.expect("`or_else` after `else` gives one");
                        return Ok(Stmt::TryElse(*inner, els, start.to(end)));
                    }
                }
                self.expect(Tok::Semi)?;
                Ok(Stmt::Expr(target))
            }
        }
    }

    fn decl(&mut self) -> PResult<Stmt> {
        let start = self.span();
        let mut is_const = self.peek_at(1) != &Tok::Ref && self.eat(&Tok::Const);
        let ty = if self.eat(&Tok::Auto) {
            None
        } else {
            let ty = self.type_expr()?;
            Some(self.read_only_result(start, ty, &mut is_const)?)
        };
        let (name, name_span) = self.ident("a variable name")?;
        let mut ty = ty;
        let mut dims = Vec::new();
        let mut c_end = name_span;
        while self.peek() == &Tok::LBracket {
            self.bump();
            let Tok::Int(n) = self.peek().clone() else {
                return Err(self.syntax_error("the array length"));
            };
            self.bump();
            c_end = self.expect(Tok::RBracket)?;
            dims.push(n as u64);
        }
        if !dims.is_empty() {
            let shown_ty = match &ty {
                Some(TypeExpr {
                    kind: TypeKind::Named(None, t),
                    ..
                }) => t.clone(),
                Some(TypeExpr {
                    kind: TypeKind::Named(Some(m), t),
                    ..
                }) => format!("{m}.{t}"),
                _ => "T".into(),
            };
            let sizes: String = dims.iter().map(|n| format!("[{n}]")).collect();
            self.diags.push(
                Diagnostic::new(
                    "E0002",
                    name_span.to(c_end),
                    "the length of an array is part of its type, written before the name",
                )
                .label(format!("write `{shown_ty}{sizes} {name}`"))
                .help("Grizzly writes the whole type first, as in `u32[5] primes`"),
            );
            if let Some(t) = ty.take() {
                let mut t = t;
                for n in dims {
                    let span = t.span.to(c_end);
                    t = TypeExpr {
                        kind: TypeKind::Array(Box::new(t), ArrayLen::Lit(n)),
                        span,
                    };
                }
                ty = Some(t);
            }
        }
        let init = if self.eat(&Tok::Eq) {
            Some(self.expr()?)
        } else {
            None
        };
        let (els, end) = if init.is_some() {
            self.or_else()?
        } else {
            (None, self.expect(Tok::Semi)?)
        };
        Ok(Stmt::Let {
            ty,
            is_const,
            name,
            name_span,
            init,
            els,
            span: start.to(end),
        })
    }

    /// The end of a declaration or assignment: `;`, `else value;` or
    /// `else { ... }`. Returns the span of its last token.
    fn or_else(&mut self) -> PResult<(Option<OrElse>, Span)> {
        if !self.eat(&Tok::Else) {
            return Ok((None, self.expect(Tok::Semi)?));
        }
        if self.peek() == &Tok::LBrace {
            let b = self.block();
            let end = b.span;
            return Ok((Some(OrElse::Block(b)), end));
        }
        let v = self.expr()?;
        let end = self.expect(Tok::Semi)?;
        Ok((Some(OrElse::Value(v)), end))
    }

    /// `switch (e) { case p, q: stmt  case r { ... }  default: stmt }`.
    fn switch_stmt(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        self.expect(Tok::LParen)?;
        let scrutinee = self.expr()?;
        self.expect(Tok::RParen)?;
        let mut cases = Vec::new();
        if self.forgive && self.peek() != &Tok::LBrace {
            return Ok(Stmt::Switch {
                scrutinee,
                cases,
                span: start.to(self.prev_span()),
            });
        }
        self.expect(Tok::LBrace)?;
        while self.peek() != &Tok::RBrace && self.peek() != &Tok::Eof {
            let cstart = self.span();
            let mut patterns = Vec::new();
            if self.eat(&Tok::Default) {
            } else if self.eat(&Tok::Case) {
                loop {
                    patterns.push(self.pattern()?);
                    if !self.eat(&Tok::Comma) {
                        break;
                    }
                }
            } else if self.passed {
                // A brace missing before the cursor ended a case too soon.
                break;
            } else {
                return Err(self.syntax_error("`case`, `default` or `}`"));
            }
            let body = if self.eat(&Tok::Colon) {
                let s = match self.stmt() {
                    Ok(s) => s,
                    Err(Bail) if self.passed => break,
                    Err(Bail) => return Err(Bail),
                };
                let span = cstart.to(self.prev_span());
                Block {
                    stmts: vec![s],
                    span,
                }
            } else if self.peek() == &Tok::LBrace {
                self.block()
            } else if self.forgive {
                // What follows was between the braces of this case.
                self.forgive = false;
                let mut body = self.no_block();
                while !matches!(
                    self.peek(),
                    Tok::Case | Tok::Default | Tok::RBrace | Tok::Eof
                ) {
                    match self.stmt() {
                        Ok(s) => body.stmts.push(s),
                        Err(Bail) => break,
                    }
                }
                body
            } else {
                return Err(self.syntax_error("`:` or `{`"));
            };
            let span = cstart.to(self.prev_span());
            cases.push(Case {
                patterns,
                body,
                span,
            });
        }
        let end = self.end_of_members()?;
        Ok(Stmt::Switch {
            scrutinee,
            cases,
            span: start.to(end),
        })
    }

    /// `select { case wait { ... } else { ... } ... default { ... } }`.
    fn select_stmt(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let mut cases = Vec::new();
        let mut default = None;
        if self.forgive && self.peek() != &Tok::LBrace {
            let span = start.to(self.prev_span());
            return Ok(Stmt::Select {
                cases,
                default,
                span,
            });
        }
        self.expect(Tok::LBrace)?;
        while self.peek() != &Tok::RBrace && self.peek() != &Tok::Eof {
            let cstart = self.span();
            if self.peek() == &Tok::Default {
                let at = self.bump().span;
                let body = self.block();
                if default.replace(body).is_some() {
                    self.diags.push(
                        Diagnostic::new("E0102", at, "a `select` has one `default`")
                            .label("a second `default`"),
                    );
                }
                continue;
            }
            if !self.eat(&Tok::Case) {
                if self.passed {
                    // A brace missing before the cursor ended a case too soon.
                    break;
                }
                return Err(self.syntax_error("`case`, `default` or `}`"));
            }
            let cond = self.expr()?;
            let body = if self.forgive && self.peek() != &Tok::LBrace {
                self.no_block()
            } else {
                self.block()
            };
            let els = match self.eat(&Tok::Else) {
                true => Some(self.block()),
                false => None,
            };
            cases.push(SelectCase {
                cond,
                body,
                els,
                span: cstart.to(self.prev_span()),
            });
        }
        let end = self.end_of_members()?;
        Ok(Stmt::Select {
            cases,
            default,
            span: start.to(end),
        })
    }

    /// A pattern (Appendix E): `_`, a name, a number, a character, a text,
    /// `Type.Variant(p, ...)`, `some p` or `none`.
    fn pattern(&mut self) -> PResult<Pattern> {
        self.within(Self::pattern_inside)
    }

    fn pattern_inside(&mut self) -> PResult<Pattern> {
        let start = self.span();
        let kind = match self.peek().clone() {
            Tok::None => {
                self.bump();
                PatKind::None
            }
            Tok::Int(v) => {
                self.bump();
                PatKind::Int(v as i128)
            }
            Tok::Minus => {
                self.bump();
                let Tok::Int(v) = self.peek().clone() else {
                    return Err(self.syntax_error("a number"));
                };
                self.bump();
                PatKind::Int(-(v as i128))
            }
            Tok::Char(c) => {
                self.bump();
                PatKind::Char(c)
            }
            Tok::Str(s) => {
                self.bump();
                PatKind::Str(s)
            }
            Tok::Ident(n) if n == "_" => {
                self.bump();
                PatKind::Wild
            }
            Tok::Ident(n)
                if (n == "ok" || n == "err")
                    && matches!(
                        self.peek_at(1),
                        Tok::Ident(_)
                            | Tok::Int(_)
                            | Tok::Char(_)
                            | Tok::Str(_)
                            | Tok::Minus
                            | Tok::None
                    ) =>
            {
                self.bump();
                let inner = Box::new(self.pattern()?);
                if n == "ok" {
                    PatKind::Ok(inner)
                } else {
                    PatKind::Err(inner)
                }
            }
            // `ok` and `err` alone would bind the whole error union, and the
            // test would always be true (BUG-006): they need a pattern.
            Tok::Ident(n) if n == "ok" || n == "err" => {
                self.bump();
                let found = describe(self.peek());
                self.diags.push(
                    Diagnostic::new(
                        "E0002",
                        self.span(),
                        format!("expected a pattern after `{n}`, found {found}"),
                    )
                    .label("expected a pattern")
                    .help(format!(
                        "write `{n} _` to only test it, or `{n} {}` to name the value",
                        if n == "ok" { "value" } else { "e" }
                    )),
                );
                // Read as `ok _` or `err _`, so nothing else is reported.
                let wild = Box::new(Pattern {
                    kind: PatKind::Wild,
                    span: self.prev_span(),
                });
                if n == "ok" {
                    PatKind::Ok(wild)
                } else {
                    PatKind::Err(wild)
                }
            }
            Tok::Ident(n) if n == "some" => {
                self.bump();
                let inner = if matches!(
                    self.peek(),
                    Tok::Ident(_)
                        | Tok::Int(_)
                        | Tok::Char(_)
                        | Tok::Str(_)
                        | Tok::Minus
                        | Tok::None
                ) {
                    Some(Box::new(self.pattern()?))
                } else {
                    None
                };
                PatKind::Some(inner)
            }
            Tok::Ident(_) => {
                let first = self.ident("a name")?.0;
                let mut path: Vec<String> = self.owner_of_pool(&first).into_iter().collect();
                path.push(first);
                while self.peek() == &Tok::Dot {
                    self.bump();
                    path.push(self.ident("a variant name")?.0);
                }
                let args = if self.eat(&Tok::LParen) {
                    let mut list = Vec::new();
                    if self.peek() != &Tok::RParen {
                        loop {
                            list.push(self.pattern()?);
                            if !self.eat(&Tok::Comma) {
                                break;
                            }
                        }
                    }
                    self.expect(Tok::RParen)?;
                    Some(list)
                } else {
                    None
                };
                if path.len() == 1 && args.is_none() {
                    PatKind::Bind(path.pop().unwrap_or_default())
                } else {
                    PatKind::Variant(path, args)
                }
            }
            _ => return Err(self.syntax_error("a pattern")),
        };
        Ok(Pattern {
            kind,
            span: start.to(self.prev_span()),
        })
    }

    fn if_stmt(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        self.expect(Tok::LParen)?;
        let cond = self.expr()?;
        self.expect(Tok::RParen)?;
        let then = self.body("if")?;
        let mut span = start.to(then.span);
        let els = if self.eat(&Tok::Else) {
            if self.peek() == &Tok::If {
                let s = self.within(Self::if_stmt)?;
                Some(Box::new(s))
            } else {
                let b = self.body("else")?;
                span = span.to(b.span);
                Some(Box::new(Stmt::Block(b)))
            }
        } else {
            None
        };
        Ok(Stmt::If {
            cond,
            then,
            els,
            span,
        })
    }

    pub fn expr(&mut self) -> PResult<Expr> {
        self.within(|p| match p.starts_closure() {
            true => p.closure(),
            false => p.binary(1),
        })
    }

    /// Whether the tokens are `b =>`, `(a, b) =>`, `() =>` or `[n]` before
    /// one of these (Chapter 22). No other value starts with `[`.
    fn starts_closure(&self) -> bool {
        match self.peek() {
            Tok::LBracket => true,
            Tok::Ident(_) => self.peek_at(1) == &Tok::Arrow,
            Tok::LParen => {
                let mut i = 1;
                while matches!(self.peek_at(i), Tok::Ident(_) | Tok::Comma) {
                    i += 1;
                }
                self.peek_at(i) == &Tok::RParen && self.peek_at(i + 1) == &Tok::Arrow
            }
            _ => false,
        }
    }

    fn closure(&mut self) -> PResult<Expr> {
        let start = self.span();
        let mut carried = None;
        if self.eat(&Tok::LBracket) {
            let mut names = Vec::new();
            loop {
                names.push(self.ident("a variable")?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            let closed = self.peek() == &Tok::RBracket;
            self.expect(Tok::RBracket)?;
            // `[k` with the cursor, and nothing written after it yet.
            if self.forgive && !closed {
                let span = start.to(self.prev_span());
                let closure = Closure {
                    carried: Some(names),
                    params: Vec::new(),
                    body: ClosureBody::Block(self.no_block()),
                };
                return Ok(Expr {
                    kind: ExprKind::Closure(Box::new(closure)),
                    span,
                    paren: false,
                });
            }
            carried = Some(names);
        }
        let mut params = Vec::new();
        if self.eat(&Tok::LParen) {
            while self.peek() != &Tok::RParen {
                params.push(self.ident("a parameter name")?);
                if !self.eat(&Tok::Comma) {
                    break;
                }
            }
            self.expect(Tok::RParen)?;
        } else {
            params.push(self.ident("a parameter name")?);
        }
        self.expect(Tok::Arrow)?;
        let (body, end) = if self.peek() == &Tok::LBrace {
            let passed = self.passed;
            let b = self.block();
            // The cursor is in the body: the call around may not be closed.
            self.forgive |= self.passed && !passed;
            let end = b.span;
            (ClosureBody::Block(b), end)
        } else {
            let e = self.expr()?;
            let end = e.span;
            (ClosureBody::Expr(e), end)
        };
        self.marks.closures.push(start.to(end));
        Ok(Expr {
            kind: ExprKind::Closure(Box::new(Closure {
                carried,
                params,
                body,
            })),
            span: start.to(end),
            paren: false,
        })
    }

    fn binary(&mut self, min_prec: u8) -> PResult<Expr> {
        self.chain(|p| p.binary_inside(min_prec))
    }

    fn binary_inside(&mut self, min_prec: u8) -> PResult<Expr> {
        let mut lhs = self.unary()?;
        loop {
            if self.peek() == &Tok::Is && min_prec <= 3 {
                self.bump();
                let pat = self.pattern()?;
                self.step()?;
                let span = lhs.span.to(pat.span);
                lhs = Expr {
                    kind: ExprKind::Is(Box::new(lhs), Box::new(pat)),
                    span,
                    paren: false,
                };
                continue;
            }
            let Some((op, prec)) = binop_of(self.peek()) else {
                break;
            };
            if prec < min_prec {
                break;
            }
            let op_span = self.bump().span;
            let rhs = self.binary(prec + 1)?;
            self.check_mix(op, op_span, &lhs)?;
            self.check_mix(op, op_span, &rhs)?;
            self.step()?;
            let span = lhs.span.to(rhs.span);
            lhs = Expr {
                kind: ExprKind::Binary(op, Box::new(lhs), Box::new(rhs), op_span),
                span,
                paren: false,
            };
        }
        Ok(lhs)
    }

    /// Mixes of operators that need parentheses (FR-064, FR-066).
    fn check_mix(&mut self, op: BinOp, op_span: Span, operand: &Expr) -> PResult<()> {
        if operand.paren {
            return Ok(());
        }
        let ExprKind::Binary(inner, _, _, inner_span) = &operand.kind else {
            return Ok(());
        };
        let inner = *inner;
        let bad = (op.is_bitwise() && inner.is_bitwise() && op != inner)
            || (op.is_bitwise() && inner.is_arith())
            || (op.is_arith() && inner.is_bitwise())
            || (op.is_comparison() && inner.is_comparison())
            || (op.is_logic() && inner.is_logic() && op != inner);
        if !bad {
            return Ok(());
        }
        let (first, second, span) = if inner_span.lo < op_span.lo {
            (inner, op, *inner_span)
        } else {
            (op, inner, op_span)
        };
        let message = if op.is_comparison() {
            format!(
                "comparisons cannot be chained: `{}` and `{}` need parentheses",
                first.symbol(),
                second.symbol()
            )
        } else {
            format!(
                "`{}` and `{}` cannot be mixed without parentheses",
                first.symbol(),
                second.symbol()
            )
        };
        self.diags.push(
            Diagnostic::new("E0004", span, message)
                .label("add parentheses to say which comes first"),
        );
        Err(Bail)
    }

    fn unary(&mut self) -> PResult<Expr> {
        let start = self.span();
        // `unsafe` signs the expression after it, which is what it was: the
        // word is kept apart, for `signed` (Chapter 30).
        if self.peek() == &Tok::Unsafe {
            let word = self.bump().span;
            let e = self.within(Self::unary)?;
            self.marks.signed.push((word, e.span));
            return Ok(e);
        }
        if self.peek() == &Tok::Try {
            self.bump();
            let e = self.within(Self::unary)?;
            let span = start.to(e.span);
            return Ok(Expr {
                kind: ExprKind::Try(Box::new(e)),
                span,
                paren: false,
            });
        }
        if self.peek() == &Tok::Amp {
            self.bump();
            let e = self.within(Self::unary)?;
            let span = start.to(e.span);
            return Ok(Expr {
                kind: ExprKind::Borrow(Box::new(e)),
                span,
                paren: false,
            });
        }
        let op = match self.peek() {
            Tok::Minus => Some(UnOp::Neg),
            Tok::Bang => Some(UnOp::Not),
            Tok::Tilde => Some(UnOp::BitNot),
            _ => None,
        };
        if let Some(op) = op {
            self.bump();
            let e = self.within(Self::unary)?;
            let span = start.to(e.span);
            return Ok(Expr {
                kind: ExprKind::Unary(op, Box::new(e)),
                span,
                paren: false,
            });
        }
        self.postfix()
    }

    fn postfix(&mut self) -> PResult<Expr> {
        self.chain(Self::postfix_inside)
    }

    fn postfix_inside(&mut self) -> PResult<Expr> {
        let mut e = self.primary()?;
        let mut more = false;
        loop {
            if std::mem::replace(&mut more, true) {
                self.step()?;
            }
            match self.peek() {
                Tok::Lt
                    if matches!(e.kind, ExprKind::Name(_) | ExprKind::Field(..))
                        && self.angle_args_end(0).is_some_and(|end| {
                            matches!(self.peek_at(end), Tok::LParen | Tok::Dot | Tok::Is)
                        }) =>
                {
                    let args = self.generic_args()?;
                    let span = e.span.to(self.prev_span());
                    e = Expr {
                        kind: ExprKind::Generic(Box::new(e), args),
                        span,
                        paren: false,
                    };
                }
                Tok::LParen => {
                    self.bump();
                    let mut args = Vec::new();
                    if self.peek() != &Tok::RParen {
                        loop {
                            args.push(self.arg()?);
                            if !self.eat(&Tok::Comma) {
                                break;
                            }
                        }
                    }
                    let end = self.expect(Tok::RParen)?;
                    let span = e.span.to(end);
                    e = Expr {
                        kind: ExprKind::Call(Box::new(e), args),
                        span,
                        paren: false,
                    };
                }
                Tok::Dot => {
                    self.bump();
                    let (name, nsp) = self.ident("a field name")?;
                    let span = e.span.to(nsp);
                    e = Expr {
                        kind: ExprKind::Field(Box::new(e), name, nsp),
                        span,
                        paren: false,
                    };
                }
                Tok::LBracket => {
                    self.bump();
                    let idx = self.expr()?;
                    if self.eat(&Tok::DotDot) {
                        let hi = self.expr()?;
                        let end = self.expect(Tok::RBracket)?;
                        let span = e.span.to(end);
                        e = Expr {
                            kind: ExprKind::Slice(Box::new(e), Box::new(idx), Box::new(hi)),
                            span,
                            paren: false,
                        };
                        continue;
                    }
                    let end = self.expect(Tok::RBracket)?;
                    let span = e.span.to(end);
                    e = Expr {
                        kind: ExprKind::Index(Box::new(e), Box::new(idx)),
                        span,
                        paren: false,
                    };
                }
                _ => return Ok(e),
            }
        }
    }

    /// An argument of a call: an expression, or `.name = e`.
    fn arg(&mut self) -> PResult<Expr> {
        if self.peek() != &Tok::Dot {
            return self.expr();
        }
        let start = self.bump().span;
        let (name, nsp) = self.ident("a parameter name")?;
        let value = self.named_value(&name, nsp)?;
        let span = start.to(value.span);
        Ok(Expr {
            kind: ExprKind::NamedArg(name, start.to(nsp), Box::new(value)),
            span,
            paren: false,
        })
    }

    /// `= e` after `.name`, which the cursor may not have yet.
    fn named_value(&mut self, name: &str, span: Span) -> PResult<Expr> {
        if self.peek() != &Tok::Eq && crate::names::is_cursor(name) {
            return Ok(Expr {
                kind: ExprKind::Error,
                span,
                paren: false,
            });
        }
        self.expect(Tok::Eq)?;
        self.expr()
    }

    fn primary(&mut self) -> PResult<Expr> {
        let span = self.span();
        let kind = match self.peek().clone() {
            Tok::Int(v) => {
                self.bump();
                ExprKind::Int(v)
            }
            Tok::Float(v) => {
                self.bump();
                ExprKind::Float(v)
            }
            Tok::Char(v) => {
                self.bump();
                ExprKind::Char(v)
            }
            Tok::Str(v) => {
                self.bump();
                ExprKind::Str(v)
            }
            Tok::True => {
                self.bump();
                ExprKind::Bool(true)
            }
            Tok::False => {
                self.bump();
                ExprKind::Bool(false)
            }
            Tok::None => {
                self.bump();
                ExprKind::None
            }
            Tok::Ident(name) => {
                self.bump();
                if (name == "wrap" || name == "sat" || name == "checked")
                    && self.peek() == &Tok::LParen
                {
                    self.bump();
                    let inner = self.expr()?;
                    let end = self.expect(Tok::RParen)?;
                    let mode = match name.as_str() {
                        "wrap" => ArithMode::Wrap,
                        "sat" => ArithMode::Sat,
                        _ => ArithMode::Report,
                    };
                    return Ok(Expr {
                        kind: ExprKind::Mode(mode, Box::new(inner)),
                        span: span.to(end),
                        paren: false,
                    });
                }
                match self.owner_of_pool(&name) {
                    // `Nodes.Error.OutOfMemory`, in the struct of the pool.
                    Some(owner) => {
                        let owner = Expr {
                            kind: ExprKind::Name(owner),
                            span,
                            paren: false,
                        };
                        ExprKind::Field(Box::new(owner), name, span)
                    }
                    None => ExprKind::Name(name),
                }
            }
            Tok::LParen => {
                self.bump();
                let mut e = self.expr()?;
                let end = self.expect(Tok::RParen)?;
                e.paren = true;
                e.span = span.to(end);
                return Ok(e);
            }
            Tok::LBrace => return self.init_list(),
            _ => return Err(self.syntax_error("an expression")),
        };
        Ok(Expr {
            kind,
            span,
            paren: false,
        })
    }

    fn init_list(&mut self) -> PResult<Expr> {
        let start = self.bump().span;
        let mut items = Vec::new();
        while self.peek() != &Tok::RBrace {
            if self.peek() == &Tok::Dot {
                self.bump();
                let (name, nsp) = self.ident("a field name")?;
                let v = self.named_value(&name, nsp)?;
                items.push(InitItem::Named(name, nsp, v));
            } else {
                items.push(InitItem::Positional(self.expr()?));
            }
            let missing = self.forgive && self.peek() == &Tok::Dot;
            if !self.eat(&Tok::Comma) && !missing {
                break;
            }
        }
        let end = self.expect(Tok::RBrace)?;
        Ok(Expr {
            kind: ExprKind::InitList(items),
            span: start.to(end),
            paren: false,
        })
    }
}

/// Whether a type is a slice, alone or under `?` or `!E`, or a function that
/// gives one.
fn slice_at_top(t: &TypeExpr) -> bool {
    match &t.kind {
        TypeKind::Slice(_) => true,
        TypeKind::Opt(x) | TypeKind::Res(x, _) => slice_at_top(x),
        TypeKind::Fn(f) => slice_at_top(&f.ret),
        _ => false,
    }
}

/// The names between the parentheses of an attribute, separated by commas,
/// each with its module if it has one (`sched.Tasks`). Empty for anything
/// else.
fn attr_names(toks: &[Token]) -> Vec<(String, Span)> {
    let mut names = Vec::new();
    for one in toks.split(|t| t.tok == Tok::Comma) {
        match one {
            [a] => match &a.tok {
                Tok::Ident(n) => names.push((n.clone(), a.span)),
                _ => return Vec::new(),
            },
            [m, dot, a] => match (&m.tok, &dot.tok, &a.tok) {
                (Tok::Ident(m1), Tok::Dot, Tok::Ident(n)) => {
                    names.push((format!("{m1}.{n}"), m.span.to(a.span)));
                }
                _ => return Vec::new(),
            },
            _ => return Vec::new(),
        }
    }
    names
}

/// The arguments of an attribute when they are numbers, as `16, 10`.
fn attr_numbers(toks: &[Token]) -> Vec<(u128, Span)> {
    let one = |t: &[Token]| match t {
        [Token {
            tok: Tok::Int(n),
            span,
        }] => Some((*n, *span)),
        _ => None,
    };
    let all: Option<Vec<_>> = toks.split(|t| t.tok == Tok::Comma).map(one).collect();
    all.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;
    use crate::span::FileId;

    fn errors(src: &str) -> Vec<&'static str> {
        let mut d = Diags::default();
        let toks = lex(FileId(0), src, &mut d);
        parse(toks, &mut d);
        d.list.iter().map(|x| x.code).collect()
    }

    #[test]
    fn attributes_go_on_a_function() {
        let src = "@trap(div)\n@test\nvoid t() {}\n@deprecated(\"old\", (1))\nvoid u() {}";
        let mut d = Diags::default();
        let prog = parse(lex(FileId(0), src, &mut d), &mut d);
        assert!(d.list.is_empty());
        let fns: Vec<&FnDecl> = prog
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Fn(f) => Some(f),
                _ => None,
            })
            .collect();
        let names: Vec<&str> = fns[0].attrs.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["trap", "test"]);
        assert!(!fns[0].attrs[1].has_args);
        assert_eq!(
            fns[0].attrs[0].arg.as_ref().map(|a| a.0.as_str()),
            Some("div")
        );
        assert!(fns[1].attrs[0].has_args && fns[1].attrs[0].arg.is_none());
    }

    #[test]
    fn an_attribute_on_anything_else_is_e0217() {
        assert_eq!(errors("@test\nenum E { A }"), ["E0217"]);
        // A struct's attributes are judged by the checker: the standard
        // library has `@sequence` (R9 of specs/015-generics-and-collections).
        assert!(errors("@test\nstruct S { u32 n; }").is_empty());
        assert_eq!(errors("@trap(div"), ["E0002"]);
    }

    #[test]
    fn const_at_the_top_starts_a_constant_or_a_function() {
        let src = "const u32 LAST = 10;\nconst u32[] first(const u32[] xs) from(xs) { return xs; }";
        let mut d = Diags::default();
        let prog = parse(lex(FileId(0), src, &mut d), &mut d);
        assert!(d.list.is_empty());
        assert!(matches!(prog.items[0], Item::Const(_)));
        let Item::Fn(f) = &prog.items[1] else {
            panic!("a function")
        };
        assert!(matches!(f.ret.kind, TypeKind::Const(_)));
        assert_eq!(errors("const u32 count() { return 0; }"), ["E0002"]);
    }

    #[test]
    fn a_length_with_a_module_starts_a_declaration() {
        assert!(errors("void main() { u8[lim.CAP] b = {}; }").is_empty());
        assert!(errors("void main() { u8[(lim.CAP + 1) * 2] b = {}; }").is_empty());
        // An element indexed by a constant stays an assignment.
        assert!(errors("void main() { b[lim.CAP] = 1; }").is_empty());
        assert!(errors("void main() { b[f(1)] = 1; }").is_empty());
    }

    #[test]
    fn bitwise_binds_tighter_than_comparison() {
        assert!(errors("void main() { bool b = a & 1 == 0; }").is_empty());
    }

    #[test]
    fn mixes_need_parentheses() {
        assert_eq!(errors("void main() { u32 m = 1 << b + 1; }"), ["E0004"]);
        assert_eq!(errors("void main() { u32 m = a & b | c; }"), ["E0004"]);
        assert_eq!(errors("void main() { bool x = a && b || c; }"), ["E0004"]);
        assert_eq!(errors("void main() { bool x = a < b == c; }"), ["E0004"]);
        assert!(errors("void main() { u32 m = (a & b) | (1 << (c + 1)); }").is_empty());
        assert!(errors("void main() { u32 m = a & b & c; }").is_empty());
    }

    #[test]
    fn bodies_need_braces() {
        assert_eq!(errors("void main() { if (true) return; }"), ["E0003"]);
    }

    #[test]
    fn assignment_is_not_an_expression() {
        assert_eq!(errors("void main() { if (x = 1) { return; } }"), ["E0002"]);
    }

    #[test]
    fn errors_in_separate_statements_are_all_reported() {
        assert_eq!(
            errors("void main() { i32 a = ; i32 b = 1 << c + 1; }"),
            ["E0002", "E0004"]
        );
    }

    #[test]
    fn types_with_a_range_and_contracts() {
        assert!(errors("type Percent = u8 in 0..101;").is_empty());
        assert!(errors("pub type Offset = i8 in -10..11;").is_empty());
        assert!(errors("u8 f(u8 a, u8 b) where a <= b, b < 100 { return a; }").is_empty());
        assert_eq!(errors("type Percent = u8 0..101;").first(), Some(&"E0002"));
        assert_eq!(
            errors("u8 f(u8 a) where { return a; }").first(),
            Some(&"E0002")
        );
    }

    #[test]
    fn from_after_the_parameters() {
        assert!(errors("str f(str a, str b) from(a) { return a; }").is_empty());
        assert!(errors("str f(str a, str b) from(a, b) { return a; }").is_empty());
        assert!(errors("str f(ref W it) from(it.rest) { return it.rest; }").is_empty());
        assert!(errors("void f(ref L l, str s) from(l: s) where 1 < 2 { }").is_empty());
        // `from` stays a name: a type may have a function called `from`.
        assert!(errors("void f() { u8? b = Baud.from(9600); }").is_empty());
        assert_eq!(
            errors("str f(str a) from() { return a; }").first(),
            Some(&"E0002")
        );
    }

    #[test]
    fn optionals_error_unions_and_switch() {
        assert!(errors("u8? f(str s) { return none; }").is_empty());
        assert!(errors("u8!Error f() { u8 v = try g(); return v; }").is_empty());
        assert!(
            errors("void f(Command c) { switch (c) { case Command.On: g(); default { } } }")
                .is_empty()
        );
        assert!(errors("void f() { defer g(); }").is_empty());
    }

    #[test]
    fn ok_and_err_need_a_pattern() {
        assert_eq!(errors("void f() { if (g() is err) { } }"), ["E0002"]);
        assert_eq!(
            errors("void f() { switch (g()) { case ok: h(); case err _: h(); } }"),
            ["E0002"]
        );
        assert!(errors("void f() { if (g() is err _) { } }").is_empty());
        assert!(errors("void f() { if (g() is ok value) { } }").is_empty());
    }
}
