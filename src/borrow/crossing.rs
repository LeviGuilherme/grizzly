//! What goes from one task to another (Chapter 26). The rules are the ones
//! of the references; this says where the references are:
//!
//! - A group keeps what its tasks were given until `join`, and also the
//!   pools they use, which no argument names.
//! - Who may ask an arena for memory writes in it, also through a list that
//!   grows there, so two tasks never reach one (`E0501`).
//! - A group made with an allocator asks it for memory at each new task, so
//!   nobody else reaches it until `join`.
//! - A channel, and each of its ends, keeps what the values sent refer to. A
//!   function that has only the end cannot send a reference to a variable of
//!   its own (`E0504`).

use super::*;
use crate::sigs::GenArg;

/// What a value lets who has it do to the allocator inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Asks {
    Nothing,
    /// Nobody knows: a value read behind a `dyn` or a `fn`.
    Hidden,
    Memory,
}

/// What a call received, as `Checker::call` found it.
pub(super) struct Received<'a> {
    pub args: &'a [TExpr],
    /// The places lent with `&`, and what each argument refers to: without
    /// the place itself, and with it.
    pub whole: &'a [Option<Place>],
    pub given: &'a mut [Held],
    pub full: &'a mut [Held],
    pub pools: Vec<(Place, bool)>,
    pub at: Span,
}

/// The type of an argument, or of the place it lends.
fn own_type(e: &TExpr) -> &Ty {
    match &e.kind {
        TExprKind::Borrow(b) | TExprKind::ToDyn(b) => &b.ty,
        _ => &e.ty,
    }
}

