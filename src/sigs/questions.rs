//! What the later phases ask the table.

use super::*;

impl ItemRef {
    /// What a name of the item refers to.
    pub fn def(self) -> crate::names::Def {
        use crate::names::Def;
        match self {
            ItemRef::Fn(f) => Def::Fn(f),
            ItemRef::Struct(s) => Def::Struct(s),
            ItemRef::Enum(e) => Def::Enum(e),
            ItemRef::Const(c) => Def::Const(c),
            ItemRef::Range(r) => Def::Range(r),
            ItemRef::Template(t) => Def::Template(t),
            ItemRef::Iface(i) => Def::Iface(i),
        }
    }
}

impl Sigs {
    pub fn lookup(&self, module: usize, name: &str) -> Option<ItemRef> {
        let m = &self.modules[module];
        m.items.get(name).copied().or_else(|| {
            // `import sched: Tasks;` brings `Tasks.Id` and `Tasks.Error` too.
            let first = plain_name(name).split('.').next()?;
            match m.named.get(first) {
                Some(other) => self.own_item(*other, name),
                None => self.own_item(module, name),
            }
        })
    }

    /// The item of a module, also by another name that it gives to one of a
    /// module that it imports: `pub type Point = c_types.Point;`.
    pub(super) fn own_item(&self, module: usize, name: &str) -> Option<ItemRef> {
        let m = self.modules.get(module)?;
        m.items.get(name).copied().or_else(|| {
            let ast::TypeKind::Named(Some(from), of) = &m.aliases.get(name)?.ty.kind else {
                return None;
            };
            match m.imports.get(from)? {
                Target::Module(o) => self.modules.get(*o)?.items.get(of).copied(),
                _ => None,
            }
        })
    }

    /// The type that a module, or one that it brings by name, calls `name`,
    /// and the module that writes it.
    pub fn alias(&self, module: usize, name: &str) -> Option<(usize, &ast::TypeExpr)> {
        let own = |m: usize| Some((m, &self.modules.get(m)?.aliases.get(name)?.ty));
        own(module).or_else(|| own(*self.modules[module].named.get(name)?))
    }

