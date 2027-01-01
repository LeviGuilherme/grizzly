//! What the compiler gives itself: `std.io`, `std.fs`, `std.mem`, bits, and formats.

use super::*;

/// The functions of `std.mem` the compiler gives the standard library.
pub(super) fn is_mem_builtin(name: &str) -> bool {
    matches!(
        name,
        "pad"
            | "pool_number"
            | "renew"
            | "discard"
            | "drop_each"
            | "clear_each"
            | "slide_down"
            | "slide_up"
            | "system_alloc"
            | "as_text"
            | "text_len"
            | "text_bad"
            | "next_rune"
            | "put_rune"
            | "copy"
            | "dot_i8"
            | "dot_i16"
            | "short_of"
            | "short_value"
            | "packed_get"
            | "packed_set"
            | "find"
            | "find_last"
            | "system_grow"
            | "system_free"
            | "program_file"
            | "at_address"
            | "pointer_read"
            | "text_there"
            | "pointer_write"
    ) || TaskFn::from_name(name).is_some()
}

/// What goes after the `:` in the braces of a format: `x`, `0Nx` or `c`.
pub(super) fn read_form(s: &str) -> Option<Form> {
    match s {
        "c" => Some(Form::Letter),
        "x" => Some(Form::Hex(1)),
        _ => {
            let digits = s.strip_prefix('0')?.strip_suffix('x')?;
            let plain = digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0');
            let n: u8 = digits.parse().ok().filter(|_| plain)?;
            (1..=64).contains(&n).then_some(Form::Hex(n))
        }
    }
}

pub(super) fn builtin_name(b: Builtin) -> &'static str {
    match b {
        Builtin::ReadLine => "io.read_line",
        Builtin::AskStr => "io.ask_str",
        Builtin::FsOpen => "fs.open",
        Builtin::FsCreate => "fs.create",
        Builtin::FsWrite => "fs.write",
        Builtin::FsReadLine => "fs.read_line",
        Builtin::FsRead => "read",
        Builtin::Hash => "hash",
        Builtin::MemPad => "mem.pad",
        Builtin::MemPoolNumber => "mem.pool_number",
        Builtin::MemAsText => "mem.as_text",
        Builtin::MemTextLen => "mem.text_len",
        Builtin::MemTextBad => "mem.text_bad",
        Builtin::MemNextRune => "mem.next_rune",
        Builtin::MemPutRune => "mem.put_rune",
        Builtin::MemCopy => "mem.copy",
        Builtin::MemFind => "mem.find",
        Builtin::MemFindLast => "mem.find_last",
        Builtin::PoolPlace | Builtin::PoolHeld => "[]",
        Builtin::RuneFrom => "rune.from",
        Builtin::RuneLen => "len",
        Builtin::LanesSum(_) => "sum",
        Builtin::MulAdd => "mul_add",
        Builtin::MemDot(_) => "mem.dot",
        Builtin::ShortOf => "mem.short_of",
        Builtin::ShortValue => "mem.short_value",
        Builtin::PackedGet => "mem.packed_get",
        Builtin::PackedSet(_) => "mem.packed_set",
        Builtin::MemRenew => "mem.renew",
        Builtin::MemDiscard => "mem.discard",
        Builtin::MemDropEach => "mem.drop_each",
        Builtin::MemSlideDown => "mem.slide_down",
        Builtin::MemSlideUp => "mem.slide_up",
        Builtin::MemClearEach => "mem.clear_each",
        Builtin::SysAlloc => "mem.system_alloc",
        Builtin::SysGrow => "mem.system_grow",
        Builtin::SysFree => "mem.system_free",
        Builtin::ProgramFile => "mem.program_file",
        Builtin::MemAt => "mem.at_address",
        Builtin::MemAddress(_) => "Ptr.to",
        Builtin::MemPointerRead => "mem.pointer_read",
        Builtin::MemTextThere => "mem.text_there",
        Builtin::Exported(_) => "@export",
        Builtin::MemPointerWrite => "mem.pointer_write",
        Builtin::MemPointerAs => "Ptr",
        Builtin::Task(_) => "mem.task",
    }
}

