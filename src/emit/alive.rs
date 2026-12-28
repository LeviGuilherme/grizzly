//! What a task owns, listed for the trap that may end only the task (Chapter
//! 26, ADR-0062). Only a program with `task.supervised()` has it.
//!
//! Each value that has to end enters the list when it gets a place, and
//! leaves it when its block ends. What moved away left zeros, and to end
//! zeros does nothing, so a move does not touch the list. A `defer` enters it
//! too, as a function of the variables it uses.

use super::*;

/// What the header has before the runtime.
pub(super) const SUPERVISED: &str = "#define GRZ_SUPERVISED 1\n";

/// For each type that owns something, the function that ends a value of it
/// when its task failed.
pub(super) fn ends_of_values(header: &str) -> String {
    let mut out = String::new();
    let names = header
        .lines()
        .filter(|l| l.ends_with('}'))
        .filter_map(|l| l.strip_prefix("static inline void grz_drop_"))
        .filter_map(|l| l.split('(').next());
    for t in names.chain(["grz_file"]) {
        let _ = writeln!(
            out,
            "static inline void grz_end_{t}(void *x) {{ grz_drop_{t}(x); }}"
        );
    }
    out
}

/// Whether giving memory back may run code of the program.
pub(super) fn loud(sigs: &Sigs, fns: &[TFn]) -> bool {
    let own = |ty: &Ty| {
        !matches!(ty, Ty::Struct(s)
            if crate::modules::is_std(&sigs.modules[sigs.structs[s.0].module].key))
    };
    fns.iter()
        .flat_map(|f| &f.dyn_uses)
        .any(|(ty, i)| sigs.is_mem_allocator(*i) && own(ty))
}

/// Whether computing an expression may be a trap.
fn may_trap(e: &TExpr) -> bool {
    match &e.kind {
        TExprKind::Int(_)
        | TExprKind::Float(_)
        | TExprKind::Bool(_)
        | TExprKind::Local(_)
        | TExprKind::Str(_)
        | TExprKind::Global(_)
        | TExprKind::Move(_)
        | TExprKind::Zero
        | TExprKind::NoneValue
        | TExprKind::OkVoid => false,
        TExprKind::Field(x, _)
        | TExprKind::Len(x)
        | TExprKind::Borrow(x)
        | TExprKind::ToDyn(x)
        | TExprKind::Widen(x)
        | TExprKind::EnumNumber(x)
        | TExprKind::Take(x)
        | TExprKind::WrapSome(x)
        | TExprKind::WrapOk(x)
        | TExprKind::WrapErr(x) => may_trap(x),
        TExprKind::InitStruct(_, fs) => fs.iter().any(|(_, x)| may_trap(x)),
        TExprKind::InitArray(xs) | TExprKind::EnumValue(_, _, xs) => xs.iter().any(may_trap),
        _ => true,
    }
}

/// The variables that a list of statements declares.
fn declared(stmts: &[TStmt], out: &mut Vec<LocalId>) {
    for s in stmts {
        match s {
            TStmt::Let(id, ..) => out.push(*id),
            TStmt::Hold(ids, _) => out.extend(ids),
            TStmt::For { var, body, .. } | TStmt::ForEach { var, body, .. } => {
                out.push(*var);
                declared(body, out);
            }
            TStmt::If(_, a, b, _) => {
                declared(a, out);
                declared(b, out);
            }
            TStmt::While(_, b, _) | TStmt::Block(b, _) => declared(b, out),
            TStmt::Switch { cases, .. } => {
                for c in cases {
                    c.pats.iter().for_each(|p| p.binds(out));
                    declared(&c.body, out);
                }
            }
            TStmt::Defer(inner, _) => declared(std::slice::from_ref(inner), out),
            _ => {}
        }
    }
    // The blocks inside the expressions, and the names of an `is`.
    each_expr(stmts, &mut |e| match &e.kind {
        TExprKind::Is(_, p) => p.binds(out),
        TExprKind::OrElseBlock(_, b) | TExprKind::TryElseBlock(_, b) => declared(b, out),
        _ => {}
    });
}

/// The variables from outside that a statement uses.
fn used(s: &TStmt) -> Vec<LocalId> {
    let list = std::slice::from_ref(s);
    let mut inside = Vec::new();
    declared(list, &mut inside);
    let mut out = Vec::new();
    let mut see = |id: LocalId| {
        if !inside.contains(&id) && !out.contains(&id) {
            out.push(id);
        }
    };
    each_expr(list, &mut |e| match &e.kind {
        TExprKind::Local(id) | TExprKind::Move(id) | TExprKind::Stored(id, _) => see(*id),
        _ => {}
    });
    out
}

