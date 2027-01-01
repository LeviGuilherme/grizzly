//! What the table keeps of each item, and how it is numbered.

use super::*;

#[derive(Debug, Clone)]
pub struct FieldInfo {
    pub name: String,
    pub ty: Ty,
    pub is_pub: bool,
    pub span: Span,
    /// `@cell`, only in the standard library: the functions of the struct's
    /// module change it also through a `const ref`, and every other module
    /// only reads it (the mark of `mem.Arena`, Chapter 16).
    pub cell: bool,
    /// The pools that the function kept in the field may change, by `@pure`
    /// or `@changes(A, B)` (Chapter 24).
    pub promise: Option<Vec<StructId>>,
    /// `@at(offset)`: where the field is, from the start of the struct, and
    /// the number in the program (Chapter 29).
    pub at: Option<(u64, Span)>,
    /// `@align(n)`: the multiple the field starts at (Chapter 30).
    pub align: Option<(u64, Span)>,
    /// `@bits(start, width)`: the bits of the field in the number that the
    /// struct is, with the attribute in the program (Chapter 30).
    pub bits: Option<Bits>,
    /// `@named("text")` and `@skip`, for who goes through the fields
    /// (Chapter 32).
    pub label: Option<Box<str>>,
    pub skip: bool,
}

/// A check whose proof is kept beside the tree, in `Sigs::met`, by the
/// function and the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Met {
    /// The contract of the function called.
    Contract,
    /// The ends of `a[l..h]`.
    Cut,
    /// A divisor that is not zero.
    Divisor,
    /// The count of a shift.
    Count,
    /// A value for a type with a range.
    Range,
}

/// What was proved of them.
pub type MetAt = std::collections::HashMap<(usize, Met, crate::span::Span), bool>;

/// The bits of a field of a struct `@as`.
#[derive(Debug, Clone, Copy)]
pub struct Bits {
    pub start: u32,
    pub width: u32,
    pub span: Span,
}

/// What a struct is in memory when it is not what C gives (Chapter 30).
#[derive(Debug, Clone, Copy, Default)]
pub struct Form {
    /// `@as(T)`: one number.
    pub number: Option<IntTy>,
    /// `@packed`: no bytes between the fields.
    pub packed: bool,
    /// `@align(n)`: the multiple it starts at.
    pub align: Option<u64>,
}

impl Form {
    /// What the attributes before a struct say, with no judgment of them.
    pub(super) fn of(sd: &ast::StructDecl) -> Form {
        let mut form = Form::default();
        for a in &sd.attrs {
            match (a.name.as_str(), &a.arg, a.number) {
                ("as", Some((name, _)), _) => {
                    form.number = match Ty::from_primitive(name) {
                        Some(Ty::Int(it @ (IntTy::U8 | IntTy::U16 | IntTy::U32 | IntTy::U64))) => {
                            Some(it)
                        }
                        _ => None,
                    }
                }
                ("packed", ..) => form.packed = true,
                ("align", _, Some((n, _))) => form.align = align_of(n),
                _ => {}
            }
        }
        form
    }
}

/// The number of `@align(n)`, when it is one.
pub(super) fn align_of(n: u128) -> Option<u64> {
    (n.is_power_of_two() && n <= 4096).then_some(n as u64)
}

impl FieldInfo {
    /// The name for the outside: the one of `@named`, or its own.
    pub fn shown(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Clone)]
