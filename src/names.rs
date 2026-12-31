//! The names of a program, for the language server (research.md R5 of
//! `specs/020-diagnostics-and-tools`): each place a name is written, and
//! what it names. The phases record them as they resolve names; recording
//! is off unless the server turns it on, so a build pays nothing.

use std::cell::{Cell, RefCell};

use crate::span::Span;
use crate::types::{EnumId, RangeId, StructId, Ty};

/// What a name refers to.
#[derive(Debug, Clone, PartialEq)]
pub enum Def {
    /// A variable or parameter: where it is declared, and its type.
    Local {
        decl: Span,
        ty: Ty,
    },
    /// A function, by its place in the signatures.
    Fn(usize),
    /// A field of a struct.
    Field(StructId, usize),
    Struct(StructId),
    Enum(EnumId),
    /// A variant of an enum.
    Variant(EnumId, usize),
    /// A constant of a module.
    Const(usize),
    /// A type with a range, `type Percent = u8 in 0..101`.
    Range(RangeId),
    /// A generic struct or function.
    Template(usize),
    /// Another name of a type, `c.int`: the module that gives it.
    Alias(usize, String),
    /// A parameter of a template, by where it is declared.
    Generic(Span),
    Iface(usize),
    /// A function an interface requires.
    IfaceFn(usize, usize),
    /// A module, by the module that imports it and its name there.
    Module(usize, String),
    /// A name of a module the compiler has no text of, as `io.println`: the
    /// module that imports it, its name there, and the name.
    InModule(usize, String, String),
    /// An option, by its package and its place in `[options]`.
    Option(usize, usize),
    /// What the language gives a value of this type (`true`) or the type
    /// itself, as `len` of a slice and `parse` of `u32`.
    Member(Ty, bool, String),
    /// The name of a `for` over `T.fields` or `T.variants`: where it is
    /// declared, the type, and whether it is a variant.
    Part(Span, Ty, bool),
    /// What such a name has, as `label` in `field.label`, and `get` and `set`
    /// of a value: whether the `for` is over variants, and the word.
    PartMember(bool, String),
    /// The kind of a trap, as `bounds` in `@trap(bounds)`.
    Trap(String),
    /// A function or an attribute of the language, as `panic` and `test`.
    Language(String),
}

/// The name that stands for the word being written when the editor asks what
/// goes there: the parser forgives what is missing after it, and the checks
/// note what they know when they reach it.
pub const CURSOR: &str = "grz_cursor__";

thread_local! {
    static CURSOR_ON: Cell<bool> = const { Cell::new(false) };
    static EDITOR: Cell<bool> = const { Cell::new(false) };
    static ON: Cell<bool> = const { Cell::new(false) };
    static LIST: RefCell<Vec<(Span, Def)>> = const { RefCell::new(Vec::new()) };
}

/// Starts recording for the checks that look at names, with no editor.
pub fn start_for_checks() {
    start();
    EDITOR.with(|o| o.set(false));
}

/// Whether the names are for the editor, which shows every one, also in what
/// a condition leaves out.
pub fn for_the_editor() -> bool {
    is_on() && EDITOR.with(Cell::get)
}

/// Starts recording for the editor, with an empty list.
pub fn start() {
    ON.with(|o| o.set(true));
    EDITOR.with(|o| o.set(true));
    CURSOR_ON.with(|o| o.set(false));
    clear();
}

/// Starts recording with [`CURSOR`] in the text of one of the files.
pub fn start_at_cursor() {
    start();
    CURSOR_ON.with(|o| o.set(true));
}

/// Whether the text of one of the files has [`CURSOR`].
pub fn has_cursor() -> bool {
    CURSOR_ON.with(Cell::get)
}

/// Whether `name` is the word being written.
pub fn is_cursor(name: &str) -> bool {
    name == CURSOR && has_cursor()
}

/// Whether names are being recorded.
pub fn is_on() -> bool {
    ON.with(Cell::get)
}

/// Empties the list: a new round of the checks writes it again.
pub fn clear() {
    LIST.with(|l| l.borrow_mut().clear());
}

/// Notes that the name at `span` refers to `def`.
pub fn record(span: Span, def: Def) {
    if ON.with(Cell::get) && span.hi > span.lo {
        LIST.with(|l| l.borrow_mut().push((span, def)));
    }
}

/// What was recorded so far, one entry per place.
pub fn list() -> Vec<(Span, Def)> {
    let mut seen = std::collections::HashSet::new();
    LIST.with(|l| {
        let list = l.borrow();
        let once = list.iter().filter(|(s, _)| seen.insert(*s));
        once.cloned().collect()
    })
}

/// Stops recording and gives what was recorded, one entry per place (the
/// first when a template's body is checked more than once).
pub fn take() -> Vec<(Span, Def)> {
    ON.with(|o| o.set(false));
    CURSOR_ON.with(|o| o.set(false));
    let out = list();
    clear();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::FileId;

    #[test]
    fn records_only_when_on() {
        let s = Span::new(FileId(0), 1, 3);
        record(s, Def::Fn(0));
        assert!(take().is_empty());
        start();
        record(s, Def::Fn(0));
        record(s, Def::Fn(1));
        record(Span::new(FileId(0), 4, 4), Def::Fn(2));
        assert_eq!(take(), vec![(s, Def::Fn(0))]);
    }
}
