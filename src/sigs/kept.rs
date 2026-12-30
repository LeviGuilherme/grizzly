//! `Closure<F, N>` of `std.closure`, a closure that is kept with what it
//! carries (Chapter 22): how many bytes that takes, and the `auto` that
//! leaves the counting to the compiler.

use super::*;
use crate::types::FloatTy;

/// What a `Closure<F, N>` is.
#[derive(Debug, Clone)]
pub struct Kept {
    pub sig: FnTy,
    /// `N`, or none in a template that does not know it.
    pub room: Option<u64>,
}

/// The `Closure<F, auto>` a function gives, by the place of its type and the
/// arguments of the instance the function is.
pub type AutoKey = (Span, Vec<GenArg>);

/// What the bodies of functions said of their `Closure<F, auto>`.
#[derive(Default)]
pub struct Autos {
    /// The bytes counted so far; none when a template does not know them.
    pub counted: HashMap<AutoKey, Option<u64>>,
    /// The ones nothing was counted for.
    pub missing: Vec<Span>,
}

impl Sigs {
    /// The `eq` a struct declares, or an `extend` gives it, for `Eq`.
    pub fn own_eq(&self, ty: &Ty) -> Option<usize> {
        let eq = crate::ifaces::core_id(crate::ifaces::Core::Eq);
        let declared = match ty {
            Ty::Struct(s) => self.structs[s.0].ifaces.iter().any(|d| d.iface == eq),
            _ => false,
        } || self.extends.iter().any(|x| x.ty == *ty && x.iface == eq);
        if !declared {
            return None;
        }
        let f = self.method_of(ty, "eq")?;
        (self.fns[f].params.len() == 2 && self.fns[f].unmet.is_none()).then_some(f)
    }

    /// `Closure<F, N>` for the arguments of an instance of a template, when
    /// it is the one of `std.closure`.
    pub(super) fn kept_args(&self, t: usize, args: &[GenArg]) -> Option<Kept> {
        match (self.templates[t].kept, args) {
            (true, [GenArg::Ty(Ty::Fn(f)), GenArg::Val(n)]) => Some(Kept {
                sig: (**f).clone(),
                room: n.map(|n| u64::try_from(n).unwrap_or(0)),
            }),
            _ => None,
        }
    }

    /// What a type is as a `Closure<F, N>`.
    pub fn kept(&self, ty: &Ty) -> Option<&Kept> {
        match ty {
            Ty::Struct(s) => self.structs[s.0].kept.as_ref(),
            _ => None,
        }
    }

