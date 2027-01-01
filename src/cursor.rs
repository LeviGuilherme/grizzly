//! What the checks know where they reach the cursor of the editor
//! ([`crate::names::CURSOR`]), for the completion of `grizzly lsp`
//! (ADR-0034). The phases note it as they meet the cursor, and
//! `complete.rs` turns it into the list the editor shows.

use std::cell::RefCell;

use crate::modules::Target;
use crate::sigs::Env;
use crate::types::Ty;

/// What can be written at the cursor.
#[derive(Debug, Clone)]
pub enum Place {
    /// After the `.` of a value of this type.
    Value(Ty),
    /// The same, inside a `for` over the fields of the type.
    Walked(Ty),
    /// After the `.` of `T.fields` or `T.variants`.
    List,
    /// After the `.` of the name of a `for` over fields, or over variants.
    Part(bool),
    /// After the `.` of the name of this type.
    Type(Ty),
    /// After the `.` of the name of this type, where a function is expected:
    /// a method can be held there too.
    Held(Ty),
    /// After the `.` of a module, or in the names of its import.
    Module(Target),
    /// A name on its own: the variables in scope, the innermost first.
    Names(Vec<(String, Ty)>),
    /// A name inside the braces of a format, where only a value goes.
    FormatName(Vec<(String, Ty)>),
    /// After the `.` of a value inside the braces of a format.
    FormatField(Ty),
    /// `.name` in `{ ... }` of this type, with the names already given.
    Field(Ty, Vec<String>),
    /// `.name` in a call: the parameters not given yet.
    Param(Vec<(String, Ty)>),
    /// A pattern for a value of this type.
    Pattern(Ty),
    /// A pattern after `Type.`, for a value of this type.
    Variant(Ty),
}

/// The cursor, and where the checks found it.
#[derive(Debug, Clone)]
pub struct Cursor {
    pub module: usize,
    /// The type whose body the cursor is in.
    pub owner: Option<Ty>,
    pub env: Env,
    pub place: Place,
    /// For a `case` of a `switch` over an enum, the variants that no other
    /// `case` handles.
    pub missing: Vec<usize>,
}

thread_local! {
    /// The cursor, and whether a template checked on its own found it.
    static FOUND: RefCell<Option<(bool, Cursor)>> = const { RefCell::new(None) };
}

/// Forgets the cursor: a new round of the checks finds it again.
pub fn clear() {
    FOUND.with(|f| *f.borrow_mut() = None);
}

/// Notes what goes at the cursor. A template is checked once on its own and
/// once for each use: what it says on its own wins, as `T` and not `u32`.
pub fn found(on_its_own: bool, cursor: Cursor) {
    FOUND.with(|f| {
        let mut f = f.borrow_mut();
        if f.as_ref().is_none_or(|(own, _)| on_its_own && !own) {
            *f = Some((on_its_own, cursor));
        }
    });
}

/// Notes the variants left for the `case` the cursor is at.
pub fn missing(variants: Vec<usize>) {
    FOUND.with(|f| {
        if let Some((_, c)) = f.borrow_mut().as_mut() {
            c.missing = variants;
        }
    });
}

/// Where the cursor was found, if a check reached it.
pub fn take() -> Option<Cursor> {
    FOUND.with(|f| f.borrow_mut().take()).map(|(_, c)| c)
}