    /// `c.int(x)`, `c.int.max` and `c.int.wrap(x)` as they are for the type of
    /// the language that `c.int` is another name of.
    pub fn plain(&self, module: usize, e: &ast::Expr) -> Option<ast::Expr> {
        let named = |e: &ast::Expr| -> Option<ast::Expr> {
            let (at, name) = match &e.kind {
                ExprKind::Name(n) => (module, n),
                ExprKind::Field(m, n, _) => {
                    let ExprKind::Name(m) = &m.kind else {
                        return None;
                    };
                    match self.modules[module].imports.get(m)? {
                        Target::Module(at) => (*at, n),
                        _ => return None,
                    }
                }
                _ => return None,
            };
            let (mut at, mut te) = self.alias(at, name)?;
            let word = match &e.kind {
                ExprKind::Field(_, _, s) => *s,
                _ => e.span,
            };
            crate::names::record(word, crate::names::Def::Alias(at, name.clone()));
            loop {
                let (m, n) = match &te.kind {
                    TypeKind::Named(None, n) if Ty::from_primitive(n).is_some() => {
                        return Some(ast::Expr {
                            kind: ExprKind::Name(n.clone()),
                            ..e.clone()
                        });
                    }
                    TypeKind::Named(None, n) => (at, n),
                    TypeKind::Named(Some(m), n) => match self.modules[at].imports.get(m)? {
                        Target::Module(m) => (*m, n),
                        _ => return None,
                    },
                    _ => return None,
                };
                (at, te) = self.alias(m, n)?;
            }
        };
        let with = |kind| Some(ast::Expr { kind, ..e.clone() });
        match &e.kind {
            ExprKind::Field(b, f, s) => with(ExprKind::Field(Box::new(named(b)?), f.clone(), *s)),
            ExprKind::Call(f, args) => match (named(f), &f.kind) {
                (Some(f), _) => with(ExprKind::Call(Box::new(f), args.clone())),
                (None, ExprKind::Field(b, m, s)) => {
                    let f = ast::Expr {
                        kind: ExprKind::Field(Box::new(named(b)?), m.clone(), *s),
                        ..(**f).clone()
                    };
                    with(ExprKind::Call(Box::new(f), args.clone()))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a name stands for a variable of C.
    pub fn is_c_var(&self, f: usize) -> bool {
        matches!(self.fns[f].c.as_deref(), Some(Outside::Var(_)))
    }

    /// The function of C that a call runs.
    pub fn crossing(&self, f: usize) -> Option<&crate::cheader::Crossing> {
        match self.fns[f].c.as_deref()? {
            Outside::Fn(c) => Some(c),
            Outside::Var(_) => None,
        }
    }

    /// `E0805` for a name that a header of C declares and Grizzly has no form
    /// for.
    pub fn refusal(&self, module: usize, name: &str, span: Span) -> Option<Diagnostic> {
        let why = self.modules.get(module)?.refused.get(name)?;
        Some(super::tables::no_form(name, why, span))
    }

    /// The options that a module reads, and their package. The files of
    /// `tests/` are of the package being built.
    pub fn options_of(&self, module: usize) -> (usize, &[crate::project::PackageOption]) {
        let package = self.modules[module].package;
        match self.options.get(package) {
            Some(all) => (package, all),
            None => (0, self.options.first().map_or(&[], |o| o)),
        }
    }

    /// `options.name`, where `options` is the module of the options: the
    /// value written in its place, or the error of a name that is not of one
    /// (Chapter 32).
    #[inline]
    pub fn option(
        &self,
        module: usize,
        e: &ast::Expr,
    ) -> Option<Result<ast::Expr, Box<Diagnostic>>> {
        if !self.modules[module].options {
            return None;
        }
        self.option_named(module, e)
    }

    fn option_named(
        &self,
        module: usize,
        e: &ast::Expr,
    ) -> Option<Result<ast::Expr, Box<Diagnostic>>> {
        use crate::project::OptionValue;
        let ExprKind::Field(base, name, at) = &e.kind else {
            return None;
        };
        let ExprKind::Name(alias) = &base.kind else {
            return None;
        };
        let m = &self.modules[module];
        if m.imports.get(alias) != Some(&Target::Options) || crate::names::is_cursor(name) {
            return None;
        }
        if *at != e.span {
            crate::names::record(base.span, crate::names::Def::Module(module, alias.clone()));
        }
        let (package, options) = self.options_of(module);
        let Some(k) = options.iter().position(|o| o.name == *name) else {
            return Some(Err(Box::new(crate::deps::no_option(options, name, *at))));
        };
        // One written among types is recorded there, apart from its module.
        if *at != e.span {
            crate::names::record(*at, crate::names::Def::Option(package, k));
        }
        let kind = match &options[k].value {
            OptionValue::Bool(b) => ExprKind::Bool(*b),
            OptionValue::Text(s) => ExprKind::Str(s.as_bytes().to_vec()),
            OptionValue::Int(n) => {
                let size = ExprKind::Int(u128::from(n.unsigned_abs()));
                let size = ast::Expr {
                    kind: size,
                    ..e.clone()
                };
                match n < &0 {
                    true => ExprKind::Unary(UnOp::Neg, Box::new(size)),
                    false => size.kind,
                }
            }
        };
        Some(Ok(ast::Expr { kind, ..e.clone() }))
    }

    /// `lookup` of a type written with `arity` arguments: when the name has
    /// two forms (R10), the one with that many parameters.
    pub fn lookup_form(&self, module: usize, name: &str, arity: usize) -> Option<ItemRef> {
        let first = self.lookup(module, name);
        let fits = match first {
            Some(ItemRef::Struct(_)) => arity == 0,
            Some(ItemRef::Template(t)) => self.templates[t].params.len() == arity,
            _ => true,
        };
        if fits {
            return first;
        }
        self.lookup(module, &crate::modules::form_name(name, arity))
            .or(first)
    }

    /// Whether a function belongs to the library written in Grizzly: to a
    /// module of `std`, or to the types of a pool.
    pub fn in_library(&self, f: usize) -> bool {
        let info = &self.fns[f];
        self.of_pool(f) || is_std(&self.modules[info.module].key)
    }

    /// The pool that `Tasks` or `sched.Tasks` names in a module.
    pub fn pool_named(&self, module: usize, name: &str) -> Option<StructId> {
        let (at, name) = match name.split_once('.') {
            Some((m, n)) => match self.modules[module].imports.get(m)? {
                Target::Module(m) => (*m, n),
                _ => return None,
            },
            None => (module, name),
        };
        let Some(ItemRef::Struct(s)) = self.lookup(at, name) else {
            return None;
        };
        let info = &self.structs[s.0];
        (info.pool && (info.is_pub || info.module == module)).then_some(s)
    }

    /// A type of a pool of a struct by the names of its path, `Document`,
    /// `Nodes` and `Id`, with the name of a module before them or not: how
    /// many names come before the struct, the struct, the field and the type.
    pub fn inner_type(
        &self,
        module: usize,
        path: &[&str],
    ) -> Option<(usize, StructId, usize, ItemRef)> {
        let (before, at, owner, pool, ty) = match path {
            [owner, pool, ty] => (0, module, owner, pool, ty),
            [m, owner, pool, ty] => match self.modules[module].imports.get(*m)? {
                Target::Module(at) => (1, *at, owner, pool, ty),
                _ => return None,
            },
            _ => return None,
        };
        let ItemRef::Struct(s) = self.lookup(at, owner)? else {
            return None;
        };
        let mut fields = self.structs[s.0].fields.iter();
        let k = fields.position(|f| f.name == **pool)?;
        let item = self.lookup(at, &format!("{owner}.{pool}.{ty}"))?;
        Some((before, s, k, item))
    }

    /// The C variable of a pool of a module.
    pub fn const_c_name(&self, c: usize) -> String {
        let info = &self.consts[c];
        format!("{}_{}", self.modules[info.module].c_prefix, info.name)
    }

    /// The function that runs when a trap would end the program (Chapter 12).
    pub fn on_trap(&self) -> Option<usize> {
        self.trap_fn
    }

    /// Whether a type is the one of `std.trap` with this name.
    pub fn is_of_trap(&self, module: usize, name: &str, is: &str) -> bool {
        name == is && self.modules[module].key == "std.trap"
    }

    /// `Atomic`, `Mutex`, `Critical` or `Channel` of `std.sync`, when the type is one of
    /// the made to be shared by tasks (Chapter 26), and its arguments.
    pub fn shared_type(&self, ty: &Ty) -> Option<(&str, &[GenArg])> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.structs[s.0];
        if self.modules[info.module].key != "std.sync" {
            return None;
        }
        let inst = &self.instances[info.inst?];
        let name = crate::modules::plain_name(&self.templates[inst.template].name);
        matches!(name, "Atomic" | "Mutex" | "Critical" | "Channel").then_some((name, &inst.args))
    }

    /// Whether the type is a register of the hardware, and whether it is
    /// also written (Chapter 29).
    pub fn register(&self, ty: &Ty) -> Option<bool> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.structs[s.0];
        if self.modules.get(info.module)?.key != "std.hardware" {
            return None;
        }
        let inst = &self.instances[info.inst?];
        match crate::modules::plain_name(&self.templates[inst.template].name) {
            "Reg" => Some(true),
            "ReadReg" => Some(false),
            _ => None,
        }
    }

    /// Whether a template is `Ptr` (`true`) or `ConstPtr` of `std.pointer`,
    /// or neither.
    pub fn pointer_template(&self, t: usize) -> Option<bool> {
        let info = &self.templates[t];
        if self.modules[info.module].key != "std.pointer" {
            return None;
        }
        match info.name.as_str() {
            "Ptr" => Some(true),
            "ConstPtr" => Some(false),
            _ => None,
        }
    }

    /// What a raw pointer reaches, and whether it writes there: `T` of
    /// `Ptr<T>` and of `Ptr<const T>` (Chapter 30).
    pub fn pointer(&self, ty: &Ty) -> Option<(&Ty, bool)> {
        let Ty::Struct(s) = ty else { return None };
        let inst = &self.instances[self.structs[s.0].inst?];
        let write = self.pointer_template(inst.template)?;
        match inst.args.first() {
            Some(GenArg::Ty(t)) => Some((t, write)),
            _ => None,
        }
    }

    /// The number of `Ptr`, or of the one that only reads.
    pub fn pointer_to(&self, write: bool) -> Option<usize> {
        (0..self.templates.len()).find(|t| self.pointer_template(*t) == Some(write))
    }

    /// The type that `void` is for a pointer.
    /// A type of C that the header declares without its fields.
    pub fn is_blind(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::Struct(s) if self.structs[s.0].c.as_ref().is_some_and(|c| c.blind))
    }

    pub fn is_void(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::Struct(s) if self.structs[s.0].name == "Void"
            && self.modules[self.structs[s.0].module].key == "std.pointer")
    }

    /// `E0205`: a pointer reaches a value that has no loan of its own.
    pub fn pointer_arg(&self, t: usize, ty: &Ty, at: Span) -> Option<Diagnostic> {
        self.pointer_template(t)?;
        self.holds_refs(ty).then(|| {
            let tn = self.type_name(ty);
            Diagnostic::new("E0205", at, format!("a `Ptr` does not reach a `{tn}`"))
                .label("this type refers to another value, and a pointer has no loan")
        })
    }

    /// `E0205`: a register has the size of one access to the hardware.
    pub fn register_arg(&self, t: usize, ty: &Ty, at: Span) -> Option<Diagnostic> {
        let info = &self.templates[t];
        if self.modules[info.module].key != "std.hardware"
            || !matches!(info.name.as_str(), "Reg" | "ReadReg")
        {
            return None;
        }
        let fits = matches!(
            ty,
            Ty::Int(IntTy::U8 | IntTy::U16 | IntTy::U32) | Ty::Param(..) | Ty::Error
        ) || matches!(
            ty,
            Ty::Struct(s) if matches!(
                self.structs[s.0].form.number,
                Some(IntTy::U8 | IntTy::U16 | IntTy::U32)
            )
        );
        (!fits).then(|| {
            let (name, tn) = (&info.name, self.type_name(ty));
            Diagnostic::new("E0205", at, format!("a `{name}` cannot hold a `{tn}`"))
                .label("`u8`, `u16`, `u32` or a struct `@as` one of them is expected")
        })
    }