pub struct StructInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub fields: Vec<FieldInfo>,
    pub c_name: String,
    /// The functions declared inside the struct, by name.
    pub fns: HashMap<String, usize>,
    /// Declares `Zero`: other modules may create it with `{}` (Chapter 14).
    pub zero: bool,
    /// Declares `Drop`: a resource whose `drop` runs when a value ends, and
    /// `Linear`: one that a program cannot leave behind (Chapter 24).
    pub drops: bool,
    pub linear: bool,
    /// `pub ref struct` (Chapter 14).
    pub is_ref: bool,
    /// The instance of a template this struct is, as `Queue<u8, 4>`.
    pub inst: Option<usize>,
    /// The interfaces it declares after `:` (Chapter 18).
    pub ifaces: Vec<crate::ifaces::DeclIface>,
    /// `@sequence(data, count)`, only in the standard library: the array
    /// field and the count of the elements in use. The struct is indexed,
    /// sliced, walked by `for` and given for a slice as `data[0..count]`.
    pub sequence: Option<(usize, usize)>,
    /// `@text`, only in the standard library: a sequence of bytes that is
    /// valid UTF-8, made from a literal and compared with a `str`.
    pub text: bool,
    /// `@walk(data, count)` instead of `@sequence`: only `for` goes through
    /// the elements, as the pairs of a `Map`.
    pub walk_only: bool,
    /// `@walk(data, count, table, homes)`: the field whose first `homes`
    /// numbers have a bit for each element that is not there, and the one
    /// that says how many they are.
    pub holes: Option<(usize, usize)>,
    /// `@lanes`, only in the standard library: the first field is an array of
    /// numbers, and the operators work on each of them (`Vector<T, N>`).
    pub lanes: bool,
    /// `@release(f)`, only in the standard library: the struct is a resource,
    /// and its function `f` runs when its owner ends (R11).
    pub release: Option<String>,
    /// Set for what a closure is: a struct with what it captured, that is
    /// called (Chapter 22).
    pub closure: Option<ClosureOf>,
    /// `@closure`, only in the standard library: a `Closure<F, N>`.
    pub kept: Option<Kept>,
    /// The struct of a pool, whose one value the program reaches by its
    /// name, and the struct of its handles, which only `add` makes (Chapter
    /// 24).
    pub pool: bool,
    pub handle: bool,
    /// The struct of a pool declared inside another, `Document.Nodes`: a
    /// field, with one value for each value of the struct.
    pub inner: bool,
    /// The field of its struct that gives such a pool its memory.
    pub lender: Option<String>,
    /// Its slices are blocks it asked for itself, of an allocator that is a
    /// constant: a value of the type refers to nothing outside it.
    pub own_blocks: bool,
    /// `@as`, `@packed` and `@align` (Chapter 30).
    pub form: Form,
    /// Of a type that a header of C declares.
    pub c: Option<Box<CShape>>,
}

/// What a type of a header has that its fields do not say.
#[derive(Debug, Clone, Default)]
pub struct CShape {
    /// The header does not have its fields.
    pub blind: bool,
    /// It stands for a function that C receives; `true` when it takes more
    /// arguments after its parameters.
    pub call: Option<bool>,
    /// The fields that have no form in Grizzly, and why.
    pub refused: HashMap<String, String>,
}

/// The part of a C name that a name of the compiler gives: `List#1` is
/// `List_f1` and `Tasks.Id` is `Tasks__Id`.
pub(super) fn c_part(name: &str) -> String {
    name.replace('#', "_f").replace('.', "__")
}

/// What a closure, or a function given by its name, is made of.
#[derive(Debug, Clone)]
pub struct ClosureOf {
    /// The function with its body. Its first parameters are the fields of
    /// the struct, in order; the others are the ones of `sig`.
    pub f: usize,
    pub sig: FnTy,
    /// The function the closure is written in.
    pub home: Option<usize>,
}

/// The type of a function, as a value.
pub fn fn_sig(info: &FnInfo) -> FnTy {
    FnTy {
        params: info.params.iter().map(|p| (p.mode, p.ty.clone())).collect(),
        ret: info.ret.clone(),
    }
}

