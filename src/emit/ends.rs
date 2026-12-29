//! Which ends of channels a task gets when it starts, so the scheduler can
//! tell a group that is stuck while others run (rule 9 of Chapter 26,
//! `grz_look` in `src/rt/grz_sched.c`). What is not seen in the type of a value
//! counts as something every task may use: a `deadlock` may be missed, and is
//! never invented.

use super::*;
use crate::sigs::GenArg;

/// An array with more ends than this is not looked into.
const FEW: u64 = 8;

/// The types that the program turns into each `dyn`.
struct Ends<'a> {
    sigs: &'a Sigs,
    dyns: Vec<&'a (Ty, usize)>,
}

fn is_end(sigs: &Sigs, ty: &Ty) -> bool {
    sync_type(sigs, ty).is_some_and(|n| matches!(n, "Sender" | "Receiver"))
}

/// The name of a type of `std.sync`, without its arguments.
fn sync_type<'a>(sigs: &'a Sigs, ty: &Ty) -> Option<&'a str> {
    let Ty::Struct(s) = ty else { return None };
    let info = &sigs.structs[s.0];
    if sigs.modules[info.module].key != "std.sync" {
        return None;
    }
    let of = sigs.instances[info.inst?].template;
    Some(crate::modules::plain_name(&sigs.templates[of].name))
}

/// The places, in C, of the ends that are in the value itself. `false` when
/// `reaches` finds more in a part that is not looked into.
fn places(
    sigs: &Sigs,
    ty: &Ty,
    at: &str,
    reaches: &dyn Fn(&Ty) -> bool,
    out: &mut Vec<String>,
) -> bool {
    if is_end(sigs, ty) {
        out.push(format!("{at}state.ptr"));
        return true;
    }
    match ty {
        _ if sigs.is_task_group(ty) => false,
        Ty::Struct(s) if sigs.structs[s.0].kept.is_none() => {
            sigs.structs[s.0].fields.iter().all(|f| {
                let at = format!("{at}{}.", c_ident(&f.name));
                places(sigs, &f.ty, &at, reaches, out)
            })
        }
        Ty::Array(t, n) if *n <= FEW => {
            (0..*n).all(|k| places(sigs, t, &format!("{at}data[{k}]."), reaches, out))
        }
        _ => !reaches(ty),
    }
}

/// The places of the ends in a value that goes through a channel.
pub(super) fn ends_sent(sigs: &Sigs, ty: &Ty) -> Vec<String> {
    let mut out = Vec::new();
    places(sigs, ty, "", &|_| false, &mut out);
    out
}

impl Ends<'_> {
    /// Whether who has the value may use an end, a channel or a group, also
    /// through a reference.
    fn reaches(&self, ty: &Ty, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(ty) {
            return false;
        }
        let sigs = self.sigs;
        if sigs.is_task_group(ty) || is_end(sigs, ty) || sync_type(sigs, ty) == Some("Channel") {
            return true;
        }
        match ty {
            Ty::Array(t, _) | Ty::Opt(t) | Ty::Slice(t, _) | Ty::Ref(t, _) => self.reaches(t, seen),
            Ty::Res(t, e) => self.reaches(t, seen) || self.reaches(e, seen),
            Ty::Enum(e) => {
                seen.push(ty.clone());
                let mut fields = sigs.enums[e.0].variants.iter().flat_map(|v| &v.fields);
                fields.any(|f| self.reaches(&f.ty, seen))
            }
            Ty::Struct(s) => {
                seen.push(ty.clone());
                let info = &sigs.structs[s.0];
                let kept = info.kept.as_ref().map(|k| k.sig.clone());
                kept.is_some_and(|sig| self.closure_reaches(&sig, seen))
                    || info.fields.iter().any(|f| self.reaches(&f.ty, seen))
            }
            Ty::Dyn(i, _) => {
                seen.push(ty.clone());
                self.dyns
                    .iter()
                    .any(|(t, of)| of == i && self.reaches(t, seen))
            }
            Ty::Fn(sig) => {
                seen.push(ty.clone());
                self.closure_reaches(sig, seen)
            }
            _ => false,
        }
    }

    /// Whether some closure of the type of function captured one.
    fn closure_reaches(&self, sig: &FnTy, seen: &mut Vec<Ty>) -> bool {
        self.sigs.structs.all().any(|(s, info)| {
            info.closure.as_ref().is_some_and(|c| c.sig == *sig)
                && self.reaches(&Ty::Struct(StructId(s)), seen)
        })
    }

    /// The places of the ends that go with the value, or none when it may
    /// reach others.
    fn given(&self, ty: &Ty) -> Option<Vec<String>> {
        let mut out = Vec::new();
        let reaches = |t: &Ty| self.reaches(t, &mut Vec::new());
        places(self.sigs, ty, "", &reaches, &mut out).then_some(out)
    }
}

/// What the runtime is told of the value of each task, and of the variables
/// of the modules before the first one starts.
pub(super) fn ends_fns(sigs: &Sigs, fns: &[TFn], works: &[Ty]) -> String {
    let ends = Ends {
        sigs,
        dyns: fns.iter().flat_map(|f| &f.dyn_uses).collect(),
    };
    let mut out = String::new();
    for ty in works {
        let (name, ct) = (run_name(sigs, ty), c_type(sigs, ty));
        let (list, n) = match ends.given(ty) {
            None => ("0".to_string(), "GRZ_LENT".to_string()),
            Some(at) if at.is_empty() => ("0".to_string(), "0".to_string()),
            Some(at) => {
                let at: Vec<String> = at.iter().map(|p| format!("offsetof({ct}, {p})")).collect();
                (at.join(", "), at.len().to_string())
            }
        };
        let _ = writeln!(
            out,
            "static const size_t {GIVEN}{name}[] = {{ {list} }};\n#define {GIVEN}n_{name} {n}"
        );
    }
    out += "static inline void grz_ends_start(void) {\n";
    let mut hidden = false;
    for (c, info) in sigs.consts.iter().enumerate().filter(|(_, i)| i.global) {
        if sync_type(sigs, &info.ty) == Some("Channel") {
            let _ = writeln!(out, "    grz_chan_shared(&{});", const_c_name(sigs, c));
        } else {
            hidden |= ends.reaches(&info.ty, &mut Vec::new());
        }
    }
    for (s, info) in sigs.structs.all() {
        let ty = Ty::Struct(StructId(s));
        // A pool of a module, and what goes through a channel.
        hidden |= info.pool && ends.reaches(&ty, &mut Vec::new());
        if sync_type(sigs, &ty) == Some("Sender") {
            if let [GenArg::Ty(t), ..] = &sigs.instances[info.inst.expect("it is one")].args[..] {
                hidden |= ends.given(t).is_none();
            }
        }
    }
    if hidden {
        out += "    grz_sched_hidden();\n";
    }
    out + "}\n"
}

/// The table with the places, for the function a task runs.
pub(super) const GIVEN: &str = "grz_ends_";