    /// The `Closure<F, auto>` written in a type, alone or as what a `?` or a
    /// `!E` may hold, with its template.
    pub fn auto_kept<'t>(&self, module: usize, te: &'t TypeExpr) -> Option<(usize, &'t TypeExpr)> {
        match &te.kind {
            TypeKind::Opt(x) | TypeKind::Res(x, _) => self.auto_kept(module, x),
            TypeKind::Generic(m, name, args) => {
                let (_, last) = (args.first()?, args.get(1)?);
                if !matches!(&last.kind, TypeKind::Named(None, n) if n == "auto") {
                    return None;
                }
                let m = match m {
                    None => module,
                    Some(m) => match self.modules[module].imports.get(m) {
                        Some(Target::Module(other)) => *other,
                        _ => return None,
                    },
                };
                match self.lookup_form(m, name, args.len()) {
                    Some(ItemRef::Template(t)) if self.templates[t].kept => Some((t, te)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The bytes a value takes in the program, and the multiple it starts
    /// at, as C lays it out where an address has 64 bits. None when a
    /// parameter of a template decides it.
    pub fn layout(&self, ty: &Ty) -> Option<(u64, u64)> {
        let bytes = |n: u64| Some((n, n));
        // The fields one after the other, each where its type may start.
        let run = |parts: &mut dyn Iterator<Item = Option<(u64, u64)>>| {
            let (mut size, mut align) = (0u64, 1u64);
            for p in parts {
                let (s, a) = p?;
                size = size.next_multiple_of(a).saturating_add(s);
                align = align.max(a);
            }
            Some((size.next_multiple_of(align), align))
        };
        match ty {
            Ty::Int(i) => bytes(u64::from(i.bits()) / 8),
            Ty::Float(FloatTy::F32) => bytes(4),
            Ty::Float(FloatTy::F64) => bytes(8),
            Ty::Ranged(r) => self.layout(&Ty::Int(self.ranges[r.0].base)),
            Ty::Bool => bytes(1),
            Ty::Rune => bytes(4),
            Ty::File | Ty::Ref(..) => bytes(8),
            Ty::Slice(..) | Ty::Dyn(..) | Ty::Fn(_) => Some((16, 8)),
            Ty::Array(t, n) => {
                let (s, a) = self.layout(t)?;
                (!crate::types::is_unknown_len(*n)).then(|| (s.saturating_mul(*n), a))
            }
            Ty::Struct(s) => {
                let info = &self.structs[s.0];
                if let Some(k) = &info.kept {
                    return Some((k.room?.max(1).next_multiple_of(8).saturating_add(16), 8));
                }
                // C has no empty struct.
                if info.fields.is_empty() {
                    return bytes(1);
                }
                run(&mut info.fields.iter().map(|f| self.layout(&f.ty)))
            }
            Ty::Enum(e) => {
                let info = &self.enums[e.0];
                let tag = self.layout(&Ty::Int(info.tag_ty()))?;
                if !info.has_data() {
                    return Some(tag);
                }
                let (mut size, mut align) = (0, 1);
                for v in &info.variants {
                    let (s, a) = run(&mut v.fields.iter().map(|f| self.layout(&f.ty)))?;
                    (size, align) = (size.max(s), align.max(a));
                }
                let data = (size.next_multiple_of(align), align);
                run(&mut [Some(tag), Some(data)].into_iter())
            }
            Ty::Opt(t) if t.is_slice() || matches!(**t, Ty::Ref(..)) => self.layout(t),
            Ty::Opt(t) => run(&mut [bytes(1), self.layout(t)].into_iter()),
            Ty::Res(t, e) => {
                let (mut size, mut align) = self.layout(e)?;
                if **t != Ty::Void {
                    let (s, a) = self.layout(t)?;
                    (size, align) = (size.max(s), align.max(a));
                }
                let data = (size.next_multiple_of(align), align);
                run(&mut [bytes(1), Some(data)].into_iter())
            }
            Ty::Void | Ty::Param(..) | Ty::Error => None,
        }
    }

    /// The bytes a closure carries: none of its own when it carries nothing.
    pub fn carried_size(&self, ty: &Ty) -> Option<u64> {
        match ty {
            Ty::Struct(s) if self.structs[s.0].fields.is_empty() => Some(0),
            _ => self.layout(ty).map(|(s, _)| s),
        }
    }

    /// The body of the function of `key` gives a closure of `size` bytes: its
    /// `auto` is the largest one.
    pub fn count_auto(&self, key: &AutoKey, size: Option<u64>) {
        let mut autos = self.autos.borrow_mut();
        let have = autos.counted.entry(key.clone()).or_insert(Some(0));
        *have = match (*have, size) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        };
    }
}

/// The type of a result with the number the compiler counted in the place of
/// `auto`. None, and nothing said yet, until the body is checked.
pub(super) fn counted_result(
    sigs: &Sigs,
    (module, owner, env): (usize, Option<&Ty>, &Env),
    f: &ast::FnDecl,
    diags: &mut Diags,
) -> Option<Ty> {
    let (t, te) = sigs.auto_kept(module, &f.ret)?;
    let TypeKind::Generic(_, _, targs) = &te.kind else {
        return None;
    };
    let key = (f.ret.span, env.args.clone());
    let counted = sigs.autos.borrow().counted.get(&key).copied();
    let Some(size) = counted else {
        sigs.autos.borrow_mut().missing.push(targs[1].span);
        return Some(Ty::Error);
    };
    let fun = resolve_type(sigs, module, owner, env, &targs[0], false, diags);
    if let (true, Some(n)) = (f.is_pub, size) {
        let shown = format!("Closure<{}, {n}>", sigs.type_name(&fun));
        diags.push(
            Diagnostic::new(
                "E0216",
                targs[1].span,
                "a public item needs its size written",
            )
            .label(format!("the compiler would use {n} here"))
            .help(format!("write `{shown}`")),
        );
    }
    if fun.is_error() {
        return Some(Ty::Error);
    }
    let made = sigs.instance(
        t,
        &[GenArg::Ty(fun), GenArg::Val(size.map(i128::from))],
        te.span,
    );
    let Some(sid) = made.and_then(|i| sigs.instances[i].sid) else {
        return Some(Ty::Error);
    };
    Some(around(
        sigs,
        (module, owner, env),
        &f.ret,
        Ty::Struct(sid),
        diags,
    ))
}

/// The type `te` with `inner` where it names the `Closure<F, auto>`.
fn around(
    sigs: &Sigs,
    at: (usize, Option<&Ty>, &Env),
    te: &TypeExpr,
    inner: Ty,
    diags: &mut Diags,
) -> Ty {
    match &te.kind {
        TypeKind::Opt(x) => Ty::Opt(Box::new(around(sigs, at, x, inner, diags))),
        TypeKind::Res(x, e) => {
            let ok = around(sigs, at, x, inner, diags);
            let err = resolve_type(sigs, at.0, at.1, at.2, e, false, diags);
            if err.is_error() {
                return Ty::Error;
            }
            Ty::Res(Box::new(ok), Box::new(err))
        }
        _ => inner,
    }
}