/// The struct of a closure, or of a function given by its name.
pub fn closure_struct(
    module: usize,
    sigs: &Sigs,
    of: ClosureOf,
    fields: Vec<FieldInfo>,
    c_name: &str,
    span: Span,
) -> StructInfo {
    StructInfo {
        module,
        name: sigs.type_name(&Ty::Fn(Box::new(of.sig.clone()))),
        is_pub: false,
        span,
        fields,
        c_name: format!("{c_name}_env"),
        fns: HashMap::new(),
        zero: false,
        drops: false,
        linear: false,
        is_ref: true,
        inst: None,
        ifaces: Vec::new(),
        sequence: None,
        text: false,
        walk_only: false,
        holes: None,
        lanes: false,
        release: None,
        closure: Some(of),
        kept: None,
        pool: false,
        handle: false,
        inner: false,
        lender: None,
        own_blocks: false,
        form: Form::default(),
        c: None,
    }
}

/// A list that also grows while it is only read: the closures are found
/// while the bodies are checked, and their types are used at once.
pub struct Table<T> {
    first: Vec<T>,
    /// Blocks of 64, 128, 256... places, so what is in them never moves.
    late: Vec<OnceCell<Vec<OnceCell<T>>>>,
    used: Cell<usize>,
}

impl<T> Default for Table<T> {
    fn default() -> Table<T> {
        Table {
            first: Vec::new(),
            late: (0..24).map(|_| OnceCell::new()).collect(),
            used: Cell::new(0),
        }
    }
}

impl<T> From<Vec<T>> for Table<T> {
    fn from(first: Vec<T>) -> Table<T> {
        Table {
            first,
            ..Table::default()
        }
    }
}

impl<T> Table<T> {
    fn place(k: usize) -> (usize, usize) {
        let block = ((k + 64) / 64).ilog2() as usize;
        (block, k + 64 - (64 << block))
    }

    pub fn push(&mut self, v: T) {
        self.first.push(v);
    }

    /// How many are known before the bodies are checked.
    pub fn len(&self) -> usize {
        self.first.len()
    }

    pub fn is_empty(&self) -> bool {
        self.first.is_empty()
    }

    /// The number of a new place, filled later with [`Table::fill`].
    pub(super) fn reserve(&self) -> usize {
        let k = self.used.get();
        self.used.set(k + 1);
        LATE + k
    }

    fn cell(&self, id: usize) -> &OnceCell<T> {
        let (block, i) = Self::place(id - LATE);
        &self.late[block].get_or_init(|| (0..64 << block).map(|_| OnceCell::new()).collect())[i]
    }

    pub(super) fn fill(&self, id: usize, v: T) {
        let _ = self.cell(id).set(v);
    }

    pub fn get(&self, id: usize) -> Option<&T> {
        if id < LATE {
            return self.first.get(id);
        }
        self.cell(id).get()
    }

    /// Every one with its number, the closures last.
    pub fn all(&self) -> impl Iterator<Item = (usize, &T)> {
        let late = (LATE..LATE + self.used.get()).filter_map(|i| Some((i, self.get(i)?)));
        self.first.iter().enumerate().chain(late)
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.all().map(|(_, x)| x)
    }
}

impl<T> std::ops::Index<usize> for Table<T> {
    type Output = T;

    fn index(&self, id: usize) -> &T {
        self.get(id).expect("a declared item")
    }
}

impl<T> std::ops::IndexMut<usize> for Table<T> {
    fn index_mut(&mut self, id: usize) -> &mut T {
        &mut self.first[id]
    }
}

impl StructInfo {
    /// What a field keeps, for whoever asks what the struct refers to: a
    /// block it owns is a part of it, as an array would be.
    pub fn held<'a>(&self, f: &'a FieldInfo) -> &'a Ty {
        match &f.ty {
            Ty::Slice(e, _) if self.own_blocks => e,
            ty => ty,
        }
    }

    /// E0207 for a field that the struct does not have, naming the ones it has.
    pub fn no_field(&self, field: &str, span: Span) -> Diagnostic {
        if let Some(why) = self.c.as_ref().and_then(|c| c.refused.get(field)) {
            return no_form(field, why, span);
        }
        let names: Vec<String> = self
            .fields
            .iter()
            .map(|f| format!("`{}`", f.name))
            .collect();
        let label = match names.len() {
            0 => format!("`{}` has no fields", self.name),
            1 => format!("`{}` has the field {}", self.name, names[0]),
            n => format!(
                "`{}` has the fields {} and {}",
                self.name,
                names[..n - 1].join(", "),
                names[n - 1]
            ),
        };
        Diagnostic::new(
            "E0207",
            span,
            format!("`{}` has no field named `{field}`", self.name),
        )
        .label(label)
    }
}