impl Checker<'_> {
    /// `value.hash()` where the language gives the `Hash` of the type, with
    /// no `hash` function of its own (Chapter 18).
    pub(super) fn builtin_hash(
        &mut self,
        v: &TExpr,
        name: &str,
        args: &[Expr],
        span: Span,
    ) -> Option<TExpr> {
        use crate::ifaces::{core_id, Core};
        if name != "hash"
            || !args.is_empty()
            || matches!(v.ty, Ty::Param(..) | Ty::Error)
            || self.sigs.method_of(&v.ty, "hash").is_some()
            || !self.sigs.implements(&v.ty, core_id(Core::Hash), &self.env)
        {
            return None;
        }
        if !self.hashed.contains(&v.ty) {
            self.hashed.push(v.ty.clone());
        }
        Some(texpr(
            TExprKind::Builtin(Builtin::Hash, vec![v.clone()]),
            Ty::Int(IntTy::U64),
            span,
        ))
    }

    /// `text.format("...")`: writes the format into the text, or gives
    /// `Error.Full` and leaves the text as it was. A text with an allocator
    /// grows instead, and gives `mem.Error.OutOfMemory` when it cannot.
    pub(super) fn format_into(&mut self, recv: TExpr, args: &[Expr], span: Span) -> TExpr {
        let Ty::Struct(s) = recv.ty else {
            unreachable!("a text is a struct")
        };
        let info = &self.sigs.structs[s.0];
        let grows = matches!(
            info.sequence.map(|(d, _)| &info.fields[d].ty),
            Some(Ty::Slice(..))
        );
        let module = match grows {
            true => self
                .mem_module()
                .expect("a text with an allocator imports std.mem"),
            false => info.module,
        };
        let Some(ItemRef::Enum(err)) = self.sigs.lookup(module, "Error") else {
            unreachable!("std.text and std.mem declare `Error`")
        };
        if !self.is_place(&recv) {
            self.diags.error(
                "E0201",
                recv.span,
                "`format` writes into a variable, or a field or element of one",
            );
            self.args_only(args);
            return error_expr(span);
        }
        if !self.writable(&recv, false) {
            self.args_only(args);
            return error_expr(span);
        }
        let print = self.print(false, args, span);
        if print.ty.is_error() {
            return print;
        }
        let ety = Ty::Enum(err);
        let full = texpr(TExprKind::EnumValue(err, 0, Vec::new()), ety.clone(), span);
        let res = Ty::Res(Box::new(Ty::Void), Box::new(ety));
        let fail = texpr(TExprKind::WrapErr(Box::new(full)), res.clone(), span);
        let (rt, rs) = (recv.ty.clone(), recv.span);
        let target = texpr(TExprKind::Borrow(Box::new(recv)), rt, rs);
        texpr(
            TExprKind::FormatInto(Box::new(target), Box::new(print), Box::new(fail)),
            res,
            span,
        )
    }

    /// The function of the library behind `value.name(...)`, on a text, a
    /// letter or a byte (Chapters 16 and 22). The loader brings its module in.
    pub(super) fn letters_fn(&self, ty: &Ty, name: &str) -> Option<usize> {
        use crate::modules::On;
        let on = match ty {
            Ty::Rune => On::Letter,
            Ty::Int(IntTy::U8) => On::Byte,
            t if self.textual(t) => On::Text,
            _ => return None,
        };
        let (module, _) = crate::modules::letters_fn(on, name)?;
        let key = format!("std.{module}");
        let m = self.sigs.modules.iter().position(|m| m.key == key)?;
        match self.sigs.lookup(m, name) {
            Some(ItemRef::Fn(f)) => Some(f),
            _ => None,
        }
    }

    /// A private function of `std.text`, which the loader brings in for the
    /// calls the language makes to it.
    pub(super) fn text_fn(&self, name: &str) -> Option<usize> {
        let m = self.sigs.modules.iter().position(|m| m.key == "std.text")?;
        match self.sigs.lookup(m, name) {
            Some(ItemRef::Fn(f)) => Some(f),
            _ => None,
        }
    }

    /// `str.from_utf8(bytes)` and `str.utf8_prefix(bytes)` (Chapter 6).
    pub(super) fn str_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        if matches!(name, "from_utf8" | "utf8_prefix") {
            if let Some(f) = self.text_fn(name) {
                return self.call_fn(f, None, args, span);
            }
        }
        self.diags
            .error("E0101", nspan, format!("`str` has no function `{name}`"));
        self.args_only(args);
        error_expr(span)
    }

    /// `T.parse(text)`, `T.parse_base(text, base)` and `bool.parse(text)`
    /// (Chapter 16): calls of the functions of `std.text`, which the loader
    /// brings in for them. `None` for a name the type does not have.
    pub(super) fn parse_call(
        &mut self,
        owner: &Ty,
        name: &str,
        nspan: Span,
        args: &[Expr],
        span: Span,
    ) -> Option<TExpr> {
        let base = name == "parse_base";
        if !matches!(name, "parse" | "parse_base")
            || base && !matches!(owner, Ty::Int(_) | Ty::Ranged(_))
        {
            return None;
        }
        // A type with a range parses its base type, then checks the range.
        let (num, range) = match owner {
            Ty::Ranged(r) => (Ty::Int(self.sigs.ranges[r.0].base), Some(*r)),
            other => (other.clone(), None),
        };
        let owner = &num;
        let m = self.sigs.modules.iter().position(|m| m.key == "std.text")?;
        let want = if base { 2 } else { 1 };
        if args.len() != want {
            self.diags.error(
                "E0205",
                span,
                format!(
                    "`{}.{name}` takes {want} value{}, but {} {} given",
                    self.tyname(owner),
                    if want == 1 { "" } else { "s" },
                    args.len(),
                    if args.len() == 1 { "was" } else { "were" }
                ),
            );
            self.args_only(args);
            return Some(error_expr(span));
        }
        let lit = |v: u128| Expr {
            kind: ExprKind::Int(v),
            span: nspan,
            paren: false,
        };
        let (fname, call_args) = match owner {
            Ty::Int(it) => {
                let b = if base { args[1].clone() } else { lit(10) };
                let f = if it.signed() {
                    "parse_signed"
                } else {
                    "parse_unsigned"
                };
                (f, vec![args[0].clone(), b, lit(u128::from(it.bits()))])
            }
            Ty::Float(_) => ("check_float", vec![args[0].clone()]),
            _ => ("parse_bool", vec![args[0].clone()]),
        };
        let Some(ItemRef::Fn(f)) = self.sigs.lookup(m, fname) else {
            return None;
        };
        let call = self.call_fn(f, None, &call_args, span);
        let Ty::Res(_, err) = call.ty.clone() else {
            return Some(call);
        };
        if let Some(r) = range {
            let Ty::Enum(e) = *err.clone() else {
                return Some(error_expr(span));
            };
            let v = self.sigs.enums[e.0].variant("Range")?;
            let out = texpr(TExprKind::EnumValue(e, v, Vec::new()), Ty::Enum(e), span);
            return Some(texpr(
                TExprKind::ParseRange(r, Box::new(call), Box::new(out)),
                Ty::Res(Box::new(Ty::Ranged(r)), err),
                span,
            ));
        }
        let ty = Ty::Res(Box::new(owner.clone()), err.clone());
        Some(match owner {
            Ty::Int(IntTy::U64 | IntTy::I64) | Ty::Bool => call,
            Ty::Int(_) => texpr(TExprKind::ParseNum(Box::new(call), None), ty, span),
            _ => {
                let Ty::Enum(e) = *err else {
                    return Some(error_expr(span));
                };
                let range = self.sigs.enums[e.0].variant("Range")?;
                let r = texpr(
                    TExprKind::EnumValue(e, range, Vec::new()),
                    Ty::Enum(e),
                    span,
                );
                texpr(
                    TExprKind::ParseNum(Box::new(call), Some(Box::new(r))),
                    ty,
                    span,
                )
            }
        })
    }

    /// `E0302`: a program that calls the functions of `mem.heap`, directly
    /// or through `mem.Allocator`. A block of the heap is given back with
    /// `free` and moved by `grow`, and a program could keep a copy of it or
    /// give back memory the heap never gave: only the collections of the
    /// library, which own their blocks, call them.
    pub(super) fn heap_call(&mut self, owner: &str, name: &str, span: Span) {
        if self.in_library() {
            return;
        }
        self.diags.push(
            Diagnostic::new(
                "E0302",
                span,
                format!("`{owner}.{name}` is private to module `std.mem`"),
            )
            .label("only the collections of the library call it")
            .help("give the allocator to `list.new`, `text.new` or `map.new`"),
        );
    }

    /// E0704 for the `drop` of a type: when a value ends is the compiler's to
    /// choose (Chapter 24).
    pub(super) fn refuse_drop(&mut self, f: usize, span: Span) -> bool {
        let info = &self.sigs.fns[f];
        let ends = match (&info.owner, info.iface) {
            (Some(Ty::Struct(s)), _) => self.sigs.structs[s.0].drops,
            (_, Some(i)) => self.sigs.ifaces[i].core == Some(crate::ifaces::Core::Drop),
            _ => false,
        };
        if !ends || info.name != "drop" {
            return false;
        }
        self.diags.push(
            Diagnostic::new("E0704", span, "`drop` is not called by the program")
                .label("runs by itself when the value ends")
                .help("to end a value before its block does, write `_ = take(value);`"),
        );
        true
    }

    /// The bit methods of an integer, the three that count bits included. Positions
    /// and values known at compile time are checked here (`E0401`, `E0214`);
    /// the others by the runtime (traps `bounds` and `convert`).
    pub(super) fn bit_method(
        &mut self,
        it: IntTy,
        recv: TExpr,
        method: &str,
        mspan: Span,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let op = BitOp::from_name(method)
            .filter(|op| it.bits() > 8 || !matches!(op, BitOp::ToBe | BitOp::ToLe));
        let Some(op) = op else {
            self.diags.push(
                Diagnostic::new(
                    "E0207",
                    mspan,
                    format!("`{}` has no method `{method}`", it.name()),
                )
                .help(
                    "integers have `bit`, `with_bit`, `field`, `with_field`, `rotl`, `rotr`, \
                     `trailing_zeros`, `leading_zeros` and `count_ones`, and `to_be` and `to_le` \
                     from 16 bits on",
                ),
            );
            self.args_only(args);
            return error_expr(span);
        };
        if args.len() != op.arity() {
            self.diags.error(
                "E0205",
                span,
                format!(
                    "`{}` takes {} argument{}: `{}{}`, found {}",
                    op.name(),
                    op.arity(),
                    if op.arity() == 1 { "" } else { "s" },
                    op.name(),
                    op.params(),
                    args.len()
                ),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let width = it.bits() as i128;
        let positions = match op {
            BitOp::Bit | BitOp::WithBit | BitOp::Rotl | BitOp::Rotr => 1,
            BitOp::Field | BitOp::WithField => 2,
            BitOp::TrailingZeros
            | BitOp::LeadingZeros
            | BitOp::CountOnes
            | BitOp::ToBe
            | BitOp::ToLe => 0,
        };
        let mut targs = Vec::new();
        let mut ok = true;
        for (i, a) in args.iter().enumerate() {
            let t = if i < positions {
                let t = self.expr(a, None);
                if !t.ty.is_error() && !matches!(t.ty, Ty::Int(_)) {
                    self.diags.error(
                        "E0202",
                        a.span,
                        format!(
                            "a bit position must be an integer, found `{}`",
                            self.tyname(&t.ty)
                        ),
                    );
                    ok = false;
                }
                t
            } else if op == BitOp::WithBit {
                let t = self.expr(a, Some(&Ty::Bool));
                self.coerce(t, &Ty::Bool, a.span)
            } else {
                let t = self.expr(a, Some(&Ty::Int(it)));
                self.coerce(t, &Ty::Int(it), a.span)
            };
            ok &= !t.ty.is_error();
            targs.push(t);
        }
        if !ok || recv.ty.is_error() {
            return error_expr(span);
        }
        let out_of_range = |what: &str, v: i128| {
            Diagnostic::new(
                "E0401",
                span,
                format!("{what} {v} is out of range for `{}`", it.name()),
            )
        };
        let cv = |k: usize| targs[k].cval;
        match op {
            BitOp::Rotl
            | BitOp::Rotr
            | BitOp::TrailingZeros
            | BitOp::LeadingZeros
            | BitOp::CountOnes
            | BitOp::ToBe
            | BitOp::ToLe => {}
            BitOp::Bit | BitOp::WithBit => {
                if let Some(p) = cv(0) {
                    if p < 0 || p >= width {
                        self.diags.push(out_of_range("bit", p).label(format!(
                            "`{}` has bits 0 to {}",
                            it.name(),
                            width - 1
                        )));
                        return error_expr(span);
                    }
                }
            }
            BitOp::Field | BitOp::WithField => {
                let (s, w) = (cv(0), cv(1));
                let label = format!("`{}` has bits 0 to {}", it.name(), width - 1);
                if let Some(s) = s.filter(|&s| s < 0 || s >= width) {
                    self.diags.push(out_of_range("start bit", s).label(label));
                    return error_expr(span);
                }
                if let Some(w) = w.filter(|&w| w < 1 || w > width) {
                    self.diags
                        .push(out_of_range("field width", w).label("a field has 1 bit or more"));
                    return error_expr(span);
                }
                if let (Some(s), Some(w)) = (s, w) {
                    if s + w > width {
                        self.diags.push(
                            Diagnostic::new(
                                "E0401",
                                span,
                                format!(
                                    "a field of {w} bits from bit {s} goes past bit {} of `{}`",
                                    width - 1,
                                    it.name()
                                ),
                            )
                            .label(label),
                        );
                        return error_expr(span);
                    }
                }
                if op == BitOp::WithField {
                    if let (Some(w), Some(v)) = (w, cv(2)) {
                        let max = (1i128 << w) - 1;
                        if v < 0 || v > max {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0214",
                                    args[2].span,
                                    format!("{v} does not fit in a field of {w} bits"),
                                )
                                .label(format!("a field of {w} bits holds 0 to {max}")),
                            );
                            return error_expr(span);
                        }
                    }
                }
            }
        }
        let ty = match op {
            BitOp::Bit => Ty::Bool,
            BitOp::TrailingZeros | BitOp::LeadingZeros | BitOp::CountOnes => Ty::Int(IntTy::U32),
            _ => Ty::Int(it),
        };
        texpr(TExprKind::BitMethod(op, Box::new(recv), targs), ty, span)
    }

    pub(super) fn io_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        if name == "print" || name == "println" {
            return self.print(name == "println", args, span);
        }
        if let Some(it) = name.strip_prefix("ask_").and_then(IntTy::from_name) {
            let prompt = match args {
                [Expr {
                    kind: ExprKind::Str(s),
                    ..
                }] => s.clone(),
                _ => {
                    self.diags.error(
                        "E0205",
                        span,
                        format!("`io.{name}` takes one text literal, the question"),
                    );
                    return error_expr(span);
                }
            };
            return texpr(TExprKind::Ask(it, prompt), Ty::Int(it), span);
        }
        let u8s = || Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Mut);
        let (b, params) = match name {
            "read_line" => (
                Builtin::ReadLine,
                vec![param("buffer", u8s(), ParamMode::Ref)],
            ),
            "ask_str" => (
                Builtin::AskStr,
                vec![
                    param("prompt", Ty::str(), ParamMode::Value),
                    param("buffer", u8s(), ParamMode::Ref),
                ],
            ),
            _ => {
                self.diags.error(
                    "E0101",
                    nspan,
                    format!("module `io` has no function `{name}`"),
                );
                self.args_only(args);
                return error_expr(span);
            }
        };
        self.builtin(b, &format!("io.{name}"), &params, Ty::str(), args, span)
    }

    /// `fs.open`, `fs.create`, `fs.write` and `fs.read_line` (FR-023).
    pub(super) fn fs_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        let u8s = || Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Mut);
        // Opening and reading report an `fs.Error` (ADR-0015).
        let res = |t: Ty| Ty::Res(Box::new(t), Box::new(Ty::Enum(crate::sigs::FS_ERROR)));
        let (b, params, ret) = match name {
            "open" => (
                Builtin::FsOpen,
                vec![param("path", Ty::str(), ParamMode::Value)],
                res(Ty::File),
            ),
            "create" => (
                Builtin::FsCreate,
                vec![param("path", Ty::str(), ParamMode::Value)],
                res(Ty::File),
            ),
            "write" => (
                Builtin::FsWrite,
                vec![
                    param("file", Ty::File, ParamMode::Ref),
                    param("text", Ty::str(), ParamMode::Value),
                ],
                Ty::Void,
            ),
            "read_line" => (
                Builtin::FsReadLine,
                vec![
                    param("file", Ty::File, ParamMode::Ref),
                    param("buffer", u8s(), ParamMode::Ref),
                ],
                res(Ty::str()),
            ),
            _ => {
                self.diags.error(
                    "E0101",
                    nspan,
                    format!("module `fs` has no function `{name}`"),
                );
                self.args_only(args);
                return error_expr(span);
            }
        };
        self.builtin(b, &format!("fs.{name}"), &params, ret, args, span)
    }

    /// `file.read(&block)`: the next bytes of the file, up to the size of the
    /// block, and how many they are (Chapter 21).
    pub(super) fn read_block(&mut self, file: &Expr, args: &[Expr], at: Span, span: Span) -> TExpr {
        if args.len() != 1 {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    at,
                    format!("`read` takes 1 value, but {} were given", args.len()),
                )
                .label("the block that receives the bytes, as in `file.read(&block)`"),
            );
            self.args_only(args);
            return error_expr(span);
        }
        let file = Expr {
            kind: ExprKind::Borrow(Box::new(file.clone())),
            span: file.span,
            paren: false,
        };
        let bytes = Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Mut);
        let params = [
            param("file", Ty::File, ParamMode::Ref),
            param("block", bytes, ParamMode::Ref),
        ];
        let error = Box::new(Ty::Enum(crate::sigs::FS_ERROR));
        let ret = Ty::Res(Box::new(Ty::Int(IntTy::Usize)), error);
        let all = [file, args[0].clone()];
        self.builtin(Builtin::FsRead, "read", &params, ret, &all, span)
    }

    /// The module `std.mem`, when the program loads it.
    pub(super) fn mem_module(&self) -> Option<usize> {
        self.sigs.modules.iter().position(|m| m.key == "std.mem")
    }

    /// The raw memory of `std.mem` (R9, R11), for the standard library only:
    /// `pad`, `renew`, `discard`, `system_alloc`, `system_grow` and
    /// `system_free`.
    pub(super) fn mem_call(&mut self, name: &str, nspan: Span, args: &[Expr], span: Span) -> TExpr {
        if let Some(f) = TaskFn::from_name(name) {
            return self.task_call(f, name, args, span);
        }
        let usize_ty = Ty::Int(IntTy::Usize);
        let u8s = || Ty::Slice(Box::new(Ty::Int(IntTy::U8)), View::Mut);
        let m = self.mem_module().expect("a call into `std.mem`");
        let error = match self.sigs.lookup(m, "Error") {
            Some(ItemRef::Enum(e)) => Ty::Enum(e),
            _ => unreachable!("std.mem declares `Error`"),
        };
        let alloc_iface = match self.sigs.lookup(m, "Allocator") {
            Some(ItemRef::Iface(i)) => i,
            _ => unreachable!("std.mem declares `Allocator`"),
        };
        let (b, params, ret) = match name {
            "pad" => (
                Builtin::MemPad,
                vec![
                    param("bytes", Ty::bytes(), ParamMode::Value),
                    param("align", usize_ty.clone(), ParamMode::Value),
                ],
                usize_ty,
            ),
            "pool_number" => (Builtin::MemPoolNumber, Vec::new(), Ty::Int(IntTy::U64)),
            "as_text" => (
                Builtin::MemAsText,
                vec![param("bytes", Ty::bytes(), ParamMode::Value)],
                Ty::str(),
            ),
            "text_len" | "text_bad" => (
                if name == "text_len" {
                    Builtin::MemTextLen
                } else {
                    Builtin::MemTextBad
                },
                vec![param("bytes", Ty::bytes(), ParamMode::Value)],
                usize_ty,
            ),
            "next_rune" => (
                Builtin::MemNextRune,
                vec![
                    param("text", Ty::str(), ParamMode::Value),
                    param("at", usize_ty, ParamMode::Ref),
                ],
                Ty::Rune,
            ),
            "put_rune" => (
                Builtin::MemPutRune,
                vec![
                    param("bytes", u8s(), ParamMode::Ref),
                    param("letter", Ty::Rune, ParamMode::Value),
                ],
                Ty::Void,
            ),
            "copy" => (
                Builtin::MemCopy,
                vec![
                    param("to", u8s(), ParamMode::Ref),
                    param("from", Ty::bytes(), ParamMode::Value),
                ],
                Ty::Void,
            ),
            "dot_i8" | "dot_i16" => {
                let it = if name == "dot_i8" {
                    IntTy::I8
                } else {
                    IntTy::I16
                };
                let s = || Ty::Slice(Box::new(Ty::Int(it)), View::Const);
                (
                    Builtin::MemDot(it),
                    vec![
                        param("a", s(), ParamMode::Value),
                        param("b", s(), ParamMode::Value),
                    ],
                    Ty::Int(IntTy::I64),
                )
            }
            "short_of" => {
                let ret = self.want.clone().unwrap_or(Ty::Error);
                let params = [param("x", Ty::Float(FloatTy::F32), ParamMode::Value)];
                return self.builtin(Builtin::ShortOf, "mem.short_of", &params, ret, args, span);
            }
            "short_value" => {
                let ty = args.first().map(|a| self.expr(a, None).ty);
                let params = [param("x", ty.unwrap_or(Ty::Error), ParamMode::Value)];
                let ret = Ty::Float(FloatTy::F32);
                let (b, name) = (Builtin::ShortValue, "mem.short_value");
                return self.builtin(b, name, &params, ret, args, span);
            }
            "packed_get" => {
                // The `T` of the `Packed<T, N>` whose function this is: the
                // type that is wanted would be the one under the range.
                let ret = self.owner.as_ref().and_then(|t| self.sigs.first_arg(t));
                let ret = ret.unwrap_or(Ty::Error);
                let params = [
                    param("bytes", Ty::bytes(), ParamMode::Value),
                    param("i", usize_ty, ParamMode::Value),
                ];
                let (b, name) = (Builtin::PackedGet, "mem.packed_get");
                return self.builtin(b, name, &params, ret, args, span);
            }
            "packed_set" => {
                let ty = self.owner.as_ref().and_then(|t| self.sigs.first_arg(t));
                let bits = ty.as_ref().and_then(|t| self.sigs.packed_bits(t));
                let params = [
                    param("bytes", u8s(), ParamMode::Ref),
                    param("i", usize_ty, ParamMode::Value),
                    param("value", ty.unwrap_or(Ty::Error), ParamMode::Value),
                ];
                let (b, name) = (
                    Builtin::PackedSet(bits.map_or(8, |b| b.0)),
                    "mem.packed_set",
                );
                return self.builtin(b, name, &params, Ty::Void, args, span);
            }
            "find" | "find_last" => (
                if name == "find" {
                    Builtin::MemFind
                } else {
                    Builtin::MemFindLast
                },
                vec![
                    param("text", Ty::str(), ParamMode::Value),
                    param("what", Ty::str(), ParamMode::Value),
                ],
                usize_ty,
            ),
            "system_alloc" => (
                Builtin::SysAlloc,
                vec![
                    param("size", usize_ty.clone(), ParamMode::Value),
                    param("align", usize_ty.clone(), ParamMode::Value),
                ],
                Ty::Opt(Box::new(u8s())),
            ),
            "system_grow" => (
                Builtin::SysGrow,
                vec![
                    param("block", u8s(), ParamMode::Value),
                    param("size", usize_ty.clone(), ParamMode::Value),
                    param("align", usize_ty.clone(), ParamMode::Value),
                ],
                Ty::Opt(Box::new(u8s())),
            ),
            "system_free" => (
                Builtin::SysFree,
                vec![param("block", u8s(), ParamMode::Value)],
                Ty::Void,
            ),
            "program_file" => (
                Builtin::ProgramFile,
                Vec::new(),
                Ty::Res(
                    Box::new(Ty::str()),
                    Box::new(Ty::Enum(crate::sigs::FS_ERROR)),
                ),
            ),
            "text_there" => (
                Builtin::MemTextThere,
                vec![param("address", usize_ty.clone(), ParamMode::Value)],
                u8s(),
            ),
            "at_address" => {
                let to = self.want.clone().unwrap_or(Ty::Error);
                let params = [param("address", usize_ty, ParamMode::Value)];
                let ret = Ty::Ref(Box::new(to.clone()), true);
                let at = self.builtin(Builtin::MemAt, "mem.at_address", &params, ret, args, span);
                return texpr(TExprKind::Deref(Box::new(at)), to, span);
            }
            "pointer_read" => {
                let ret = self.want.clone().unwrap_or(Ty::Error);
                let params = [param("address", usize_ty, ParamMode::Value)];
                let (b, name) = (Builtin::MemPointerRead, "mem.pointer_read");
                return self.builtin(b, name, &params, ret, args, span);
            }
            "pointer_write" => {
                // The library gives the value of a parameter.
                let ty = args.get(1).map(|a| self.expr(a, None).ty);
                let params = [
                    param("address", usize_ty, ParamMode::Value),
                    param("value", ty.unwrap_or(Ty::Error), ParamMode::Value),
                ];
                let (b, name) = (Builtin::MemPointerWrite, "mem.pointer_write");
                return self.builtin(b, name, &params, Ty::Void, args, span);
            }
            "drop_each" | "clear_each" | "slide_down" | "slide_up" => {
                let b = match args {
                    [a] => self.expr(a, None),
                    _ => {
                        self.diags
                            .error("E0201", nspan, format!("`mem.{name}` takes 1 argument"));
                        self.args_only(args);
                        return error_expr(span);
                    }
                };
                if b.ty.is_error() {
                    return error_expr(span);
                }
                if !matches!(b.ty, Ty::Slice(_, View::Mut)) {
                    self.diags
                        .error("E0201", span, format!("`mem.{name}` takes a `T[]`"));
                    return error_expr(span);
                }
                let which = match name {
                    "drop_each" => Builtin::MemDropEach,
                    "slide_down" => Builtin::MemSlideDown,
                    "clear_each" => Builtin::MemClearEach,
                    _ => Builtin::MemSlideUp,
                };
                return texpr(TExprKind::Builtin(which, vec![b]), Ty::Void, span);
            }
            _ => {
                // `renew` and `discard` take a block of any element type.
                let want = if name == "renew" { 3 } else { 2 };
                if args.len() != want {
                    self.diags.error(
                        "E0201",
                        nspan,
                        format!("`mem.{name}` takes {want} arguments"),
                    );
                    self.args_only(args);
                    return error_expr(span);
                }
                let alloc = self.expr(&args[0], None);
                let alloc = match alloc.ty {
                    Ty::Dyn(..) | Ty::Error => alloc,
                    _ => self.as_dyn(alloc, alloc_iface, false, args[0].span),
                };
                let block = self.expr(&args[1], None);
                let mut targs = vec![alloc, block];
                if name == "renew" {
                    let c = self.expr(&args[2], Some(&usize_ty));
                    targs.push(self.coerce(c, &usize_ty, args[2].span));
                }
                if targs.iter().any(|t| t.ty.is_error()) {
                    return error_expr(span);
                }
                if !matches!(targs[0].ty, Ty::Dyn(i, _) if i == alloc_iface)
                    || !matches!(targs[1].ty, Ty::Slice(_, View::Mut))
                {
                    self.diags.error(
                        "E0201",
                        span,
                        format!("`mem.{name}` takes a `const ref dyn Allocator` and a `T[]`"),
                    );
                    return error_expr(span);
                }
                return if name == "renew" {
                    let ret = Ty::Res(Box::new(targs[1].ty.clone()), Box::new(error));
                    texpr(TExprKind::Builtin(Builtin::MemRenew, targs), ret, span)
                } else {
                    texpr(
                        TExprKind::Builtin(Builtin::MemDiscard, targs),
                        Ty::Void,
                        span,
                    )
                };
            }
        };
        self.builtin(b, &format!("mem.{name}"), &params, ret, args, span)
    }

    pub(super) fn builtin(
        &mut self,
        b: Builtin,
        name: &str,
        params: &[ParamInfo],
        ret: Ty,
        args: &[Expr],
        span: Span,
    ) -> TExpr {
        let short = name.rsplit('.').next().unwrap_or(name).to_string();
        match self.call_args(&short, params, None, args, span) {
            Some(targs) => texpr(TExprKind::Builtin(b, targs), ret, span),
            None => error_expr(span),
        }
    }

    pub(super) fn print(&mut self, newline: bool, args: &[Expr], span: Span) -> TExpr {
        let Some(Expr {
            kind: ExprKind::Str(fmt),
            span: fspan,
            ..
        }) = args.first()
        else {
            self.diags.error(
                "E0205",
                span,
                "the first argument of `io.print` is a text literal, the format",
            );
            self.args_only(args);
            return error_expr(span);
        };
        let fspan = *fspan;
        let mut positional: Vec<TExpr> = args[1..]
            .iter()
            .map(|a| self.expr(a, None))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let mut parts = Vec::new();
        let mut text = Vec::new();
        let mut i = 0;
        let mut holes = 0;
        let mut bad = false;
        while i < fmt.len() {
            let c = fmt[i];
            if c == b'{' && fmt.get(i + 1) == Some(&b'{') {
                text.push(b'{');
                i += 2;
                continue;
            }
            if c == b'}' && fmt.get(i + 1) == Some(&b'}') {
                text.push(b'}');
                i += 2;
                continue;
            }
            if c == b'{' {
                let close = fmt[i..]
                    .iter()
                    .position(|&x| x == b'}')
                    .or_else(|| cursor_end(&fmt[i..]));
                let Some(close) = close else {
                    self.diags
                        .error("E0002", fspan, "a `{` in the format is not closed");
                    bad = true;
                    break;
                };
                let inside = String::from_utf8_lossy(&fmt[i + 1..i + close]).to_string();
                let hole = match self.in_literal(fspan, fmt.len(), i) {
                    Some(lo) => Span::new(fspan.file, lo, lo + close + 1),
                    None => fspan,
                };
                // `{b:02x}`: how the value is written comes after the `:`.
                let (inside, form) = match inside.split_once(':') {
                    Some((name, form)) => match read_form(form) {
                        Some(f) => (name.to_string(), f),
                        None => {
                            self.diags.push(
                                Diagnostic::new(
                                    "E0205",
                                    hole,
                                    format!("`{form}` is not a format"),
                                )
                                .label("after the `:` in the braces")
                                .help(
                                    "the formats are `x`, hexadecimal; `02x`, with at least so many digits, from 1 to 64; and `c`, a letter",
                                ),
                            );
                            (name.to_string(), Form::Plain)
                        }
                    },
                    None => (inside, Form::Plain),
                };
                i += close + 1;
                let mut literal = false;
                let v = if inside.is_empty() {
                    holes += 1;
                    let given = args.get(holes).map(|a| &a.kind);
                    literal = matches!(given, Some(ExprKind::Str(_)));
                    match positional.pop() {
                        Some(v) => v,
                        None => {
                            bad = true;
                            continue;
                        }
                    }
                } else {
                    self.format_path(&inside, hole, fspan)
                };
                // A text that the compiler gives, as `{T.name}`, is a part of
                // the format.
                if let (TExprKind::Str(s), false, Form::Plain) = (&v.kind, literal, form) {
                    text.extend(s);
                    continue;
                }
                if !text.is_empty() {
                    parts.push(FmtPart::Text(std::mem::take(&mut text)));
                }
                parts.push(FmtPart::Value(v, form));
                continue;
            }
            text.push(c);
            i += 1;
        }
        if !text.is_empty() {
            parts.push(FmtPart::Text(text));
        }
        if bad || !positional.is_empty() {
            let given = args.len() - 1;
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    span,
                    format!(
                        "the format has {holes} `{{}}`, but {given} value{} {} given",
                        if given == 1 { "" } else { "s" },
                        if given == 1 { "was" } else { "were" }
                    ),
                )
                .label("each `{}` takes the next value"),
            );
            return error_expr(span);
        }
        // A value of a type with a range is written as its base type.
        let parts: Vec<FmtPart> = parts
            .into_iter()
            .map(|p| match p {
                FmtPart::Value(v, _) if v.ty == Ty::Void => {
                    self.diags
                        .error("E0201", v.span, "this expression has no value to write");
                    FmtPart::Value(error_expr(v.span), Form::Plain)
                }
                FmtPart::Value(v, f) => FmtPart::Value(self.decay(v), f),
                other => other,
            })
            .collect();
        // A value whose type is a `Show` is written by its own `show`.
        let parts: Vec<FmtPart> = parts
            .into_iter()
            .map(|p| match p {
                FmtPart::Value(v, Form::Plain) => FmtPart::Value(self.show_call(v), Form::Plain),
                other => other,
            })
            .collect();
        for p in &parts {
            if let FmtPart::Value(v, form) = p {
                if *form != Form::Plain && !matches!(v.ty, Ty::Opt(_) | Ty::Res(..)) {
                    self.takes_form(v, *form);
                    continue;
                }
                // The call of a `show`.
                if v.ty == Ty::Void {
                    continue;
                }
                if matches!(v.ty, Ty::Opt(_) | Ty::Res(..)) {
                    self.maybe_none(v);
                    continue;
                }
                if !(v.ty.is_numeric()
                    || matches!(v.ty, Ty::Bool | Ty::Rune)
                    || v.ty == Ty::str()
                    || (matches!(v.ty, Ty::Enum(_)) && self.printable(&v.ty))
                    || v.ty.is_error())
                {
                    self.diags.error(
                        "E0201",
                        v.span,
                        format!("a value of type `{}` cannot be written", self.tyname(&v.ty)),
                    );
                }
            }
        }
        texpr(TExprKind::Print { newline, parts }, Ty::Void, span)
    }

    /// Whether the type of a value has the format: hexadecimal for a number
    /// that is never negative and for a letter, `c` for a byte and a letter.
    pub(super) fn takes_form(&mut self, v: &TExpr, form: Form) {
        let ok = match (form, &v.ty) {
            (_, Ty::Rune | Ty::Error) | (Form::Letter, Ty::Int(IntTy::U8)) => true,
            (Form::Hex(_), Ty::Int(it)) => !it.signed(),
            _ => false,
        };
        if ok {
            return;
        }
        let shown = self.tyname(&v.ty);
        let (what, takes) = match form {
            Form::Letter => ("c", "a `u8` and a `rune`"),
            _ => ("x", "an unsigned integer and a `rune`"),
        };
        let mut d = Diagnostic::new(
            "E0205",
            v.span,
            format!("the format `{what}` does not write a value of type `{shown}`"),
        )
        .label(format!("`{what}` writes {takes}"));
        if let (Form::Hex(_), Ty::Int(it)) = (form, &v.ty) {
            let to = it.name().replace('i', "u");
            d = d.help(format!("convert it first, as in `{to}(...)`"));
        }
        self.diags.push(d);
    }

    /// A call to `show` for a value of a type that is a `Show` by its own
    /// declaration, an `extend` or a bound; any other value is kept.
    pub(super) fn show_call(&mut self, v: TExpr) -> TExpr {
        use crate::ifaces::{core_id, Core};
        let show = core_id(Core::Show);
        if v.ty == Ty::Dyn(show, false) || v.ty == Ty::Dyn(show, true) {
            let span = v.span;
            let writer = Ty::Struct(crate::sigs::WRITER);
            let out = texpr(TExprKind::Zero, writer.clone(), span);
            let args = vec![texpr(TExprKind::Borrow(Box::new(out)), writer, span)];
            return texpr(
                TExprKind::DynCall(show, 0, Box::new(v), args),
                Ty::Void,
                span,
            );
        }
        let own = match &v.ty {
            Ty::Param(..) => true,
            Ty::Struct(s) => self.sigs.structs[s.0]
                .ifaces
                .iter()
                .any(|d| d.iface == show),
            _ => false,
        } || self
            .sigs
            .extends
            .iter()
            .any(|x| x.ty == v.ty && x.iface == show);
        if !own || !self.sigs.implements(&v.ty, show, &self.env) {
            return v;
        }
        let Some(f) = self.sigs.method_of(&v.ty, "show") else {
            return v;
        };
        let span = v.span;
        let writer = Ty::Struct(crate::sigs::WRITER);
        let out = texpr(TExprKind::Zero, writer.clone(), span);
        let args = vec![
            texpr(TExprKind::Borrow(Box::new(v.clone())), v.ty.clone(), span),
            texpr(TExprKind::Borrow(Box::new(out)), writer, span),
        ];
        texpr(TExprKind::Call(f, args), Ty::Void, span)
    }

    /// `{name}` or `{name.field.field}` inside a format (FR-073). `hole` covers the
    /// braces when the position is known, and is the whole format otherwise.
    pub(super) fn format_path(&mut self, inside: &str, hole: Span, fspan: Span) -> TExpr {
        let path = inside.trim();
        let exact = hole != fspan;
        let lead = inside.len() - inside.trim_start().len();
        // The span of the text from `from` to `to` inside the path.
        let at = |from: usize, to: usize| {
            if exact {
                let lo = hole.lo as usize + 1 + lead;
                Span::new(hole.file, lo + from, lo + to)
            } else {
                hole
            }
        };
        let is_path = !path.is_empty()
            && path.split('.').all(|seg| {
                seg.chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                    && seg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
        if !is_path {
            self.diags.push(
                Diagnostic::new(
                    "E0205",
                    hole,
                    format!("`{{{path}}}` is not a variable or a field"),
                )
                .label("only the name of a variable or of a field goes inside the braces")
                .help(format!(
                    "write `{{}}` and pass the value after the format: `io.println(\"{{}}\", {path})`"
                )),
            );
            return error_expr(hole);
        }
        if let Some(before) = path
            .strip_suffix(crate::names::CURSOR)
            .filter(|_| crate::names::has_cursor())
        {
            let place = match before.strip_suffix('.') {
                Some(base) => {
                    let part = self.find_local(base).map(|id| &self.locals[id].part);
                    if let Some(Some(p)) = part {
                        return self.at_cursor(Place::Part(p.variant), hole);
                    }
                    let name = Expr {
                        kind: ExprKind::Name(base.into()),
                        span: hole,
                        paren: false,
                    };
                    if let Some(ty) = self.type_named(&name).filter(|t| !t.is_error()) {
                        return self.at_cursor(Place::Type(ty), hole);
                    }
                    let b = self.format_path(base, hole, hole);
                    if b.ty.is_error() {
                        return b;
                    }
                    Place::FormatField(b.ty)
                }
                None => Place::FormatName(self.visible()),
            };
            return self.at_cursor(place, hole);
        }
        let mut segs = path.split('.').peekable();
        let first = segs.next().unwrap_or("");
        let mut end = first.len();
        // `{T.name}` and `{field.name}`.
        let of_type = segs.peek().and_then(|seg| {
            let base = Expr {
                kind: ExprKind::Name(first.into()),
                span: at(0, end),
                paren: false,
            };
            let own = at(end + 1, end + 1 + seg.len());
            self.of_type(&base, seg, own, at(0, end + 1 + seg.len()))
        });
        if of_type.is_some() {
            end += 1 + segs.next().map_or(0, str::len);
        }
        let mut cur = match self.find_local(first) {
            _ if of_type.is_some() => of_type.unwrap_or_else(|| error_expr(hole)),
            Some(id) if self.locals[id].part.is_some() => {
                let part = self.locals[id].part.clone();
                return part.map_or_else(
                    || error_expr(hole),
                    |p| self.part_alone(first, &p, at(0, end)),
                );
            }
            Some(id) if exact => self.local_value(id, at(0, end)),
            Some(id) => {
                let t = self.local_value(id, at(0, end));
                texpr(t.kind, t.ty, t.span)
            }
            None => match self.sigs.lookup(self.module, first) {
                Some(ItemRef::Const(c)) => {
                    if exact {
                        crate::names::record(at(0, end), crate::names::Def::Const(c));
                    }
                    self.const_value(c, at(0, end))
                }
                _ => {
                    self.diags.push(
                        Diagnostic::new(
                            "E0101",
                            at(0, end),
                            format!("cannot find `{first}` in this scope"),
                        )
                        .label("no variable or constant has this name"),
                    );
                    return error_expr(hole);
                }
            },
        };
        for seg in segs {
            let sspan = at(end + 1, end + 1 + seg.len());
            end += 1 + seg.len();
            let Ty::Struct(sid) = cur.ty.clone() else {
                self.diags.error(
                    "E0207",
                    sspan,
                    format!("`{}` has no field `{seg}`", self.tyname(&cur.ty)),
                );
                return error_expr(hole);
            };
            let info = &self.sigs.structs[sid.0];
            let Some(idx) = info.fields.iter().position(|f| f.name == seg) else {
                let d = info.no_field(seg, sspan);
                self.diags.push(d);
                return error_expr(hole);
            };
            if exact {
                crate::names::record(sspan, crate::names::Def::Field(sid, idx));
            }
            if info.module != self.module && !info.fields[idx].is_pub {
                self.diags.error(
                    "E0303",
                    sspan,
                    format!("field `{seg}` of `{}` is private", info.name),
                );
            }
            let ty = info.fields[idx].ty.clone();
            cur = texpr(TExprKind::Field(Box::new(cur), idx), ty, at(0, end));
        }
        cur
    }
}