    /// `E0205`: an `Atomic` holds what the processor changes at once.
    pub fn atomic_arg(&self, t: usize, ty: &Ty, at: Span) -> Option<Diagnostic> {
        let info = &self.templates[t];
        if self.modules[info.module].key != "std.sync"
            || !matches!(info.name.as_str(), "Atomic" | "atomic")
        {
            return None;
        }
        let fits = match ty {
            Ty::Int(it) => it.bits() <= 64,
            _ => matches!(ty, Ty::Bool | Ty::Param(..) | Ty::Error),
        };
        (!fits).then(|| {
            let tn = self.type_name(ty);
            Diagnostic::new("E0205", at, format!("an `Atomic` cannot hold a `{tn}`"))
                .label("an integer of up to 64 bits or a `bool` is expected")
                .help(format!("a `Mutex<{tn}>` protects a value of any type"))
        })
    }

    /// `E0205`: the lanes of a `Vector` are numbers.
    pub fn lane_arg(&self, t: usize, ty: &Ty, at: Span) -> Option<Diagnostic> {
        let info = &self.templates[t];
        if self.modules[info.module].key != "std.vector"
            || info.name != "Vector"
            || matches!(ty, Ty::Int(_) | Ty::Float(_) | Ty::Param(..) | Ty::Error)
        {
            return None;
        }
        let tn = self.type_name(ty);
        Some(
            Diagnostic::new("E0205", at, format!("a `Vector` cannot hold a `{tn}`"))
                .label("an integer, `f32` or `f64` is expected"),
        )
    }