#[derive(Debug, Clone)]
pub struct VariantInfo {
    pub name: String,
    pub span: Span,
    /// The data the variant carries.
    pub fields: Vec<FieldInfo>,
    /// The number the variant stands for: the declared value, or its
    /// position after the previous one.
    pub value: i128,
}

#[derive(Debug, Clone)]
pub struct EnumInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    /// The integer type after `:`, when the numbers matter.
    pub repr: Option<IntTy>,
    pub variants: Vec<VariantInfo>,
    pub c_name: String,
    /// The functions declared inside the enum, by name.
    pub fns: HashMap<String, usize>,
}

impl EnumInfo {
    /// Whether some variant carries data: the C value is then a tag and a
    /// union, not a plain number.
    pub fn has_data(&self) -> bool {
        self.variants.iter().any(|v| !v.fields.is_empty())
    }

    /// The integer type of the number that says which variant a value is.
    pub fn tag_ty(&self) -> IntTy {
        match self.repr {
            Some(t) => t,
            None if self.variants.len() <= 256 => IntTy::U8,
            None => IntTy::U16,
        }
    }

    pub fn variant(&self, name: &str) -> Option<usize> {
        self.variants.iter().position(|v| v.name == name)
    }
}

/// `type Name = base in lo..hi;`: the values are `lo` to `max`, both
/// included.
#[derive(Debug, Clone)]
pub struct RangeInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub base: IntTy,
    pub lo: i128,
    pub max: i128,
}

impl RangeInfo {
    pub fn holds(&self, v: i128) -> bool {
        v >= self.lo && v <= self.max
    }
}

#[derive(Debug, Clone)]
pub struct ParamInfo {
    pub name: String,
    pub ty: Ty,
    pub mode: ParamMode,
    pub span: Span,
    /// Where `const ref` is written, when it is.
    pub mode_span: Option<Span>,
    /// What a closure captured: always the address of the variable, also
    /// when it is a slice.
    pub captured: bool,
}

impl ParamInfo {
    /// Whether the argument is written with `&`: a `ref` parameter, also
    /// `ref T[]`.
    pub fn takes_amp(&self) -> bool {
        self.mode == ParamMode::Ref
    }

    /// Whether the parameter is a C pointer to the caller's value. A slice is
    /// already a reference and is passed as it is, except `ref str`, which
    /// changes what the caller's variable refers to.
    pub fn by_pointer(&self) -> bool {
        self.captured
            || self.mode != ParamMode::Value
                && !matches!(self.ty, Ty::Slice(_, View::Mut))
                && !matches!(self.ty, Ty::Dyn(..))
    }
}

impl FnInfo {
    /// `E0205` for a function used as a value that a call through a `fn`
    /// could not hold to what its signature says (Chapter 22).
    pub fn not_a_value(&self, span: Span) -> Option<Diagnostic> {
        let why = if !self.contract.is_empty() {
            "a `where`, which only a direct call checks"
        } else if self.from.as_ref().is_some_and(|f| !f.stores.is_empty()) {
            "a `from(a: b)`, which only a direct call follows"
        } else if self.is_unsafe {
            "an `unsafe`, which each call signs"
        } else {
            return None;
        };
        let name = &self.name;
        let word = if self.is_unsafe { "unsafe " } else { "" };
        Some(
            Diagnostic::new(
                "E0205",
                span,
                format!("`{name}` is not a value: it has {why}"),
            )
            .label("used as a value")
            .help(format!(
                "write a closure that calls it: `x => {word}{name}(x)`"
            )),
        )
    }
}