impl FnEmitter<'_> {
    /// The variable `name` owns a value until its block ends.
    pub(super) fn own(&mut self, name: String, ty: &Ty) {
        let last = self.scopes.len() - 1;
        let node = self.alive(&name, ty);
        self.scopes[last].1.push(Exit::Drop(name, ty.clone(), node));
    }

    /// Puts the value of a place in the list. The variable of C that has it
    /// there, when the program has a list.
    pub(super) fn alive(&mut self, place: &str, ty: &Ty) -> Option<String> {
        // A group ends in the runtime, with the task that made it.
        if !self.sites.live || self.sigs.is_task_group(ty) {
            return None;
        }
        let node = self.fresh("live");
        let t = c_type(self.sigs, ty);
        self.line(&format!("GRZ_LIVE({node}, grz_end_{t}, &{place});"));
        Some(node)
    }

    /// Takes from the list everything from `node` on.
    pub(super) fn gone(&mut self, node: Option<String>) {
        if let Some(node) = node {
            self.line(&format!("GRZ_GONE({node});"));
        }
    }

    /// Whether `e` may leave the statement half way, or end the task.
    pub(super) fn stops(&self, e: &TExpr) -> bool {
        may_leave(e) || (self.sites.live && may_trap(e))
    }

    /// Whether ending a value may be a trap: it runs code of the program.
    pub(super) fn end_may_trap(&self, ty: &Ty) -> bool {
        self.sites.loud
            || self.sigs.owned_parts(ty).iter().any(|t| match t {
                Ty::Struct(s) => {
                    let info = &self.sigs.structs[s.0];
                    let release = info.release.as_ref().and_then(|n| info.fns.get(n));
                    let drop = info.fns.get("drop").filter(|_| info.drops);
                    info.kept.is_some()
                        || info.closure.is_some()
                        || release
                            .into_iter()
                            .chain(drop)
                            .any(|f| !self.sigs.in_library(*f))
                }
                _ => false,
            })
    }

    /// Whether to list a value while the one in its place ends.
    pub(super) fn over_end(&self, value: &TExpr, old: &Ty) -> bool {
        self.sites.live
            && self.sigs.is_resource(&value.ty)
            && !owns_nothing(value)
            && self.end_may_trap(old)
    }

    /// Whether to list the value a `return` gives while the blocks end.
    pub(super) fn over_blocks(&self, value: &TExpr) -> bool {
        self.sites.live
            && self.sigs.is_resource(&value.ty)
            && !owns_nothing(value)
            && self.scopes.iter().flat_map(|s| &s.1).any(|e| match e {
                Exit::Drop(_, ty, _) | Exit::Part(_, ty, _) => self.end_may_trap(ty),
                Exit::Defer(..) => true,
            })
    }

    /// Puts a `defer` in the list: a function of its own, which receives the
    /// addresses of the variables it uses.
    pub(super) fn deferred(&mut self, s: &TStmt) -> Option<String> {
        if !self.sites.live {
            return None;
        }
        let ids = used(s);
        let n = self.fresh("later");
        let name = format!("{n}_{}", self.sigs.fns[self.f.id].c_name);
        let mut f = self.f.clone();
        let (mut fields, mut from) = (String::new(), Vec::new());
        for id in ids {
            let l = self.local(id).clone();
            if l.global || l.pool {
                continue;
            }
            let t = self.local_type(&l);
            let _ = writeln!(fields, "    {t} *{};", l.c_name);
            from.push(format!("({t} *)&{}", l.c_name));
            f.locals[id].c_name = format!("(*grz_e->{})", l.c_name);
        }
        let mut first = String::new();
        if self.here {
            fields += "    grz_site_t grz_here;\n";
            from.push("grz_here".into());
            first += "    grz_site_t grz_here = grz_e->grz_here;\n    (void)grz_here;\n";
        }
        if from.is_empty() {
            fields += "    char grz_none;\n";
            from.push("0".into());
        }
        let mut e = FnEmitter::new(self.sigs, &f, self.sources, self.sites, self.at.clone());
        e.here = self.here;
        e.stmt(s);
        let (before, body) = (e.before, e.out);
        self.before += &before;
        let _ = write!(
            self.before,
            "struct {name} {{\n{fields}}};\nstatic void {name}_run(void *grz_x) {{\n    struct {name} *grz_e = grz_x;\n    (void)grz_e;\n{first}{body}}}\n"
        );
        self.line(&format!("struct {name} {n} = {{ {} }};", from.join(", ")));
        let node = self.fresh("live");
        self.line(&format!("GRZ_LIVE({node}, {name}_run, &{n});"));
        Some(node)
    }

    /// The value of a variable that moves, one field at a time: the C
    /// compiler wrote them one at a time, and to read them back together
    /// waits for all of those writes.
    pub(super) fn move_out(&mut self, l: &Local) -> Option<String> {
        let Ty::Struct(s) = &l.ty else { return None };
        if !self.sites.live {
            return None;
        }
        let t = self.fresh("t");
        let (ct, from) = (c_type(self.sigs, &l.ty), &l.c_name);
        self.line(&format!("{ct} {t};"));
        if self.sigs.structs[s.0].drops || self.sigs.kept(&l.ty).is_some() {
            self.line(&format!("{t} = {from};"));
            return Some(t);
        }
        let mut parts = Vec::new();
        for f in &self.sigs.structs[s.0].fields {
            let n = c_ident(&f.name);
            let more: &[&str] = match f.ty {
                Ty::Slice(..) => &[".ptr", ".len"],
                Ty::Dyn(..) => &[".self", ".vt"],
                _ => &[""],
            };
            parts.extend(more.iter().map(|m| format!("{n}{m}")));
        }
        for p in &parts {
            self.line(&format!("{t}.{p} = {from}.{p};"));
        }
        if parts.is_empty() {
            self.line(&format!("{t} = {from};"));
        }
        Some(t)
    }
}
