//! Interfaces with parameters, as `Iterator<u64>`, the functions with a body
//! that an interface gives, and the methods with parameters of their own
//! (Chapter 22, ADR-0040).
//!
//! `Iterator<u64>` is an interface of its own, made the first time it is
//! named, so every question about an interface keeps having one number. A
//! function with a body is a template whose first parameter is `Self`, and a
//! method with parameters is one that starts with those of its struct.

use super::*;
use crate::ifaces::{subst_self, IfaceFn, IfaceInfo, SELF_T};

/// An interface as it is named: its module, its name and its arguments.
pub struct Named<'a> {
    pub name: &'a str,
    pub args: &'a [TypeExpr],
    pub span: Span,
}

impl Sigs {
    /// The interface `base` with these arguments: itself when it has no
    /// parameters.
    pub fn iface_of(&self, base: usize, args: Vec<GenArg>) -> usize {
        if self.ifaces[base].template.is_none() {
            return base;
        }
        let key = (base, args);
        if let Some(&i) = self.iface_index.borrow().get(&key) {
            return i;
        }
        let i = self.ifaces.reserve();
        let from = &self.ifaces[base];
        let info = IfaceInfo {
            module: from.module,
            name: from.name.clone(),
            is_pub: from.is_pub,
            span: from.span,
            core: None,
            fns: Vec::new(),
            template: None,
            of: Some(key.clone()),
            made: OnceCell::new(),
            given: Vec::new(),
            table: OnceCell::new(),
        };
        self.ifaces.fill(i, info);
        self.iface_index.borrow_mut().insert(key, i);
        i
    }

    /// The interface as it was declared, and its arguments.
    pub fn iface_parts(&self, i: usize) -> (usize, &[GenArg]) {
        match &self.ifaces[i].of {
            Some((base, args)) => (*base, args),
            None => (i, &[]),
        }
    }

    /// The name of an interface with its arguments, as `Iterator<u64>`.
    pub fn iface_name(&self, i: usize) -> String {
        let info = &self.ifaces[i];
        match &info.of {
            Some((_, args)) => format!("{}<{}>", info.name, args_text(self, args)),
            None => info.name.clone(),
        }
    }

    /// The functions an interface requires.
    pub fn iface_fns(&self, i: usize) -> &[IfaceFn] {
        let info = &self.ifaces[i];
        if info.of.is_none() {
            return &info.fns;
        }
        if !self.ifaces_known.get() {
            return &[];
        }
        let base = self.iface_parts(i).0;
        info.made
            .get_or_init(|| self.with_args(i, &self.ifaces[base].fns))
    }

    /// The functions in the table of a `dyn`: the ones it requires, and the
    /// ones it gives that a `dyn` can call.
    pub fn table_fns(&self, i: usize) -> &[IfaceFn] {
        let base = self.iface_parts(i).0;
        self.ifaces[i].table.get_or_init(|| {
            let mut all = self.iface_fns(i).to_vec();
            all.extend(self.with_args(i, &self.ifaces[base].given));
            all
        })
    }

    /// Functions of an interface with parameters, with the arguments of `i`
    /// in their place.
    fn with_args(&self, i: usize, fns: &[IfaceFn]) -> Vec<IfaceFn> {
        let (base, args) = self.iface_parts(i);
        let Some(t) = self.ifaces[base].template else {
            return fns.to_vec();
        };
        let found: Vec<Option<GenArg>> = args.iter().cloned().map(Some).collect();
        let me = Ty::Param(SELF_T, i);
        let put = |ty: &Ty| {
            let ty = subst_self(ty, base, &me);
            self.subst(&ty, t, &found, Span::default())
                .unwrap_or(Ty::Error)
        };
        let one = |f: &IfaceFn| IfaceFn {
            name: f.name.clone(),
            params: f
                .params
                .iter()
                .map(|p| ParamInfo {
                    ty: put(&p.ty),
                    ..p.clone()
                })
                .collect(),
            ret: put(&f.ret),
            given: f.given,
            promise: f.promise.clone(),
            no_traps: f.no_traps,
        };
        fns.iter().map(one).collect()
    }

    /// The interface with the arguments found for template `t` in the place
    /// of its parameters. None when one is not found yet.
    pub fn subst_iface(&self, i: usize, t: usize, found: &[Option<GenArg>]) -> Option<usize> {
        let Some((base, args)) = &self.ifaces[i].of else {
            return Some(i);
        };
        let args = self.subst_args(args, t, found, Span::default())?;
        Some(self.iface_of(*base, args))
    }