/// Whether a function of the standard library asks for its caller with
/// `@inline`. The attribute means nothing outside the library, where it is
/// refused (`E0217`).
pub fn in_caller(attrs: &[ast::Attr], module: &str) -> bool {
    crate::modules::is_std(module) && attrs.iter().any(|a| a.name == "inline" && !a.has_args)
}

/// Whether a function says with `@no_traps` that it never traps.
pub fn never_traps(attrs: &[ast::Attr]) -> bool {
    attrs.iter().any(|a| a.name == "no_traps")
}

#[derive(Debug, Clone)]
pub struct FnInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    /// Where the declaration starts, where `pub` goes (the fix of `E0302`).
    pub decl: Span,
    /// The library marked it `@inline`: the C compiler places it in every
    /// caller (ADR-0061).
    pub inline: bool,
    /// `@no_traps`: no place of it, nor of what it calls, can trap (Chapter 30).
    pub no_traps: bool,
    /// What it is in C, for one that a header declares (Chapter 30): it has
    /// no body here.
    pub c: Option<Box<Outside>>,
    /// The name that `@export` gives it in C (Chapter 30).
    pub export: Option<String>,
    /// `unsafe`: who calls it signs the call (Chapter 30).
    pub is_unsafe: bool,
    pub params: Vec<ParamInfo>,
    pub ret: Ty,
    pub c_name: String,
    /// The struct or enum the function is declared in.
    pub owner: Option<Ty>,
    /// The span of each `where` condition, in order; the conditions are
    /// typed with the body (Chapter 12).
    pub contract: Vec<Span>,
    /// Set for a `@test` function (Chapter 20).
    pub test: Option<TestInfo>,
    /// The instance of a template the function belongs to.
    pub inst: Option<usize>,
    /// A function of interface `iface` on a parameter of a template, as
    /// `read` on `S` in `log<S: Sensor>`: it has no body and is never emitted.
    pub iface: Option<usize>,
    /// A method whose `where T: I` its instance does not meet: the argument
    /// and the interface. Calling it is `E0702` (Chapter 17).
    pub unmet: Option<(Ty, usize)>,
    /// `from(...)` as written, resolved into `from` once every struct has
    /// its fields (Chapter 18).
    pub from_decl: Option<ast::Origins>,
    pub from: Option<FromInfo>,
}

/// What a module made of a header of C has under a name.
#[derive(Debug, Clone)]
pub enum Outside {
    Fn(crate::cheader::Crossing),
    /// The address of a variable, by its name in the object file: read as a
    /// value, and never called.
    Var(String),
}

/// `from(...)` of a function, by the positions of its parameters
/// (research.md R16).
#[derive(Debug, Clone)]
pub struct FromInfo {
    /// The parameters, and fields of them, the result may refer to;
    /// `None` when `from` names none, and the result may refer to any.
    pub result: Option<Vec<(usize, Vec<usize>)>>,
    /// `dest: origin`: the parameter `dest` may keep references of `origin`.
    pub stores: Vec<(usize, usize)>,
}

/// A `@test` function: the trap it expects, from `@trap(kind)`.
#[derive(Debug, Clone, PartialEq)]
pub struct TestInfo {
    pub trap: Option<String>,
    /// A test that receives bytes, `(const u8[] data)` (Chapter 20).
    pub bytes: bool,
}

