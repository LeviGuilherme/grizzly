//! The chip that a package describes: the struct `Chip` of its `lib.grz`,
//! and what it says of the interfaces of `std.hardware` (Chapter 30, rules 32
//! and 33 of `specs/040-c-both-ways`).

use super::{ModSigs, Sigs, StructId, StructInfo};
use crate::ifaces::Core;
use crate::types::Ty;

/// The interfaces, and the functions of each that the library calls.
pub const ASKED: [(&str, &[&str]); 3] = [
    ("Chip", &["write", "end"]),
    ("Scheduler", &["now", "alarm", "rest", "stack", "turn"]),
    ("Interrupts", &["listen", "mute"]),
];

/// The chip of a program.
#[derive(Debug, Clone)]
pub struct Chip {
    pub ty: Ty,
    /// The functions of the interfaces that it has, by name.
    pub fns: Vec<(&'static str, usize)>,
    interfaces: Vec<&'static str>,
}

impl Chip {
    pub fn has(&self, interface: &str) -> bool {
        self.interfaces.contains(&interface)
    }
}

impl Sigs {
    /// The functions of the chip, which the library calls.
    pub fn chip_fns(&self) -> Vec<usize> {
        let own = self.own_chip.borrow();
        own.iter()
            .flat_map(|c| c.fns.iter().map(|(_, f)| *f))
            .collect()
    }

    /// Finds the chip in the module of the package that describes it. The
    /// error is what is missing there.
    pub fn find_chip(&self, module: usize) -> Result<Chip, String> {
        let none = || {
            Err("the `lib.grz` of the package has no `pub struct Chip : hardware.Chip`".to_string())
        };
        let own = |s: &&StructInfo| s.module == module && s.name == "Chip" && s.is_pub;
        let Some(at) = self.structs.iter().position(|s| own(&s)) else {
            return none();
        };
        let ty = Ty::Struct(StructId(at));
        let of_hardware = |m: &ModSigs| m.key == "std.hardware";
        let mut chip = Chip {
            ty: ty.clone(),
            fns: Vec::new(),
            interfaces: Vec::new(),
        };
        for (name, fns) in ASKED {
            let is = self.ifaces.iter().position(|i| {
                i.name == name && i.module.is_some_and(|m| of_hardware(&self.modules[m]))
            });
            if !is.is_some_and(|i| self.structs[at].ifaces.iter().any(|d| d.iface == i)) {
                continue;
            }
            chip.interfaces.push(name);
            let found = fns
                .iter()
                .filter_map(|f| Some((*f, self.method_of(&ty, f)?)));
            chip.fns.extend(found);
        }
        if !chip.has("Chip") {
            return none();
        }
        let zero = |t: &Ty| match t {
            Ty::Ref(..) | Ty::Dyn(..) | Ty::Fn(_) => false,
            t => {
                self.pointer(t).is_none()
                    && self.implements(t, crate::ifaces::core_id(Core::Zero), &Default::default())
            }
        };
        match self.structs[at].fields.iter().find(|f| !zero(&f.ty)) {
            Some(f) => Err(format!(
                "the value of `Chip` starts with every field at zero, and `{}` has no zero",
                f.name
            )),
            None => Ok(chip),
        }
    }
}