    /// Arguments with the ones found for template `t` in the place of its
    /// parameters.
    pub(super) fn subst_args(
        &self,
        args: &[GenArg],
        t: usize,
        found: &[Option<GenArg>],
        at: Span,
    ) -> Option<Vec<GenArg>> {
        args.iter()
            .map(|a| {
                Some(match a {
                    GenArg::Ty(x) => GenArg::Ty(self.subst(x, t, found, at)?),
                    v => v.clone(),
                })
            })
            .collect()
    }

    /// The interfaces a type is, by what it declares, by an `extend` or by
    /// the bounds of a parameter.
    fn ifaces_of(&self, ty: &Ty, env: &Env) -> Vec<usize> {
        let mut out: Vec<usize> = match ty {
            Ty::Param(t, i) if *t != SELF_T => {
                let bounds = if env.template == Some(*t) {
                    env.bounds.get(*i)
                } else {
                    self.templates[*t].params.get(*i).map(|p| &p.bounds)
                };
                return bounds.cloned().unwrap_or_default();
            }
            Ty::Struct(s) => {
                let declared = self.structs[s.0].ifaces.iter().map(|d| d.iface);
                declared.collect()
            }
            _ => Vec::new(),
        };
        out.extend(self.extends.iter().filter(|x| x.ty == *ty).map(|x| x.iface));
        out.retain(|&i| self.implements(ty, i, env));
        out
    }

    /// The arguments with which `ty` is the interface `base`.
    pub fn declared_args(&self, ty: &Ty, base: usize, env: &Env) -> Option<Vec<GenArg>> {
        self.ifaces_of(ty, env).into_iter().find_map(|i| {
            let (b, args) = self.iface_parts(i);
            (b == base).then(|| args.to_vec())
        })
    }

    /// The function `name` that an interface `ty` is gives it: its template,
    /// and the arguments already known, `Self` first.
    pub fn given(&self, ty: &Ty, name: &str, env: &Env) -> Option<(usize, Vec<GenArg>)> {
        self.ifaces_of(ty, env).into_iter().find_map(|i| {
            let info = &self.ifaces[i];
            let t = self.owned_template(info.module?, name, &info.name)?;
            let mut args = vec![GenArg::Ty(ty.clone())];
            args.extend(self.iface_parts(i).1.iter().cloned());
            Some((t, args))
        })
    }

    /// The method `name` with parameters of its own that `ty`
    /// declares: its template, and the arguments of the struct.
    pub fn own_template(&self, ty: &Ty, name: &str) -> Option<(usize, Vec<GenArg>)> {
        let info = match ty {
            Ty::Struct(s) => &self.structs[s.0],
            Ty::Enum(e) => {
                let info = &self.enums[e.0];
                let t = self.owned_template(info.module, name, &info.name)?;
                return Some((t, Vec::new()));
            }
            _ => return None,
        };
        let (owner, args) = match info.inst {
            Some(i) => {
                let inst = &self.instances[i];
                (&self.templates[inst.template].name, inst.args.clone())
            }
            None => (&info.name, Vec::new()),
        };
        Some((self.owned_template(info.module, name, owner)?, args))
    }

    /// Whether a type has the method, its own, one it was given or one with
    /// parameters.
    pub fn has_method(&self, ty: &Ty, name: &str, env: &Env) -> bool {
        self.method_of(ty, name).is_some()
            || self.own_template(ty, name).is_some()
            || self.given(ty, name, env).is_some()
    }

    /// Whether a function of a concrete instance handles references it takes
    /// from a function its template does not know: from the `next` of an
    /// `Iterator<T>`, by a bound or by a `dyn`, or from a `T fn()`. What a `T`
    /// refers to is then seen only in the instance.
    pub fn takes_from_unknown(&self, f: usize) -> bool {
        let Some(inst) = self.fns[f].inst.map(|i| &self.instances[i]) else {
            return false;
        };
        let refers = |a: &GenArg| matches!(a, GenArg::Ty(t) if self.holds_refs(t));
        if !inst.args.iter().any(refers) {
            return false;
        }
        let info = &self.templates[inst.template];
        info.params.iter().any(|p| {
            p.func.is_some() || p.bounds.iter().any(|&b| !self.iface_parts(b).1.is_empty())
        }) || self.abstract_fn(f).is_some_and(|a| {
            let params = self.fns[a].params.iter();
            params
                .clone()
                .any(|p| self.has_unknown(&p.ty, &mut Vec::new()))
        })
    }

    /// The function of the abstract instance that a concrete one repeats.
    fn abstract_fn(&self, f: usize) -> Option<usize> {
        let me = self.inst_fns.iter().find(|x| x.fn_id == f)?;
        let of = |x: &&InstFn| {
            x.is_abstract && (x.module, x.item, x.method) == (me.module, me.item, me.method)
        };
        self.inst_fns.iter().find(of).map(|x| x.fn_id)
    }