impl FnInfo {
    /// A function of a struct or enum whose first parameter is that type:
    /// it is called with a dot on a value (Chapters 8 and 10).
    pub fn is_method(&self) -> bool {
        matches!((&self.owner, self.params.first()), (Some(t), Some(p)) if p.ty == *t)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConstVal {
    Int(i128),
    Float(f64),
    Bool(bool),
    /// A text literal.
    Str(Vec<u8>),
    /// `{}`: every byte zero.
    Zero,
    /// The fields of a struct, in declaration order; `None` for zero.
    Struct(Vec<Option<ConstVal>>),
    Array(Vec<ConstVal>),
    /// The elements a slice of no variable goes over.
    Slice(Vec<ConstVal>),
    /// A variant of an enum, by its place, and its data.
    Enum(usize, Vec<ConstVal>),
    None,
    Some(Box<ConstVal>),
    /// The value of an error union that succeeded, or none of a `void!E`.
    Ok(Option<Box<ConstVal>>),
    Err(Box<ConstVal>),
    /// A function, or a closure that captures nothing.
    Fn(usize),
    /// The value could not be computed; an error was reported.
    Error,
}

impl ConstVal {
    /// Whether it is kept in the memory of the program, rather than written
    /// where it is used.
    pub fn in_memory(&self) -> bool {
        !matches!(
            self,
            ConstVal::Int(_) | ConstVal::Float(_) | ConstVal::Bool(_) | ConstVal::Error
        )
    }

    /// The values inside it.
    pub fn each(&self, f: &mut dyn FnMut(&ConstVal)) {
        match self {
            ConstVal::Struct(items) => items.iter().flatten().for_each(f),
            ConstVal::Array(items) | ConstVal::Slice(items) | ConstVal::Enum(_, items) => {
                items.iter().for_each(f)
            }
            ConstVal::Some(v) | ConstVal::Ok(Some(v)) | ConstVal::Err(v) => f(v),
            _ => {}
        }
    }

    /// The values inside one of type `ty`, each with its type.
    pub fn each_with(&self, sigs: &Sigs, ty: &Ty, f: &mut dyn FnMut(&Ty, &ConstVal)) {
        match (self, ty) {
            (ConstVal::Struct(items), Ty::Struct(s)) => {
                for (field, v) in sigs.structs[s.0].fields.iter().zip(items) {
                    if let Some(v) = v {
                        f(&field.ty, v);
                    }
                }
            }
            (ConstVal::Enum(i, items), Ty::Enum(e)) => {
                let fields = &sigs.enums[e.0].variants[*i].fields;
                for (field, v) in fields.iter().zip(items) {
                    f(&field.ty, v);
                }
            }
            (ConstVal::Array(_), Ty::Array(t, _))
            | (ConstVal::Slice(_), Ty::Slice(t, _))
            | (ConstVal::Some(_), Ty::Opt(t))
            | (ConstVal::Ok(_), Ty::Res(t, _))
            | (ConstVal::Err(_), Ty::Res(_, t)) => self.each(&mut |v| f(t, v)),
            _ => {}
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConstInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub ty: Ty,
    pub value: ConstVal,
    /// Its value is a question of this round (`sigs/asks.rs`).
    pub waits: bool,
    /// A variable of the module, of a type made to be shared (Chapter 26).
    pub global: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemRef {
    Fn(usize),
    Struct(StructId),
    Enum(EnumId),
    Const(usize),
    Range(RangeId),
    /// A generic struct or function (Chapter 17).
    Template(usize),
    /// An interface (Chapter 18).
    Iface(usize),
}

/// An argument of a template: a type, or a value (`None` while the template
/// is checked on its own, before any use gives it one).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GenArg {
    Ty(Ty),
    Val(Option<i128>),
}

/// A parameter of a template.
#[derive(Debug, Clone)]
pub struct TParam {
    pub name: String,
    pub span: Span,
    /// The type of a value parameter, as `usize` in `usize N`.
    pub val_ty: Option<Ty>,
    /// The interfaces it must be, from `T: I` and `where T: I`.
    pub bounds: Vec<usize>,
    /// The function it must be, from `F: bool fn(u8)` (Chapter 22), with the
    /// parameters of the template that checks itself.
    pub func: Option<FnTy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplKind {
    Struct,
    Fn,
    /// Only the names and bounds of the parameters of an interface.
    Iface,
}

/// A generic struct or function: a mould, not a type (Chapter 17).
#[derive(Debug, Clone)]
pub struct TemplateInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub kind: TemplKind,
    /// The position of its declaration among the module's items.
    pub item: usize,
    pub params: Vec<TParam>,
    /// The `where` conditions on values, as `N > 0`.
    pub conds: Vec<ast::Expr>,
    /// The prefix of the C names of its instances.
    pub c_base: String,
    /// For each function of a struct template, the `where T: I` of the
    /// function alone, as (parameter, interface) (Chapter 17).
    pub method_bounds: Vec<Vec<(usize, usize)>>,
    /// `@closure`, only in the standard library: `Closure<F, N>`.
    pub kept: bool,
    /// For a function template, the types of its parameters as written, so
    /// that a value parameter can be deduced from an argument (Chapter 18).
    pub param_types: Vec<ast::TypeExpr>,
    /// For a function written in an interface or a struct, what holds it.
    pub owner: Option<ast::Owner>,
}

/// The names a template's body sees for its parameters, and their arguments.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub template: Option<usize>,
    pub names: Vec<String>,
    pub args: Vec<GenArg>,
    /// The type of each value parameter.
    pub val_tys: Vec<Option<Ty>>,
    /// The interfaces each parameter is known to be in this body: the
    /// template's, and the `where` of the method.
    pub bounds: Vec<Vec<usize>>,
}

impl Env {
    pub fn get(&self, name: &str) -> Option<(usize, &GenArg)> {
        let i = self.names.iter().position(|n| n == name)?;
        Some((i, &self.args[i]))
    }
}

/// A use of a template with its arguments.
#[derive(Debug, Clone)]
pub struct Instance {
    pub template: usize,
    pub args: Vec<GenArg>,
    /// The struct it is, for a struct template.
    pub sid: Option<StructId>,
    /// The function it is, for a function template.
    pub fid: Option<usize>,
    /// The instance that checks the template on its own, with its parameters
    /// as unknowns: its errors are reported, and it is never emitted.
    pub is_abstract: bool,
    /// Where it was asked for first.
    pub asked: Option<Span>,
    /// Its arguments depend on the parameters of another template, as
    /// `Box<T>` in the body of `open_box<T>`: checked, never emitted.
    pub dependent: bool,
}

impl Instance {
    /// Whether the instance reaches the C program.
    pub fn emitted(&self) -> bool {
        !self.is_abstract && !self.dependent
    }
}

/// A function of an instance, with the declaration its body comes from.
#[derive(Debug, Clone)]
pub struct InstFn {
    pub fn_id: usize,
    pub module: usize,
    pub item: usize,
    /// The position of the function inside the struct, for a method.
    pub method: Option<usize>,
    pub env: Env,
    pub is_abstract: bool,
}

pub struct ModSigs {
    pub key: String,
    pub file: FileId,
    /// The package of the module; `grizzly test` runs the tests of the
    /// package being built, not those of its dependencies.
    pub package: usize,
    pub c_prefix: String,
    pub items: HashMap<String, ItemRef>,
    pub imports: HashMap<String, Target>,
    /// Whether one of them is `options`.
    pub options: bool,
    /// The items imported by name, as `Queue` in `import queue: Queue;`, and
    /// the module that declares each (Chapter 13).
    pub named: HashMap<String, usize>,
    /// `pub type int = i32;`, only in the library and in the modules made of
    /// a header of C.
    pub aliases: HashMap<String, ast::Alias>,
    /// The names of a header that have no form in Grizzly, and why.
    pub refused: HashMap<String, String>,
    /// Of a module made of a header of C, what its text does not say.
    pub side: Option<std::rc::Rc<crate::cheader::Side>>,
}

/// `E0805` for a name of a header of C that Grizzly has no form for.
pub(super) fn no_form(name: &str, why: &str, span: Span) -> Diagnostic {
    Diagnostic::new("E0805", span, format!("`{name}` has no form in Grizzly"))
        .label(format!("it is {why}"))
        .help("write a function in C that does this work, and call it")
}