    /// The type of the lanes of a `Vector`, and how many they are.
    pub fn lanes_of(&self, ty: &Ty) -> Option<(Ty, u64)> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.structs[s.0];
        match info.fields.first().map(|f| &f.ty) {
            Some(Ty::Array(t, n)) if info.lanes => Some(((**t).clone(), *n)),
            _ => None,
        }
    }

    /// The name of a number with a fraction in two bytes, `F16` or `Bf16` of
    /// `std.quant`.
    pub fn short(&self, ty: &Ty) -> Option<&str> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.structs[s.0];
        let of_quant = self.modules[info.module].key == "std.quant";
        (of_quant && matches!(info.name.as_str(), "F16" | "Bf16")).then_some(info.name.as_str())
    }

    /// The first argument of an instance of a struct, when it is a type.
    pub fn first_arg(&self, ty: &Ty) -> Option<Ty> {
        let Ty::Struct(s) = ty else { return None };
        match self.instances[self.structs[s.0].inst?].args.first() {
            Some(GenArg::Ty(t)) => Some(t.clone()),
            _ => None,
        }
    }

    /// The bits that hold any value of a type with a range, out of 1, 2, 4 and
    /// 8, and whether one of them is for the sign.
    pub fn packed_bits(&self, ty: &Ty) -> Option<(u32, bool)> {
        let Ty::Ranged(r) = ty else { return None };
        let r = &self.ranges[r.0];
        let signed = r.lo < 0;
        let fits = |bits: u32| match signed {
            true => r.lo >= -(1i128 << (bits - 1)) && r.max < 1i128 << (bits - 1),
            false => r.max < 1i128 << bits,
        };
        let bits = [1, 2, 4, 8].into_iter().find(|b| fits(*b))?;
        Some((bits, signed))
    }

    /// `E0205`: what `std.quant` keeps.
    pub fn quant_arg(&self, t: usize, ty: &Ty, at: Span) -> Option<Diagnostic> {
        let info = &self.templates[t];
        if self.modules[info.module].key != "std.quant" || matches!(ty, Ty::Param(..) | Ty::Error) {
            return None;
        }
        let tn = self.type_name(ty);
        let (msg, label) = match info.name.as_str() {
            "Packed" if self.packed_bits(ty).is_none() => (
                format!("a `Packed` cannot hold a `{tn}`"),
                "a type with a range that fits in 8 bits is expected, as `i8 in -8..8`",
            ),
            "widen" | "narrow" if self.short(ty).is_none() => (
                format!("`{}` does not convert a `{tn}`", info.name),
                "`F16` or `Bf16` is expected",
            ),
            _ => return None,
        };
        Some(Diagnostic::new("E0205", at, msg).label(label))
    }

    /// Whether a value has one of them inside.
    pub fn holds_shared(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Array(t, _) | Ty::Opt(t) => self.holds_shared(t),
            Ty::Struct(s) => {
                self.shared_type(ty).is_some()
                    || self.structs[s.0]
                        .fields
                        .iter()
                        .any(|f| self.holds_shared(&f.ty))
            }
            _ => false,
        }
    }

    pub fn pool_c_name(&self, s: StructId) -> String {
        format!("{}_pool", self.structs[s.0].c_name)
    }

    /// The pool that a type of handle belongs to.
    pub fn pool_of_handle(&self, ty: &Ty) -> Option<StructId> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.structs[s.0];
        let name = info.name.strip_suffix(".Id").filter(|_| info.handle)?;
        match self.lookup(info.module, name) {
            Some(ItemRef::Struct(pool)) => Some(pool),
            _ => None,
        }
    }

    /// Whether an enum is the error of a pool.
    pub fn pool_error(&self, e: EnumId) -> bool {
        e != FS_ERROR && self.enums[e.0].name.contains('.')
    }

    /// Whether a function belongs to the types of a pool.
    pub fn of_pool(&self, f: usize) -> bool {
        crate::pools::is_text(self.fns[f].span, self.pool_file)
    }

    pub fn item_is_pub(&self, item: ItemRef) -> bool {
        match item {
            ItemRef::Fn(f) => self.fns[f].is_pub,
            ItemRef::Struct(s) => self.structs[s.0].is_pub,
            ItemRef::Enum(e) => self.enums[e.0].is_pub,
            ItemRef::Const(c) => self.consts[c].is_pub,
            ItemRef::Range(r) => self.ranges[r.0].is_pub,
            ItemRef::Template(t) => self.templates[t].is_pub,
            ItemRef::Iface(i) => self.ifaces[i].is_pub,
        }
    }

    /// The struct or function of an instance, if it was made; otherwise the
    /// use is recorded so that the next round makes it.
    pub fn instance(&self, template: usize, args: &[GenArg], span: Span) -> Option<usize> {
        let key = (template, args.to_vec());
        if let Some(&i) = self.inst_index.get(&key) {
            return Some(i);
        }
        self.missed.set(self.missed.get() + 1);
        let mut req = self.requests.borrow_mut();
        if !req.iter().any(|(k, _)| *k == key) {
            req.push((key, span));
        }
        None
    }

    /// The number of a closure, the same for its struct and its function.
    pub fn closure_id(&self, key: ClosureKey) -> usize {
        *self.closures.borrow_mut().entry(key).or_insert_with(|| {
            self.fns.reserve();
            self.structs.reserve()
        })
    }

    /// The place of a closure among them all, for its C name.
    pub fn closure_number(&self, id: usize) -> usize {
        id - LATE
    }

    /// Gives a closure its struct and its function, once they are known. A
    /// function given by its name has its own already.
    pub fn keep_closure(&self, id: usize, s: StructInfo, f: Option<FnInfo>) {
        self.structs.fill(id, s);
        if let Some(f) = f {
            self.fns.fill(id, f);
        }
    }

    /// The struct, with nothing in it, of a function given by its name.
    pub fn fn_struct(&self, f: usize, span: Span) -> usize {
        let id = self.closure_id(ClosureKey::Named(f));
        let info = &self.fns[f];
        let of = ClosureOf {
            f,
            sig: fn_sig(info),
            home: Some(f),
        };
        let name = format!("{}_value", info.c_name);
        let st = closure_struct(info.module, self, of, Vec::new(), &name, span);
        self.keep_closure(id, st, None);
        id
    }

    /// Whether the bodies counted an `auto` the rounds before did not know.
    pub fn counted_more(&self, known: &Known) -> bool {
        self.autos.borrow().counted != known.autos
    }

    /// What this round adds to what the ones before it found.
    pub fn found(&self, known: &mut Known) {
        known.autos = self.autos.borrow().counted.clone();
        let late = self.ifaces.all().filter_map(|(_, i)| i.of.clone());
        known.ifaces = late.collect();
        let mut keys: Vec<_> = self.closures.borrow().clone().into_iter().collect();
        keys.sort_by_key(|(_, id)| *id);
        known.closures = keys
            .into_iter()
            .map(|(k, id)| {
                let got = self.structs.get(id).cloned();
                (k, got.map(|s| (s, self.fns.get(id).cloned())))
            })
            .collect();
        for (k, at) in self.requests.borrow().iter() {
            if !known.instances.contains(k) {
                known.asked.insert(k.clone(), *at);
                known.instances.push(k.clone());
            }
        }
    }

    /// What a type is as a function: a `fn`, a closure, a `Closure<F, N>`,
    /// or a parameter bound by a `fn` type.
    pub fn callable<'a>(&'a self, ty: &'a Ty) -> Option<&'a FnTy> {
        match ty {
            Ty::Fn(f) => Some(f),
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                let kept = info.kept.as_ref().map(|k| &k.sig);
                info.closure.as_ref().map(|c| &c.sig).or(kept)
            }
            Ty::Param(t, i) => self.templates.get(*t)?.params.get(*i)?.func.as_ref(),
            _ => None,
        }
    }

    /// A type written with the parameters of template `t`, with the arguments
    /// found so far in their place. `None` when one is not found, or when an
    /// instance it needs is not made yet.
    pub fn subst(&self, ty: &Ty, t: usize, found: &[Option<GenArg>], at: Span) -> Option<Ty> {
        let one = |x: &Ty| self.subst(x, t, found, at);
        Some(match ty {
            Ty::Param(tt, i) if *tt == t => match found.get(*i)? {
                Some(GenArg::Ty(x)) => x.clone(),
                _ => return None,
            },
            Ty::Dyn(i, m) => Ty::Dyn(self.subst_iface(*i, t, found)?, *m),
            Ty::Array(x, n) if crate::types::is_unknown_len(*n) => {
                let _ = x;
                return None;
            }
            Ty::Array(x, n) => Ty::Array(Box::new(one(x)?), *n),
            Ty::Slice(x, v) => Ty::Slice(Box::new(one(x)?), *v),
            Ty::Opt(x) => Ty::Opt(Box::new(one(x)?)),
            Ty::Ref(x, w) => Ty::Ref(Box::new(one(x)?), *w),
            Ty::Res(a, b) => Ty::Res(Box::new(one(a)?), Box::new(one(b)?)),
            Ty::Fn(f) => {
                let mut params = Vec::new();
                for (m, p) in &f.params {
                    params.push((*m, one(p)?));
                }
                Ty::Fn(Box::new(FnTy {
                    params,
                    ret: one(&f.ret)?,
                }))
            }
            Ty::Struct(s) => {
                let Some(i) = self.structs[s.0].inst else {
                    return Some(ty.clone());
                };
                let inst = &self.instances[i];
                let mut args = Vec::new();
                for a in &inst.args {
                    args.push(match a {
                        GenArg::Ty(x) => GenArg::Ty(one(x)?),
                        GenArg::Val(None) => return None,
                        v => v.clone(),
                    });
                }
                if args == inst.args {
                    return Some(ty.clone());
                }
                let made = self.instance(inst.template, &args, at)?;
                Ty::Struct(self.instances[made].sid?)
            }
            _ => ty.clone(),
        })
    }

    /// The instance as the book writes it: `Queue<u8, 4>`.
    pub fn instance_name(&self, i: usize) -> String {
        let inst = &self.instances[i];
        format!(
            "{}<{}>",
            plain_name(&self.templates[inst.template].name),
            args_text(self, &inst.args)
        )
    }

    /// Whether the function is of a concrete instance: its errors are those
    /// its template does not show on its own, and `borrow` does not run on
    /// it, because its template was checked on its own.
    pub fn concrete_inst(&self, f: usize) -> bool {
        let info = (f != OUTSIDE).then(|| &self.fns[f]);
        info.and_then(|f| f.inst)
            .is_some_and(|i| !self.instances[i].is_abstract)
    }

    /// Whether the function belongs to an instance that is never emitted:
    /// the one that checks a template on its own, or one that depends on the
    /// parameters of another template.
    pub fn abstract_inst(&self, f: usize) -> bool {
        if f == OUTSIDE {
            return false;
        }
        // A closure has its number before its body is checked, and what it is
        // only after.
        self.fns
            .get(f)
            .and_then(|f| f.inst)
            .is_some_and(|i| !self.instances[i].emitted())
    }

    /// Leaves modules out of the program, and with them the instances made
    /// with their types: only the code of those modules asked for them.
    pub fn leave_out(&mut self, modules: std::collections::HashSet<usize>) {
        self.left_out = modules;
        if self.left_out.is_empty() {
            return;
        }
        for i in 0..self.instances.len() {
            let mut args = self.instances[i].args.iter();
            if args.any(|a| matches!(a, GenArg::Ty(t) if self.of_left_out(t))) {
                self.instances[i].dependent = true;
            }
        }
    }

    /// Whether a type names one of a module left out of the program.
    pub fn of_left_out(&self, ty: &Ty) -> bool {
        let of = |t: &Ty| self.of_left_out(t);
        let any = |args: &[GenArg]| args.iter().any(|a| matches!(a, GenArg::Ty(t) if of(t)));
        let left = |m: usize| self.left_out.contains(&m);
        match ty {
            Ty::Array(x, _) | Ty::Slice(x, _) | Ty::Opt(x) | Ty::Ref(x, _) => of(x),
            Ty::Res(a, b) => of(a) || of(b),
            Ty::Fn(f) => of(&f.ret) || f.params.iter().any(|p| of(&p.1)),
            Ty::Enum(e) => left(self.enums[e.0].module),
            Ty::Dyn(i, _) => any(self.iface_parts(*i).1),
            Ty::Struct(s) => {
                let s = &self.structs[s.0];
                left(s.module) || s.inst.is_some_and(|i| any(&self.instances[i].args))
            }
            _ => false,
        }
    }

    /// Says which function the next checks are of. A method of a template may
    /// have a `where` of its own, as `T? get(...) where T: Copy`, and there
    /// the parameter is what it says (Chapter 18).
    pub fn enter(&self, f: usize) {
        // A closure follows the function it is written in.
        let closure = self.structs.get(f).filter(|_| f >= LATE);
        let home = closure.and_then(|s| s.closure.as_ref()?.home);
        if let Some(home) = home {
            return self.enter(home);
        }
        let mut copies = self.copies.borrow_mut();
        copies.clear();
        if self.fns[f].unmet.is_none() || !self.abstract_inst(f) {
            return;
        }
        let Some(me) = self.inst_fns.iter().find(|x| x.fn_id == f) else {
            return;
        };
        let (Some(i), Some(m)) = (self.fns[f].inst, me.method) else {
            return;
        };
        let t = self.instances[i].template;
        let copy = crate::ifaces::core_id(crate::ifaces::Core::Copy);
        if let Some(needs) = self.templates[t].method_bounds.get(m) {
            copies.extend(needs.iter().filter(|b| b.1 == copy).map(|b| (t, b.0)));
        }
    }

    /// What the `where` of a method of a template needs and its type does not
    /// have, for a body with the bounds of `env`: a type and an interface.
    pub fn unmet_in(&self, f: usize, env: &Env) -> Option<(Ty, usize)> {
        self.fns[f].unmet.as_ref()?;
        let me = self.inst_fns.iter().find(|x| x.fn_id == f)?;
        let inst = &self.instances[self.fns[f].inst?];
        let needs = self.templates[inst.template]
            .method_bounds
            .get(me.method?)?;
        needs.iter().find_map(|(p, need)| match inst.args.get(*p) {
            Some(GenArg::Ty(a)) if !self.implements(a, *need, env) => Some((a.clone(), *need)),
            _ => None,
        })
    }

    /// `Iterator<T>`, of `std.iter`, known without an import, when the
    /// program uses it.
    pub fn iterator(&self) -> Option<usize> {
        let m = self.modules.iter().find(|m| m.key == "std.iter")?;
        match m.items.get("Iterator") {
            Some(ItemRef::Iface(i)) => Some(*i),
            _ => None,
        }
    }

    /// The functions declared inside a struct or an enum.
    pub fn fns_of(&self, ty: &Ty) -> Option<&HashMap<String, usize>> {
        match ty {
            Ty::Struct(s) => Some(&self.structs[s.0].fns),
            Ty::Enum(e) => Some(&self.enums[e.0].fns),
            Ty::Param(t, i) => self.param_fns.get(&(*t, *i)),
            _ => None,
        }
    }

    /// Whether the interface is `mem.Allocator`, whose tables also tell
    /// whether the allocator is one of the library's (R11).
    pub fn is_mem_allocator(&self, i: usize) -> bool {
        let f = &self.ifaces[i];
        f.name == "Allocator" && f.module.is_some_and(|m| self.modules[m].key == "std.mem")
    }

    /// Whether the type is `mem.Allocator`, or one that is an allocator, or
    /// has one of them in it, also behind a reference.
    pub fn holds_allocator(&self, ty: &Ty) -> bool {
        self.in_type(ty, &|t| match t {
            Ty::Dyn(i, _) => self.is_mem_allocator(*i),
            Ty::Struct(s) => {
                let declared = &self.structs[s.0].ifaces;
                declared.iter().any(|d| self.is_mem_allocator(d.iface))
            }
            _ => false,
        })
    }

    /// Whether the type is or has a number with a decimal point.
    pub fn holds_float(&self, ty: &Ty) -> bool {
        self.in_type(ty, &|t| {
            matches!(t, Ty::Float(_)) || self.short(t).is_some()
        })
    }

    /// `any_part`, and what the references on the outside refer to.
    fn in_type(&self, ty: &Ty, test: &dyn Fn(&Ty) -> bool) -> bool {
        match ty {
            Ty::Ref(t, _) | Ty::Slice(t, _) => self.in_type(t, test),
            _ => self.any_part(ty, &mut Vec::new(), test),
        }
    }

    /// The name of an interface in C: `Show`, or `sensor_Sensor` for one a
    /// module declares.
    pub fn iface_c(&self, i: usize) -> String {
        let f = &self.ifaces[i];
        let name = match f.module {
            Some(m) => format!("{}_{}", self.modules[m].c_prefix, f.name),
            None => f.name.clone(),
        };
        match self.iface_parts(i).1 {
            [] => name,
            args => format!("{name}_{}", mangle_args(self, args)),
        }
    }

    /// The module that declares a struct or an enum.
    pub fn module_of(&self, ty: &Ty) -> Option<usize> {
        match ty {
            Ty::Struct(s) => Some(self.structs[s.0].module),
            Ty::Enum(e) => Some(self.enums[e.0].module),
            _ => None,
        }
    }

    /// How the type of a pool is said: `Task[16]`, or `Task[]` of one that
    /// grows.
    pub fn pool_type(&self, s: StructId) -> String {
        let mut fields = self.structs[s.0].fields.iter();
        let values = fields.find(|f| f.name == crate::pools::VALUES);
        values.map(|f| self.type_name(&f.ty)).unwrap_or_default()
    }

    /// How the type of a field is said, for the editor.
    pub fn field_type(&self, f: &FieldInfo) -> String {
        match f.ty {
            Ty::Struct(s) if self.structs[s.0].inner => format!("pool {}", self.pool_type(s)),
            _ => self.type_name(&f.ty),
        }
    }

    pub fn type_name(&self, ty: &Ty) -> String {
        match ty {
            Ty::Fn(f) => self.fn_type_name(f),
            Ty::Int(i) => i.name().to_string(),
            Ty::Float(crate::types::FloatTy::F32) => "f32".into(),
            Ty::Float(crate::types::FloatTy::F64) => "f64".into(),
            Ty::Bool => "bool".into(),
            Ty::Rune => "rune".into(),
            Ty::Void => "void".into(),
            Ty::Struct(s) => match self.pointer(ty) {
                Some((t, true)) => format!("Ptr<{}>", self.type_name(t)),
                Some((t, false)) => format!("Ptr<const {}>", self.type_name(t)),
                None if self.is_void(ty) => "void".into(),
                None => self.structs[s.0].name.clone(),
            },
            Ty::Array(t, n) if crate::types::is_unknown_len(*n) => {
                match crate::types::param_of_len(*n) {
                    Some((tp, i)) => format!(
                        "{}[{}]",
                        self.type_name(t),
                        self.templates[tp].params[i].name
                    ),
                    None => format!("{}[...]", self.type_name(t)),
                }
            }
            Ty::Array(t, n) => format!("{}[{n}]", self.type_name(t)),
            // `Self` in the functions an interface requires.
            Ty::Param(crate::ifaces::SELF_T, _) => "Self".into(),
            Ty::Param(t, i) => self.templates[*t].params[*i].name.clone(),
            Ty::Slice(_, View::Text) => "str".into(),
            Ty::Slice(t, View::Mut) => format!("{}[]", self.type_name(t)),
            Ty::Slice(t, View::Const) => format!("const {}[]", self.type_name(t)),
            Ty::File => "fs.File".into(),
            // An enum of the standard library is named with its module, as
            // the programs write it: `list.Error`.
            Ty::Enum(e) => {
                let info = &self.enums[e.0];
                match self.modules[info.module].key.strip_prefix("std.") {
                    Some(m) if crate::modules::is_std(&self.modules[info.module].key) => {
                        format!("{m}.{}", info.name)
                    }
                    _ => info.name.clone(),
                }
            }
            Ty::Ranged(r) => self.ranges[r.0].name.clone(),
            Ty::Opt(t) => match &**t {
                Ty::Ref(x, true) => format!("ref? {}", self.type_name(x)),
                Ty::Ref(x, false) => format!("const ref? {}", self.type_name(x)),
                _ => format!("{}?", self.type_name(t)),
            },
            Ty::Ref(t, true) => format!("ref {}", self.type_name(t)),
            Ty::Ref(t, false) => format!("const ref {}", self.type_name(t)),
            Ty::Res(t, e) => format!("{}!{}", self.type_name(t), self.type_name(e)),
            Ty::Dyn(i, true) => format!("dyn {}", self.iface_name(*i)),
            Ty::Dyn(i, false) => format!("const dyn {}", self.iface_name(*i)),
            Ty::Error => "{error}".into(),
        }
    }

    fn fn_type_name(&self, f: &FnTy) -> String {
        let ps: Vec<String> = f
            .params
            .iter()
            .map(|(m, t)| match m {
                ParamMode::Ref => format!("ref {}", self.type_name(t)),
                ParamMode::ConstRef => format!("const ref {}", self.type_name(t)),
                ParamMode::Value => self.type_name(t),
            })
            .collect();
        format!("{} fn({})", self.type_name(&f.ret), ps.join(", "))
    }

    /// Whether a value of the type holds a reference: a slice, or a struct or
    /// array with one inside (Chapter 8).
    pub fn holds_refs(&self, ty: &Ty) -> bool {
        self.any_part(ty, &mut Vec::new(), &|t| {
            matches!(t, Ty::Slice(..) | Ty::Dyn(..) | Ty::Ref(..) | Ty::Fn(_))
                || self.is_task_group(t)
        })
    }

    /// Whether a value of the type has a field `ref T`, which writes to a
    /// value of somebody else. What a closure captured has rules of its own.
    pub fn writes_elsewhere(&self, ty: &Ty) -> bool {
        fn has(sigs: &Sigs, ty: &Ty, seen: &mut Vec<StructId>) -> bool {
            match ty {
                Ty::Ref(_, true) => true,
                Ty::Ref(t, _) | Ty::Slice(t, _) | Ty::Array(t, _) | Ty::Opt(t) => {
                    has(sigs, t, seen)
                }
                Ty::Res(t, e) => has(sigs, t, seen) || has(sigs, e, seen),
                Ty::Struct(s) if !seen.contains(s) => {
                    seen.push(*s);
                    let info = &sigs.structs[s.0];
                    let mut fields = info.fields.iter();
                    info.closure.is_none() && fields.any(|f| has(sigs, info.held(f), seen))
                }
                Ty::Enum(e) => {
                    let mut all = sigs.enums[e.0].variants.iter().flat_map(|v| &v.fields);
                    all.any(|f| has(sigs, &f.ty, seen))
                }
                _ => false,
            }
        }
        has(self, ty, &mut Vec::new())
    }

    /// Whether a value of the type has a function or a `dyn` in it.
    pub fn holds_calls(&self, ty: &Ty) -> bool {
        self.any_part(ty, &mut Vec::new(), &|t| {
            matches!(t, Ty::Dyn(..) | Ty::Fn(_))
        })
    }

    /// Whether a value of the type has a `Group` of tasks in it.
    pub fn holds_group(&self, ty: &Ty) -> bool {
        self.any_part(ty, &mut Vec::new(), &|t| self.is_task_group(t))
    }

    /// Whether a part of the value changes through a `const ref`: the mark of
    /// an arena.
    pub fn owns_cell(&self, ty: &Ty) -> bool {
        self.has_cell(ty, &mut Vec::new())
    }

    /// The `Supervised` of `std.task`.
    pub fn is_supervised(&self, ty: &Ty) -> bool {
        matches!(ty, Ty::Struct(s) if {
            let info = &self.structs[s.0];
            info.name == "Supervised" && self.modules[info.module].key == "std.task"
        })
    }

    /// The `Group` or the `Supervised` of `std.task`, which keeps what its tasks use until
    /// `join` (Chapter 26).
    pub fn is_task_group(&self, ty: &Ty) -> bool {
        self.is_supervised(ty)
            || matches!(ty, Ty::Struct(s) if {
                let info = &self.structs[s.0];
                info.name == "Group" && self.modules[info.module].key == "std.task"
            })
    }

    /// Whether some type a value of type `ty` holds in its own storage, or
    /// `ty` itself, passes the test. `seen` has the structs and enums already
    /// walked: a type nested in itself many times has each of them in many
    /// places (BUG-049).
    fn any_part(&self, ty: &Ty, seen: &mut Vec<Ty>, test: &dyn Fn(&Ty) -> bool) -> bool {
        if test(ty) {
            return true;
        }
        match ty {
            Ty::Array(t, _) | Ty::Opt(t) => self.any_part(t, seen, test),
            Ty::Res(t, e) => self.any_part(t, seen, test) || self.any_part(e, seen, test),
            Ty::Struct(_) | Ty::Enum(_) if seen.contains(ty) => false,
            Ty::Struct(s) => {
                seen.push(ty.clone());
                let info = &self.structs[s.0];
                let mut fields = info.fields.iter();
                fields.any(|f| self.any_part(info.held(f), seen, test))
            }
            Ty::Enum(e) => {
                seen.push(ty.clone());
                let mut fields = self.enums[e.0].variants.iter().flat_map(|v| &v.fields);
                fields.any(|f| self.any_part(&f.ty, seen, test))
            }
            _ => false,
        }
    }

    /// The references a value of the type is made of: every slice and `dyn`
    /// in it, through fields, arrays, optionals, error unions and the data of
    /// enums, and inside the elements of its slices.
    fn ref_atoms(&self, ty: &Ty, out: &mut Vec<Ty>, seen: &mut Vec<Ty>) {
        if seen.contains(ty) {
            return;
        }
        seen.push(ty.clone());
        match ty {
            Ty::Slice(e, _) | Ty::Ref(e, _) => {
                out.push(ty.clone());
                self.ref_atoms(e, out, seen);
            }
            Ty::Dyn(..) | Ty::Fn(_) => out.push(ty.clone()),
            Ty::Array(t, _) | Ty::Opt(t) => self.ref_atoms(t, out, seen),
            Ty::Res(t, e) => {
                self.ref_atoms(t, out, seen);
                self.ref_atoms(e, out, seen);
            }
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                for f in &info.fields {
                    self.ref_atoms(info.held(f), out, seen);
                }
            }
            Ty::Enum(e) => {
                for v in &self.enums[e.0].variants {
                    for f in &v.fields {
                        self.ref_atoms(&f.ty, out, seen);
                    }
                }
            }
            // A parameter of a template may be anything.
            Ty::Param(..) => out.push(Ty::Error),
            _ => {}
        }
    }

    /// The type and those of every place a value of it owns: the ones whose
    /// `drop`, `eq`, `hash` or `show` run for it.
    pub fn owned_parts(&self, ty: &Ty) -> Vec<Ty> {
        let mut parts = vec![ty.clone()];
        self.owned_places(ty, &mut parts);
        parts
    }

    /// The types of the places a value of type `ty` holds in its own
    /// storage: its fields and elements, at any depth, and the elements of the
    /// blocks it owns (the slices of a `@release` struct). What its other
    /// slices and its `dyn` references point to is somewhere else.
    fn owned_places(&self, ty: &Ty, out: &mut Vec<Ty>) {
        let walk = |t: &Ty, out: &mut Vec<Ty>| {
            if !out.contains(t) {
                out.push(t.clone());
                self.owned_places(t, out);
            }
        };
        match ty {
            Ty::Array(t, _) | Ty::Opt(t) => walk(t, out),
            Ty::Res(t, e) => {
                walk(t, out);
                walk(e, out);
            }
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                for f in &info.fields {
                    walk(&f.ty, out);
                    if let (Ty::Slice(e, _), Some(_)) = (&f.ty, &info.release) {
                        walk(e, out);
                    }
                }
            }
            Ty::Enum(e) => {
                for v in &self.enums[e.0].variants {
                    for f in &v.fields {
                        walk(&f.ty, out);
                    }
                }
            }
            _ => {}
        }
    }

    /// The references of a value of type `ty` that may point outside it:
    /// every slice and `dyn`, except the blocks a `@release` struct owns,
    /// whose elements are searched instead.
    fn outward_refs(&self, ty: &Ty, out: &mut Vec<Ty>, seen: &mut Vec<Ty>) {
        if seen.contains(ty) {
            return;
        }
        seen.push(ty.clone());
        match ty {
            Ty::Slice(e, _) | Ty::Ref(e, _) => {
                out.push(ty.clone());
                self.outward_refs(e, out, seen);
            }
            // What a closure captured may be of any type.
            Ty::Fn(_) => out.push(Ty::Error),
            Ty::Dyn(..) => out.push(ty.clone()),
            Ty::Array(t, _) | Ty::Opt(t) => self.outward_refs(t, out, seen),
            Ty::Res(t, e) => {
                self.outward_refs(t, out, seen);
                self.outward_refs(e, out, seen);
            }
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                for f in &info.fields {
                    match (&f.ty, &info.release) {
                        (Ty::Slice(e, _), Some(_)) => self.outward_refs(e, out, seen),
                        _ => self.outward_refs(&f.ty, out, seen),
                    }
                }
            }
            Ty::Enum(e) => {
                for v in &self.enums[e.0].variants {
                    for f in &v.fields {
                        self.outward_refs(&f.ty, out, seen);
                    }
                }
            }
            Ty::Param(..) | Ty::Error => out.push(Ty::Error),
            _ => {}
        }
    }

    /// Whether a value of type `holder` may refer to a place inside a value
    /// of type `place`: the value itself, a field, an element, or an element
    /// of a block it owns (BUG-009). A slice of `T` reaches a `T` there; a
    /// `dyn I` reaches a value whose type implements `I`.
    pub fn can_point_into(&self, holder: &Ty, place: &Ty) -> bool {
        let mut refs = Vec::new();
        self.outward_refs(holder, &mut refs, &mut Vec::new());
        if refs.is_empty() {
            return false;
        }
        // A place reached through a `dyn` stands for the value it points
        // to, whose type and storage are unknown here.
        if matches!(place, Ty::Dyn(..)) {
            return true;
        }
        let mut places = vec![place.clone()];
        self.owned_places(place, &mut places);
        let env = Env::default();
        refs.iter().any(|r| match r {
            Ty::Error => true,
            Ty::Slice(e, _) | Ty::Ref(e, _) => places
                .iter()
                .any(|p| p == e.as_ref() || p.is_error() || matches!(p, Ty::Param(..))),
            Ty::Dyn(i, _) => places.iter().any(|p| match p {
                // A `dyn` copied from a `dyn` points where the original
                // does, never at the field that holds it.
                Ty::Dyn(..) => false,
                Ty::Param(..) => true,
                // A slice counts too: `str` shows itself, so a `dyn Show`
                // may point at one.
                p => self.implements(p, *i, &env),
            }),
            _ => true,
        })
    }

    /// Whether a value of type `value` can be stored somewhere inside a value
    /// of type `place`: some reference of the value has a place of its type
    /// there. A `const` slice never goes where a slice that changes its
    /// elements is kept, so `text.append(s)` keeps nothing of `s`.
    pub fn can_keep(&self, place: &Ty, value: &Ty) -> bool {
        if self.holds_group(place) {
            return self.holds_refs(value);
        }
        let (mut slots, mut parts) = (Vec::new(), Vec::new());
        self.ref_atoms(place, &mut slots, &mut Vec::new());
        self.ref_atoms(value, &mut parts, &mut Vec::new());
        parts.iter().any(|v| {
            slots.iter().any(|s| match (s, v) {
                (Ty::Error, _) | (_, Ty::Error) => true,
                // A `ref dyn` may be any type, and keep anything.
                (Ty::Dyn(_, true), _) => true,
                (Ty::Slice(a, m), Ty::Slice(b, n)) => match m {
                    View::Const => a == b,
                    View::Mut | View::Text => a == b && m == n,
                },
                (Ty::Dyn(i, m), Ty::Dyn(j, n)) => i == j && (!m || *n),
                (Ty::Fn(a), Ty::Fn(b)) => a == b,
                _ => false,
            })
        })
    }

    /// Whether a copy of a value of the type must not be used in turns with
    /// the original: the value holds a `ref` that may change what it points
    /// to, or a `@cell` field, as the mark of an arena, which two
    /// copies would advance apart over the same block. Such a copy
    /// reborrows the original for writing.
    pub fn copy_reborrows(&self, ty: &Ty) -> bool {
        let mut atoms = Vec::new();
        self.ref_atoms(ty, &mut atoms, &mut Vec::new());
        atoms.iter().any(|t| match t {
            Ty::Dyn(_, true) => true,
            Ty::Fn(f) => self.may_reenter(f),
            _ => false,
        }) && !self.is_resource(ty)
            || self.writes_elsewhere(ty) && !self.is_resource(ty)
            || self.has_cell(ty, &mut Vec::new())
    }

    /// Whether something may be changed through a value of the type: it holds
    /// a slice or a `dyn` that changes what it points to, or a `@cell`.
    pub fn changes_through(&self, ty: &Ty) -> bool {
        let mut atoms = Vec::new();
        self.ref_atoms(ty, &mut atoms, &mut Vec::new());
        let slice = |t: &Ty| matches!(t, Ty::Slice(_, View::Mut));
        atoms.iter().any(slice) || self.copy_reborrows(ty)
    }

    /// Whether a call may receive the function that is called again, inside
    /// another function or behind a `dyn`: only one path to it is used at a
    /// time then, as the closure may change what it captured.
    pub fn may_reenter(&self, f: &FnTy) -> bool {
        let mut atoms = Vec::new();
        for (_, t) in &f.params {
            self.ref_atoms(t, &mut atoms, &mut Vec::new());
        }
        atoms
            .iter()
            .any(|t| matches!(t, Ty::Fn(_) | Ty::Dyn(..) | Ty::Error))
    }

    fn has_cell(&self, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(ty) {
            return false;
        }
        seen.push(ty.clone());
        match ty {
            Ty::Array(t, _) | Ty::Opt(t) => self.has_cell(t, seen),
            Ty::Struct(s) => {
                let fields = &self.structs[s.0].fields;
                self.is_arena(*s) || fields.iter().any(|f| self.has_cell(&f.ty, seen))
            }
            _ => false,
        }
    }

    /// Whether a struct is a block with the mark of what was given of it, in
    /// a `@cell`: a value that tasks share is no `ref struct`, and is used by
    /// all of them at once.
    pub fn is_arena(&self, s: StructId) -> bool {
        let info = &self.structs[s.0];
        info.is_ref && info.fields.iter().any(|f| f.cell)
    }

    /// Whether a value of the type reaches memory of its owner's caller
    /// that it may change: a slice that changes its elements, or a
    /// `ref dyn`. What is stored there, the caller sees (`E0508`).
    pub fn reaches_out(&self, ty: &Ty) -> bool {
        let mut atoms = Vec::new();
        self.ref_atoms(ty, &mut atoms, &mut Vec::new());
        atoms
            .iter()
            .any(|t| matches!(t, Ty::Slice(_, View::Mut) | Ty::Dyn(_, true)))
    }

    /// Whether the end of a value of the type reads memory it refers to: a
    /// collection with an allocator (`@release`) whose elements are
    /// resources, dropped one by one when it ends (R11).
    /// A value that holds such a collection, in a field, an array, an
    /// optional or a variant, reads it too.
    pub fn drops_through_refs(&self, ty: &Ty) -> bool {
        self.drops_through(ty, &mut Vec::new())
    }

    /// Whether a value of the type has to be given to a function of the type:
    /// one that declares `Linear`, or the result that may bring it
    /// (Chapter 24).
    pub fn is_linear(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Struct(s) => self.structs[s.0].linear,
            Ty::Res(t, _) => self.is_linear(t),
            _ => false,
        }
    }

    /// E0702: a template does not say what becomes of its values.
    pub fn linear_arg(&self, ty: &Ty, span: Span) -> Option<Diagnostic> {
        self.is_linear(ty).then(|| {
            let name = self.type_name(ty);
            Diagnostic::new(
                "E0702",
                span,
                format!("`{name}` cannot be given to a template"),
            )
            .label(format!("`{name}` declares `Linear`"))
            .note("a template may keep, replace or forget the values of its parameters")
        })
    }

    /// E0510: a value of the type is written where the compiler could not
    /// follow it.
    pub(super) fn linear_kept(&self, ty: &Ty, what: &str, span: Span) -> Option<Diagnostic> {
        self.is_linear(ty).then(|| {
            let name = self.type_name(ty);
            // The text of a pool writes the type of its values many times.
            let of_pool = |v: &&Span| v.file == span.file && v.lo == span.lo;
            let (what, span) = match self.pool_values.iter().find(of_pool) {
                Some(v) => ("a pool", *v),
                None => (what, span),
            };
            Diagnostic::new("E0510", span, format!("a `{name}` is not kept in {what}"))
                .label(format!("`{name}` declares `Linear`"))
                .help("keep it in a variable, or in a field of a struct that declares `Linear`")
        })
    }

    /// Whether a `drop` of the program runs at the end of a value of the type
    /// and may read what the value refers to.
    pub fn drop_reads_refs(&self, ty: &Ty) -> bool {
        let mut parts = vec![ty.clone()];
        self.owned_places(ty, &mut parts);
        parts
            .iter()
            .any(|t| matches!(t, Ty::Struct(s) if self.structs[s.0].drops) && self.refers(t))
    }

    /// Whether a value of the type may refer to something outside it.
    fn refers(&self, ty: &Ty) -> bool {
        let mut refs = Vec::new();
        self.outward_refs(ty, &mut refs, &mut Vec::new());
        !refs.is_empty()
    }

    fn drops_through(&self, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(ty) {
            return false;
        }
        seen.push(ty.clone());
        match ty {
            Ty::Array(t, _) | Ty::Opt(t) => self.drops_through(t, seen),
            Ty::Res(t, e) => self.drops_through(t, seen) || self.drops_through(e, seen),
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                info.release.is_some()
                    && info
                        .fields
                        .iter()
                        .any(|f| matches!(&f.ty, Ty::Slice(e, _) if self.is_resource(e)))
                    || info.drops && self.refers(ty)
                    || info.fields.iter().any(|f| self.drops_through(&f.ty, seen))
            }
            Ty::Enum(e) => self.enums[e.0]
                .variants
                .iter()
                .any(|v| v.fields.iter().any(|f| self.drops_through(&f.ty, seen))),
            _ => false,
        }
    }

    /// Whether the type is a resource, moved and never copied (Chapter 6).
    pub fn is_resource(&self, ty: &Ty) -> bool {
        self.any_part(ty, &mut Vec::new(), &|t| match t {
            // Inside a template, a `T` may be a resource (Chapter 18),
            // unless it is bound by `Copy`.
            Ty::Param(t, i) => !self.templates.get(*t).is_some_and(|tp| {
                tp.params.get(*i).is_some_and(|p| {
                    p.bounds
                        .contains(&crate::ifaces::core_id(crate::ifaces::Core::Copy))
                }) || self.copies.borrow().contains(&(*t, *i))
            }),
            Ty::File => true,
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                let shared = !info.is_ref && info.fields.iter().any(|f| f.cell);
                info.release.is_some() || info.kept.is_some() || info.drops || info.linear || shared
            }
            _ => false,
        })
    }
}

impl Sigs {
    /// The tests of the program, in the order they are written, each with its
    /// full name: the module's, a dot and the function's (Chapter 20).
    pub fn tests(&self) -> Vec<(usize, String)> {
        self.fns
            .all()
            .filter(|(_, f)| {
                !self.left_out.contains(&f.module)
                    && f.test.is_some()
                    && crate::modules::is_own(self.modules[f.module].package)
            })
            .map(|(id, f)| {
                let name = crate::docs::test_name(&f.name).unwrap_or_else(|| f.name.clone());
                (id, format!("{}.{name}", self.modules[f.module].key))
            })
            .collect()
    }
}