    /// Whether a value of the type has a function that gives values of a type
    /// a template does not know.
    fn has_unknown(&self, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        match ty {
            Ty::Fn(f) => depends(self, &f.ret),
            Ty::Dyn(i, _) => !self.iface_parts(*i).1.is_empty() && depends(self, ty),
            Ty::Slice(t, _) | Ty::Array(t, _) | Ty::Opt(t) | Ty::Ref(t, _) => {
                self.has_unknown(t, seen)
            }
            Ty::Res(a, b) => self.has_unknown(a, seen) || self.has_unknown(b, seen),
            Ty::Struct(s) if !seen.contains(ty) => {
                seen.push(ty.clone());
                let fields = &self.structs[s.0].fields;
                fields.iter().any(|f| self.has_unknown(&f.ty, seen))
            }
            _ => false,
        }
    }

    fn owned_template(&self, module: usize, name: &str, owner: &str) -> Option<usize> {
        let full = crate::modules::owned_name(name, owner);
        match self.modules[module].items.get(&full) {
            Some(ItemRef::Template(t)) => Some(*t),
            _ => None,
        }
    }

    /// The function a table of the interface `i` has for `ty`: the one of
    /// the type, or the instance of the one the interface gives.
    pub fn table_fn(&self, ty: &Ty, i: usize, f: &IfaceFn) -> Option<usize> {
        self.method_of(ty, &f.name).or_else(|| {
            let mut args = vec![GenArg::Ty(ty.clone())];
            args.extend(self.iface_parts(i).1.iter().cloned());
            let inst = self.instance(f.given?, &args, Span::default())?;
            self.instances[inst].fid
        })
    }
}

/// The interface a name stands for, with its arguments, in the module and
/// with the parameters of `env`.
pub fn named_iface(
    sigs: &Sigs,
    module: usize,
    owner: Option<&Ty>,
    env: &Env,
    n: &Named,
    diags: &mut Diags,
) -> Option<usize> {
    let base = resolve_iface(sigs, module, n.name, n.span, diags)?;
    let params = match sigs.ifaces[base].template {
        Some(t) => sigs.templates[t].params.clone(),
        None => Vec::new(),
    };
    if params.len() != n.args.len() {
        let takes = match params.len() {
            0 => "no arguments".to_string(),
            1 => "one argument".to_string(),
            k => format!("{k} arguments"),
        };
        let names: Vec<&str> = params.iter().map(|p| p.name.as_str()).collect();
        let shown = match params.len() {
            0 => n.name.to_string(),
            _ => format!("{}<{}>", n.name, names.join(", ")),
        };
        diags.push(
            Diagnostic::new(
                "E0205",
                n.span,
                format!(
                    "the interface `{}` takes {takes}, and {} {} written",
                    n.name,
                    n.args.len(),
                    if n.args.len() == 1 { "is" } else { "are" }
                ),
            )
            .label(format!("write `{shown}`")),
        );
        return None;
    }
    let mut args = Vec::new();
    for (p, a) in params.iter().zip(n.args) {
        args.push(match (&p.val_ty, &a.kind) {
            (Some(_), TypeKind::Value(e)) => GenArg::Val(value_arg(sigs, module, env, e, diags)?),
            (Some(_), TypeKind::Named(m, x)) => {
                let e = named_value(m.as_deref(), x, a.span);
                GenArg::Val(value_arg(sigs, module, env, &e, diags)?)
            }
            _ => {
                let ty = resolve_type(sigs, module, owner, env, a, false, diags);
                if ty.is_error() {
                    return None;
                }
                GenArg::Ty(ty)
            }
        });
    }
    Some(sigs.iface_of(base, args))
}