impl Checker<'_> {
    /// The type of the values of a `Sender` or a `Channel`, and whether it is
    /// a channel.
    fn channel_of(&self, ty: &Ty) -> Option<(Ty, bool)> {
        let Ty::Struct(s) = ty else { return None };
        let info = &self.sigs.structs[s.0];
        if self.sigs.modules[info.module].key != "std.sync" {
            return None;
        }
        let inst = &self.sigs.instances[info.inst?];
        let name = crate::modules::plain_name(&self.sigs.templates[inst.template].name);
        match (name, inst.args.first()?) {
            ("Sender", GenArg::Ty(t)) => Some((t.clone(), false)),
            ("Channel", GenArg::Ty(t)) => Some((t.clone(), true)),
            _ => None,
        }
    }

    /// The types of the references that can be sent through a value.
    fn sends(&self, ty: &Ty, seen: &mut Vec<Ty>, out: &mut Vec<Ty>) {
        if let Some((t, _)) = self.channel_of(ty) {
            if self.holds_refs(&t) && !out.contains(&t) {
                out.push(t);
            }
            return;
        }
        match ty {
            Ty::Array(t, _) | Ty::Opt(t) | Ty::Ref(t, _) | Ty::Slice(t, _) => {
                self.sends(t, seen, out);
            }
            Ty::Res(t, e) => {
                self.sends(t, seen, out);
                self.sends(e, seen, out);
            }
            Ty::Struct(_) | Ty::Enum(_) if seen.contains(ty) => {}
            Ty::Struct(s) => {
                seen.push(ty.clone());
                for f in &self.sigs.structs[s.0].fields {
                    self.sends(&f.ty, seen, out);
                }
            }
            Ty::Enum(e) => {
                seen.push(ty.clone());
                for f in self.sigs.enums[e.0].variants.iter().flat_map(|v| &v.fields) {
                    self.sends(&f.ty, seen, out);
                }
            }
            _ => {}
        }
    }

    /// Whether who has a value of the type may ask an allocator for memory.
    /// A list that is only read (`write` is false) does not grow.
    fn asks(&self, ty: &Ty, write: bool, seen: &mut Vec<(Ty, bool)>) -> Asks {
        match ty {
            Ty::Array(t, _) | Ty::Opt(t) => self.asks(t, write, seen),
            Ty::Ref(t, w) => self.asks(t, write && *w, seen),
            Ty::Slice(t, v) => self.asks(t, write && *v == View::Mut, seen),
            Ty::Res(t, e) => self.asks(t, write, seen).max(self.asks(e, write, seen)),
            Ty::Dyn(i, w) => {
                let info = &self.sigs.ifaces[*i];
                let std = info.module.map(|m| self.sigs.modules[m].key.as_str());
                if std == Some("std.mem") || write && *w {
                    Asks::Memory
                } else {
                    Asks::Hidden
                }
            }
            Ty::Fn(_) | Ty::Param(..) => Asks::Hidden,
            Ty::Struct(_) | Ty::Enum(_) if seen.contains(&(ty.clone(), write)) => Asks::Nothing,
            Ty::Struct(s) => {
                seen.push((ty.clone(), write));
                let info = &self.sigs.structs[s.0];
                if self.sigs.is_arena(*s) {
                    return Asks::Memory;
                }
                // What a lock protects changes in the task that has it.
                let write = write
                    || self
                        .sigs
                        .shared_type(ty)
                        .is_some_and(|t| matches!(t.0, "Mutex" | "Critical"));
                let std = crate::modules::is_std(&self.sigs.modules[info.module].key);
                if info.own_blocks || std && !write && info.closure.is_none() {
                    return Asks::Nothing;
                }
                let fields = info.fields.iter();
                fields
                    .map(|f| self.asks(&f.ty, write, seen))
                    .max()
                    .unwrap_or(Asks::Nothing)
            }
            Ty::Enum(e) => {
                seen.push((ty.clone(), write));
                let fields = self.sigs.enums[e.0].variants.iter().flat_map(|v| &v.fields);
                fields
                    .map(|f| self.asks(&f.ty, write, seen))
                    .max()
                    .unwrap_or(Asks::Nothing)
            }
            _ => Asks::Nothing,
        }
    }

    fn place_type(&self, p: &Place) -> Ty {
        let mut ty = self.f.locals[p.root].ty.clone();
        for &i in &p.path {
            while let Ty::Array(t, _) | Ty::Opt(t) = ty {
                ty = *t;
            }
            ty = match &ty {
                Ty::Struct(s) => self.sigs.structs[s.0].fields[i].ty.clone(),
                _ => return ty,
            };
        }
        ty
    }

    /// Whether the caller has the place, and may have given it twice.
    fn callers_own(&self, l: &Loan) -> bool {
        let root = &self.f.locals[l.place.root];
        l.external || root.by_ref && !root.pool
    }

    /// Whether a loan is of an allocator that changes when it is asked.
    fn lends_memory(&self, l: &Loan, asks: Asks) -> bool {
        let ty = self.place_type(&l.place);
        match l.external {
            // What a parameter refers to has no place here.
            true => asks == Asks::Memory && self.asks(&ty, true, &mut Vec::new()) == Asks::Memory,
            false => self.sigs.owns_cell(&ty),
        }
    }

    /// The variables with a group whose tasks may still run after this step.
    fn groups<'s>(&self, st: &'s State) -> Vec<(LocalId, &'s Held)> {
        let live = &self.live_out[self.step];
        st.loans
            .iter()
            .filter(|(h, _)| self.sigs.holds_group(&self.f.locals[**h].ty))
            .filter(|(h, _)| live.contains_key(h) || self.runs_after(**h))
            .map(|(h, held)| (*h, held))
            .collect()
    }

    /// A group of the caller: its tasks still run when the function returns.
    pub(super) fn runs_after(&self, h: LocalId) -> bool {
        let l = &self.f.locals[h];
        l.by_ref && self.sigs.holds_group(&l.ty)
    }

    /// What the call gives to the tasks of a group, and what it sends.
    pub(super) fn crossing(&mut self, mut r: Received<'_>, select: bool, st: &mut State) {
        if let (true, Some(a)) = (select, r.args.first()) {
            r.at = a.span;
        }
        self.ask_twice(&r, st);
        self.give_group(r, select, st);
    }

    /// `E0501` for an allocator that a task may ask at the same time.
    fn ask_twice(&mut self, r: &Received<'_>, st: &State) {
        if !self.report {
            return;
        }
        let groups = self.groups(st);
        if groups.is_empty() {
            return;
        }
        for (a, full) in r.args.iter().zip(&*r.full) {
            let ty = own_type(a);
            if self.sigs.holds_group(ty) {
                continue;
            }
            let asks = self.asks(ty, true, &mut Vec::new());
            if asks == Asks::Nothing {
                continue;
            }
            for (_, l) in full.iter().filter(|(_, l)| self.lends_memory(l, asks)) {
                let hit = groups.iter().find_map(|(h, held)| {
                    let same = |k: &Loan| {
                        k.write
                            && self.lends_memory(k, Asks::Memory)
                            && (k.place.overlaps(&l.place)
                                || self.callers_own(k) && self.callers_own(l))
                    };
                    held.iter()
                        .find(|(_, k)| !k.part && same(k))
                        .map(|(_, k)| (*h, k))
                });
                let Some((h, k)) = hit else { continue };
                let told =
                    self.diags.list.iter().any(|d| {
                        d.code == "E0501" && d.span.lo >= a.span.lo && d.span.hi <= a.span.hi
                    });
                if told {
                    break;
                }
                let (mine, other) = (self.place_name(&l.place), self.place_name(&k.place));
                let d = Diagnostic::new(
                    "E0501",
                    a.span,
                    match k.place.overlaps(&l.place) {
                        true => format!("`{mine}` is used for writing by two tasks at the same time"),
                        false => format!("`{mine}` and `{other}` may ask the same arena for memory, in two tasks"),
                    },
                )
                .label("second use, while the first task runs")
                .note(format!(
                    "a task of `{}`, made on line {}, uses `{other}`",
                    self.name(h),
                    self.line(k.since)
                ))
                .note("handing out memory changes the arena")
                .help("give each task its own arena, or use `mem.heap`");
                self.push(d);
                break;
            }
        }
    }

    /// A group made with an allocator asks it at each task: what the group
    /// refers to is lent to change.
    pub(super) fn made_group(&self, held: Held) -> Held {
        let ask = |(p, mut l): (Vec<usize>, Loan)| {
            l.write |= self.lends_memory(&l, Asks::Memory);
            (p, l)
        };
        held.into_iter().map(ask).collect()
    }

    fn give_group(&mut self, r: Received<'_>, select: bool, st: &mut State) {
        let group = r
            .args
            .iter()
            .position(|a| matches!(&a.kind, TExprKind::Borrow(b) if self.sigs.holds_group(&b.ty)));
        if let Some(k) = group {
            for (j, a) in r.args.iter().enumerate().filter(|(j, _)| *j != k) {
                let asks = self.asks(own_type(a), true, &mut Vec::new());
                if asks == Asks::Nothing {
                    continue;
                }
                for held in [&mut r.given[j], &mut r.full[j]] {
                    *held = std::mem::take(held)
                        .into_iter()
                        .map(|(p, mut l)| {
                            l.write |= self.lends_memory(&l, asks);
                            (p, l)
                        })
                        .collect();
                }
            }
            if let Some(root) = Self::dest_root(&r.args[k]) {
                let kept = pool_loans(&r.pools, r.at);
                if !kept.is_empty() {
                    self.store_into(st, root, kept, None, r.at);
                }
            }
        }
        for k in 0..r.args.len() {
            // A `select` gives the state inside the end.
            let end = match (&r.args[k].kind, select) {
                (TExprKind::Field(b, _), true) => &b.ty,
                _ => own_type(&r.args[k]),
            };
            let mut sent = Vec::new();
            self.sends(end, &mut Vec::new(), &mut sent);
            for t in sent {
                self.sent(&t, k, &r, select, st);
            }
        }
    }

    /// A call that may send values of type `t` through argument `k`: the
    /// channel keeps what the arguments refer to, if a `t` can.
    fn sent(&mut self, t: &Ty, k: usize, r: &Received<'_>, select: bool, st: &mut State) {
        let is_channel = |c: &Self, l: &Loan| c.channel_of(&c.place_type(&l.place)).is_some();
        // The end of a channel of a module, by its name or from a function
        // that gave it with nothing of the caller.
        let is_global = |c: &Self, l: &Loan| c.f.locals[l.place.root].global;
        let lasts = r.full[k].iter().any(|(_, l)| is_global(self, l))
            || !r.full[k].iter().any(|(_, l)| {
                l.external && !l.part || is_channel(self, l) || self.f.locals[l.place.root].by_ref
            });
        let asks = self.asks(t, true, &mut Vec::new());
        let mut kept: Vec<(Loan, Span)> = Vec::new();
        for (j, held) in r.full.iter().enumerate() {
            if select && j != k + 1 {
                continue;
            }
            for (_, l) in held {
                // The place of a value sent by a `select` is only where it
                // waits.
                let waits = select && r.whole[j].as_ref() == Some(&l.place);
                if l.part || l.external && !lasts || waits || is_channel(self, l) {
                    continue;
                }
                // What a parameter refers to has no place here.
                let ty = self.place_type(&l.place);
                if l.external && self.holds_refs(&ty) || self.sigs.can_point_into(t, &ty) {
                    let mut l = l.clone();
                    // Who receives a list grows it in the arena it came from.
                    l.write |= self.lends_memory(&l, asks);
                    kept.push((l, r.args[j].span));
                }
            }
        }
        if kept.is_empty() {
            return;
        }
        if lasts {
            let (l, at) = &kept[0];
            let origin = self.place_name(&l.place);
            let d = Diagnostic::new(
                "E0504",
                *at,
                format!("a reference to `{origin}` is sent through a channel of the module"),
            )
            .label(format!("this refers to `{origin}`"))
            .note("the channel lasts as long as the program, and so does what is in it")
            .help("send the value itself, as a `Text<N>` in place of a `str`");
            self.push(d);
            return;
        }
        let channels: Vec<Place> = r.full[k]
            .iter()
            .filter(|(_, l)| !self.callers_own(l) && is_channel(self, l))
            .map(|(_, l)| l.place.clone())
            .collect();
        if channels.is_empty() {
            for (l, at) in kept {
                let root = &self.f.locals[l.place.root];
                if root.by_ref && !root.pool {
                    continue;
                }
                let origin = self.place_name(&l.place);
                let d = Diagnostic::new(
                    "E0504",
                    at,
                    format!(
                        "a reference to `{origin}` is sent through a channel that lasts longer"
                    ),
                )
                .label(format!("this refers to `{origin}`"))
                .note("another task would read memory that no longer exists")
                .help("send the value itself, as a `Text<N>` in place of a `str`");
                self.push(d);
                return;
            }
            return;
        }
        let kept: Held = kept.into_iter().map(|(l, _)| (Vec::new(), l)).collect();
        let mut roots: BTreeSet<LocalId> = channels.iter().map(|c| c.root).collect();
        for (h, held) in &st.loans {
            if held
                .iter()
                .any(|(_, l)| channels.iter().any(|c| c.overlaps(&l.place)))
            {
                roots.insert(*h);
            }
        }
        for root in roots {
            self.store_into(st, root, kept.clone(), None, r.at);
        }
    }

    /// Of a channel that keeps what ended, its ends and the groups that use
    /// them say nothing more.
    pub(super) fn told_by_channel(&self, found: &mut Vec<(LocalId, Loan, LocalId, (u32, u32))>) {
        let is_channel = |h: LocalId| self.channel_of(&self.f.locals[h].ty).is_some_and(|c| c.1);
        let told: Vec<LocalId> = found
            .iter()
            .filter(|f| is_channel(f.0))
            .map(|f| f.2)
            .collect();
        found.retain(|(h, l, bottom, _)| {
            is_channel(*h) || !told.contains(bottom) || !is_channel(l.place.root)
        });
    }

    /// What a value taken out of a channel refers to: what the ends keep, and
    /// never the channel.
    pub(super) fn received(&self, held: Held) -> Held {
        held.into_iter()
            .filter(|(_, l)| self.channel_of(&self.place_type(&l.place)).is_none())
            .collect()
    }

    /// Whether a function takes values out of a channel.
    pub(super) fn is_receive(&self, f: usize) -> bool {
        let info = &self.sigs.fns[f];
        self.sigs.modules[info.module].key == "std.sync"
            && matches!(info.name.as_str(), "receive" | "try_receive" | "next")
    }

    /// The value that arrives in `held`, from a call of the runtime.
    pub(super) fn arrives(&mut self, state: &TExpr, held: &TExpr, st: &mut State) {
        let (Some(from), Some(root)) = (place_of(state), Self::dest_root(held)) else {
            return;
        };
        let kept: Held = self.received(self.held_at(st, &from));
        if !kept.is_empty() {
            self.store_into(st, root, kept, None, held.span);
        }
    }
}

/// The pools a task uses, as references the group keeps.
pub(super) fn pool_loans(pools: &[(Place, bool)], at: Span) -> Held {
    let loan = |(place, write): &(Place, bool)| Loan {
        place: place.clone(),
        write: *write,
        external: false,
        part: false,
        since: (at.lo, at.hi),
    };
    pools.iter().map(|p| (Vec::new(), loan(p))).collect()
}