/// The functions with a body that a `dyn` of each interface can call: the
/// ones that receive `Self` by reference, only there, and have no parameters
/// of their own.
pub(super) fn given_tables(sigs: &mut Sigs) {
    for td in 0..sigs.templates.len() {
        let info = &sigs.templates[td];
        let Some(ast::Owner::Given(iface)) = &info.owner else {
            continue;
        };
        let Some(ItemRef::Iface(id)) = sigs.modules[info.module].items.get(iface).copied() else {
            continue;
        };
        let it = sigs.ifaces[id].template;
        let count = it.map_or(0, |t| sigs.templates[t].params.len());
        if info.params.len() != count + 1 {
            continue;
        }
        let abs = abstract_args(info, td);
        let Some(fid) = sigs
            .inst_index
            .get(&(td, abs))
            .and_then(|&i| sigs.instances[i].fid)
        else {
            continue;
        };
        // `Self` and the parameters of the interface, in its own terms.
        let mut found = vec![Some(GenArg::Ty(Ty::Param(SELF_T, id)))];
        if let Some(t) = it {
            found.extend(abstract_args(&sigs.templates[t], t).into_iter().map(Some));
        }
        let f = &sigs.fns[fid];
        let put = |ty: &Ty| sigs.subst(ty, td, &found, Span::default());
        let Some(params) = f
            .params
            .iter()
            .map(|p| {
                Some(ParamInfo {
                    ty: put(&p.ty)?,
                    ..p.clone()
                })
            })
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let Some(ret) = put(&f.ret) else { continue };
        let f = IfaceFn {
            name: plain_name(&info.name).to_string(),
            params,
            ret,
            given: Some(td),
            promise: None,
            no_traps: false,
        };
        if in_table(&f) {
            sigs.ifaces[id].given.push(f);
        }
    }
}

/// Whether a `dyn` can call the function: it takes one `Self`, first and by
/// reference.
pub(super) fn in_table(f: &IfaceFn) -> bool {
    let is_self = |t: &Ty| matches!(t, Ty::Param(SELF_T, _));
    let first = f.params.first();
    first.is_some_and(|p| is_self(&p.ty) && p.mode != ParamMode::Value)
        && !f.params[1..].iter().any(|p| mentions_self(&p.ty))
        && !mentions_self(&f.ret)
}

/// `E0704`: a type writes a function that an interface gives with another
/// signature.
pub(super) fn check_given(sigs: &Sigs, diags: &mut Diags) {
    let mut every: Vec<(Ty, usize, Env)> = Vec::new();
    for (si, info) in sigs.structs.all() {
        let env = match info.inst {
            Some(i) if !sigs.instances[i].is_abstract => continue,
            Some(i) => {
                let inst = &sigs.instances[i];
                template_env(&sigs.templates[inst.template], inst.template, &inst.args)
            }
            None => Env::default(),
        };
        let me = Ty::Struct(StructId(si));
        every.extend(
            info.ifaces
                .iter()
                .map(|d| (me.clone(), d.iface, env.clone())),
        );
    }
    every.extend(
        sigs.extends
            .iter()
            .map(|x| (x.ty.clone(), x.iface, Env::default())),
    );
    let sig_of = |t: usize| {
        let abs = abstract_args(&sigs.templates[t], t);
        let i = *sigs.inst_index.get(&(t, abs))?;
        Some(&sigs.fns[sigs.instances[i].fid?])
    };
    for (me, i, _) in every {
        let (base, args) = sigs.iface_parts(i);
        let info = &sigs.ifaces[base];
        let Some(module) = info.module else { continue };
        for (name, item) in &sigs.modules[module].items {
            let ItemRef::Template(td) = item else {
                continue;
            };
            let of = &sigs.templates[*td].owner;
            if !matches!(of, Some(ast::Owner::Given(n)) if *n == info.name) {
                continue;
            }
            let name = plain_name(name);
            let mut found = vec![Some(GenArg::Ty(me.clone()))];
            found.extend(args.iter().cloned().map(Some));
            // The type's own, with the same parameters or with none.
            let own = match (sigs.method_of(&me, name), sigs.own_template(&me, name)) {
                (Some(f), _) => &sigs.fns[f],
                (None, Some((t, known))) => {
                    let k = known.len();
                    for (j, p) in sigs.templates[t].params.iter().enumerate().skip(k) {
                        found.push(Some(match p.val_ty {
                            Some(_) => GenArg::Val(None),
                            None => GenArg::Ty(Ty::Param(t, j)),
                        }));
                    }
                    match sig_of(t) {
                        Some(f) => f,
                        None => continue,
                    }
                }
                _ => continue,
            };
            let Some(want) = sig_of(*td) else { continue };
            let fits = found.len() == sigs.templates[*td].params.len()
                && own.params.len() == want.params.len()
                && own.params.iter().zip(&want.params).all(|(o, w)| {
                    let w_ty = sigs.subst(&w.ty, *td, &found, w.span);
                    o.mode == w.mode && w_ty.as_ref() == Some(&o.ty)
                })
                && sigs.subst(&want.ret, *td, &found, want.span).as_ref() == Some(&own.ret);
            if !fits {
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        own.span,
                        format!(
                            "`{name}` is not the `{name}` that `{}` gives",
                            sigs.iface_name(i)
                        ),
                    )
                    .label("another signature")
                    .help(format!(
                        "write it with the signature of the interface, or leave it out to use `{name}` as it is"
                    )),
                );
            }
        }
    }
}
