//! Phase 2: the signature table. Collects the structs, functions and constants
//! of every module with their types. It is the only global phase; the table
//! is immutable afterwards and is all that checking a function body sees.

mod given;
mod kept;

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;

use crate::ast::{self, ArithMode, BinOp, ExprKind, InitItem, ParamMode, TypeExpr, TypeKind, UnOp};
use crate::diag::{Diagnostic, Diags};
use crate::modules::{is_std, plain_name, Program, Target};
use crate::span::{FileId, Span};
use crate::types::{EnumId, FnTy, IntTy, RangeId, StructId, Ty, View};

pub use given::{named_iface, Named};
pub use kept::{AutoKey, Autos, Kept};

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
}

/// The part of a C name that a name of the compiler gives: `List#1` is
/// `List_f1` and `Tasks.Id` is `Tasks__Id`.
fn c_part(name: &str) -> String {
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
        release: None,
        closure: Some(of),
        kept: None,
        pool: false,
        handle: false,
        inner: false,
        lender: None,
        own_blocks: false,
    }
}

/// The first number of the structs and functions made while bodies are
/// checked: those of the closures.
const LATE: usize = 1 << 40;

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
    fn reserve(&self) -> usize {
        let k = self.used.get();
        self.used.set(k + 1);
        LATE + k
    }

    fn cell(&self, id: usize) -> &OnceCell<T> {
        let (block, i) = Self::place(id - LATE);
        &self.late[block].get_or_init(|| (0..64 << block).map(|_| OnceCell::new()).collect())[i]
    }

    fn fill(&self, id: usize, v: T) {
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
    /// already a reference and is passed as it is.
    pub fn by_pointer(&self) -> bool {
        self.captured
            || self.mode != ParamMode::Value
                && !self.ty.is_slice()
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
        } else {
            return None;
        };
        let name = &self.name;
        Some(
            Diagnostic::new(
                "E0205",
                span,
                format!("`{name}` is not a value: it has {why}"),
            )
            .label("used as a value")
            .help(format!("write a closure that calls it: `x => {name}(x)`")),
        )
    }
}

#[derive(Debug, Clone)]
pub struct FnInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    /// Where the declaration starts, where `pub` goes (the fix of `E0302`).
    pub decl: Span,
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

/// The traps a test of this stage can expect with `@trap` (Appendix C).
pub const TRAP_KINDS: [&str; 10] = [
    "overflow", "bounds", "convert", "div", "shift", "empty", "contract", "panic", "utf8", "handle",
];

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
    /// A function, or a closure that captures nothing.
    Fn(usize),
    /// The value could not be computed; an error was reported.
    Error,
}

#[derive(Debug, Clone)]
pub struct ConstInfo {
    pub module: usize,
    pub name: String,
    pub is_pub: bool,
    pub span: Span,
    pub ty: Ty,
    pub value: ConstVal,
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
    /// The items imported by name, as `Queue` in `import queue: Queue;`, and
    /// the module that declares each (Chapter 13).
    pub named: HashMap<String, usize>,
}

/// `fs.Error`, the errors of `std.fs` (ADR-0015): always the first enum.
pub const FS_ERROR: EnumId = EnumId(0);

/// `io.Writer` (Chapter 18): where a `show` writes. In this stage every
/// writer is the standard output.
pub const WRITER: StructId = StructId(0);

fn io_writer() -> StructInfo {
    StructInfo {
        module: 0,
        name: "io.Writer".into(),
        is_pub: true,
        span: Span::new(FileId(0), 0, 0),
        fields: vec![FieldInfo {
            name: "grz_to".into(),
            ty: Ty::Int(IntTy::U8),
            is_pub: false,
            span: Span::new(FileId(0), 0, 0),
            cell: false,
            promise: None,
        }],
        c_name: "grz_io_Writer".into(),
        fns: HashMap::new(),
        zero: true,
        drops: false,
        linear: false,
        is_ref: false,
        inst: None,
        ifaces: Vec::new(),
        sequence: None,
        text: false,
        walk_only: false,
        holes: None,
        release: None,
        closure: None,
        kept: None,
        pool: false,
        handle: false,
        inner: false,
        lender: None,
        own_blocks: false,
    }
}

/// The variants of `fs.Error`, in the order of the numbers the runtime
/// reports (0 is success).
pub const FS_ERRORS: [&str; 4] = ["NotFound", "Denied", "NotText", "Other"];

fn fs_error() -> EnumInfo {
    let span = Span::new(FileId(0), 0, 0);
    EnumInfo {
        module: 0,
        name: "fs.Error".into(),
        is_pub: true,
        span,
        repr: None,
        variants: FS_ERRORS
            .iter()
            .enumerate()
            .map(|(i, n)| VariantInfo {
                name: (*n).into(),
                span,
                fields: Vec::new(),
                value: i as i128,
            })
            .collect(),
        c_name: "grz_fs_Error".into(),
        fns: HashMap::new(),
    }
}

pub type InstKey = (usize, Vec<GenArg>);

/// What a closure is told apart by: where it is written, and the function
/// that is checked, since each instance of a template has its own; none for
/// the value of a constant.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ClosureKey {
    Written(Span, Option<usize>),
    /// A function given by its name to a template.
    Named(usize),
}

/// The struct of a closure, and its function when it is written there.
type ClosureBody = (StructInfo, Option<FnInfo>);

/// What the rounds before this one found (research.md R1): the uses of
/// templates, and the closures those uses may name.
#[derive(Default)]
pub struct Known {
    pub instances: Vec<InstKey>,
    /// Where each one was asked for first.
    asked: HashMap<InstKey, Span>,
    closures: Vec<(ClosureKey, Option<ClosureBody>)>,
    autos: HashMap<AutoKey, Option<u64>>,
    /// The interfaces with arguments, in the order of their numbers, which
    /// the types of the instances may name.
    ifaces: Vec<(usize, Vec<GenArg>)>,
}

/// A closure in the value of a module constant, checked with the bodies.
pub struct ConstClosure {
    pub module: usize,
    pub e: ast::Expr,
    pub sig: FnTy,
    pub id: usize,
}

pub struct Sigs {
    /// The library interfaces first, in the order of `ifaces::CORE`.
    pub ifaces: Table<crate::ifaces::IfaceInfo>,
    /// The number of each `Iterator<u64>`, by the interface and arguments.
    pub iface_index: RefCell<HashMap<(usize, Vec<GenArg>), usize>>,
    /// Whether the functions of every interface are known.
    pub ifaces_known: Cell<bool>,
    /// For a parameter of a template, the functions of the interfaces it is
    /// bound by: (template, parameter) -> name -> function.
    pub param_fns: HashMap<(usize, usize), HashMap<String, usize>>,
    pub extends: Vec<crate::ifaces::ExtendInfo>,
    pub templates: Vec<TemplateInfo>,
    pub instances: Vec<Instance>,
    pub inst_index: HashMap<InstKey, usize>,
    pub inst_fns: Vec<InstFn>,
    /// Uses of templates whose instance does not exist yet, in the order
    /// they were met (research.md R1).
    pub requests: RefCell<Vec<(InstKey, Span)>>,
    /// How many times a use of a template had no instance yet.
    pub missed: Cell<usize>,
    /// The numbers of the closures, by what each one is.
    pub closures: RefCell<HashMap<ClosureKey, usize>>,
    pub const_closures: Vec<ConstClosure>,
    /// What was counted for the `Closure<F, auto>` of the results.
    pub autos: RefCell<Autos>,
    /// The parameters of templates that are `Copy` in the function being
    /// checked, by its own `where` (see [`Sigs::enter`]).
    pub copies: RefCell<Vec<(usize, usize)>>,
    pub modules: Vec<ModSigs>,
    pub structs: Table<StructInfo>,
    pub enums: Vec<EnumInfo>,
    pub ranges: Vec<RangeInfo>,
    pub fns: Table<FnInfo>,
    pub consts: Vec<ConstInfo>,
    pub entry: usize,
    /// The file the types of the pools come from ([`crate::pools`]).
    pub pool_file: Option<crate::span::FileId>,
    /// The type of the values of each pool, where the program wrote it.
    pub pool_values: Vec<Span>,
    /// The entry point, `void main()` of the entry module.
    pub main_fn: Option<usize>,
}

impl Sigs {
    pub fn lookup(&self, module: usize, name: &str) -> Option<ItemRef> {
        let m = &self.modules[module];
        m.items.get(name).copied().or_else(|| {
            // `import sched: Tasks;` brings `Tasks.Id` and `Tasks.Error` too.
            let first = plain_name(name).split('.').next()?;
            let other = *m.named.get(first)?;
            self.modules.get(other)?.items.get(name).copied()
        })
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
        self.fns[f]
            .inst
            .is_some_and(|i| !self.instances[i].is_abstract)
    }

    /// Whether the function belongs to an instance that is never emitted:
    /// the one that checks a template on its own, or one that depends on the
    /// parameters of another template.
    pub fn abstract_inst(&self, f: usize) -> bool {
        // A closure has its number before its body is checked, and what it is
        // only after.
        self.fns
            .get(f)
            .and_then(|f| f.inst)
            .is_some_and(|i| !self.instances[i].emitted())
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

    /// The name of an interface in C: `Show`, or `sensor_Sensor` for one a
    /// module declares.
    /// Whether the interface is `mem.Allocator`, whose tables also tell
    /// whether the allocator is one of the library's (R11).
    pub fn is_mem_allocator(&self, i: usize) -> bool {
        let f = &self.ifaces[i];
        f.name == "Allocator" && f.module.is_some_and(|m| self.modules[m].key == "std.mem")
    }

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
            Ty::Struct(s) => self.structs[s.0].name.clone(),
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
    /// the original: the value holds a `ref dyn` that may change what it
    /// points to, or a `@cell` field, as the mark of an arena, which two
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
            Ty::Struct(s) => self.structs[s.0]
                .fields
                .iter()
                .any(|f| f.cell || self.has_cell(&f.ty, seen)),
            _ => false,
        }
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
    fn linear_kept(&self, ty: &Ty, what: &str, span: Span) -> Option<Diagnostic> {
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
                info.release.is_some() || info.kept.is_some() || info.drops || info.linear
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
                f.test.is_some() && crate::modules::is_own(self.modules[f.module].package)
            })
            .map(|(id, f)| {
                let name = crate::docs::test_name(&f.name).unwrap_or_else(|| f.name.clone());
                (id, format!("{}.{name}", self.modules[f.module].key))
            })
            .collect()
    }
}

/// Builds the signature table of a loaded program.
/// `for_tests` builds the program of `grizzly test`, which needs no `main`.
pub fn collect(prog: &Program, known: &Known, diags: &mut Diags, for_tests: bool) -> Sigs {
    let mut sigs = Sigs {
        ifaces: crate::ifaces::core_ifaces().into(),
        iface_index: RefCell::new(HashMap::new()),
        ifaces_known: Cell::new(false),
        param_fns: HashMap::new(),
        extends: Vec::new(),
        templates: Vec::new(),
        instances: Vec::new(),
        inst_index: HashMap::new(),
        inst_fns: Vec::new(),
        requests: RefCell::new(Vec::new()),
        missed: Cell::new(0),
        closures: RefCell::new(HashMap::new()),
        const_closures: Vec::new(),
        autos: RefCell::new(Autos {
            counted: known.autos.clone(),
            missing: Vec::new(),
        }),
        copies: RefCell::new(Vec::new()),
        modules: Vec::new(),
        structs: vec![io_writer()].into(),
        enums: vec![fs_error()],
        ranges: Vec::new(),
        fns: Table::default(),
        consts: Vec::new(),
        entry: prog.entry,
        pool_file: prog.pool_file,
        pool_values: crate::pools::values(prog.modules.iter().map(|m| &m.ast)),
        main_fn: None,
    };
    for (key, info) in &known.closures {
        let id = sigs.closure_id(key.clone());
        if let Some((s, f)) = info {
            sigs.keep_closure(id, s.clone(), f.clone());
        }
    }
    // Names first, so that types and constants can refer to items declared
    // anywhere, in any module.
    let no_conds = Vec::new();
    for (mi, m) in prog.modules.iter().enumerate() {
        let mut items = HashMap::new();
        for (ii, item) in m.ast.items.iter().enumerate() {
            let (name, span) = match item {
                ast::Item::Fn(f) => (&f.name, f.name_span),
                ast::Item::Struct(s) => (&s.name, s.name_span),
                ast::Item::Enum(e) => (&e.name, e.name_span),
                ast::Item::Const(c) => (&c.name, c.name_span),
                ast::Item::Range(r) => (&r.name, r.name_span),
                ast::Item::Interface(i) => (&i.name, i.name_span),
                ast::Item::Extend(_) | ast::Item::Pool(_) => continue,
            };
            // A method with parameters of its own shares its name with none
            // of the others.
            let also = match item {
                ast::Item::Fn(f) => match &f.owner {
                    Some(ast::Owner::Method(owner, _)) => m.ast.items.iter().any(|o| {
                        let (n, fns) = match o {
                            ast::Item::Struct(s) => (&s.name, &s.fns),
                            ast::Item::Enum(e) => (&e.name, &e.fns),
                            _ => return false,
                        };
                        n == owner && fns.iter().any(|g| g.name == plain_name(name))
                    }),
                    _ => false,
                },
                _ => false,
            };
            if also || items.contains_key(name) {
                let name = plain_name(name);
                diags.push(
                    Diagnostic::new("E0102", span, format!("`{name}` is declared twice"))
                        .label("a second declaration of this name"),
                );
                continue;
            }
            let generics = match item {
                ast::Item::Fn(f) => Some((&f.generics, TemplKind::Fn, f.is_pub, &f.contract)),
                ast::Item::Struct(s) => Some((&s.generics, TemplKind::Struct, s.is_pub, &s.conds)),
                ast::Item::Interface(i) => {
                    Some((&i.generics, TemplKind::Iface, i.is_pub, &no_conds))
                }
                _ => None,
            };
            if let Some((g, kind, is_pub, conds)) = generics.filter(|g| !g.0.is_empty()) {
                sigs.templates.push(TemplateInfo {
                    module: mi,
                    name: name.clone(),
                    is_pub,
                    span,
                    kind,
                    item: ii,
                    params: g
                        .iter()
                        .map(|p| TParam {
                            name: p.name.clone(),
                            span: p.span,
                            val_ty: None,
                            bounds: Vec::new(),
                            func: None,
                        })
                        .collect(),
                    conds: if kind == TemplKind::Struct {
                        conds.clone()
                    } else {
                        Vec::new()
                    },
                    method_bounds: Vec::new(),
                    kept: is_std(&m.key)
                        && matches!(item, ast::Item::Struct(s) if s.attrs.iter().any(|a| a.name == "closure")),
                    c_base: format!("{}_{}", m.c_prefix, c_part(name)),
                    param_types: match item {
                        ast::Item::Fn(f) => f.params.iter().map(|p| p.ty.clone()).collect(),
                        _ => Vec::new(),
                    },
                    owner: match item {
                        ast::Item::Fn(f) => f.owner.clone(),
                        _ => None,
                    },
                });
                if kind != TemplKind::Iface {
                    items.insert(name.clone(), ItemRef::Template(sigs.templates.len() - 1));
                    continue;
                }
            }
            let r = match item {
                ast::Item::Fn(f) => {
                    let c_name = if mi == prog.entry && f.name == "main" {
                        "grz_main".to_string()
                    } else {
                        format!("{}_{}", m.c_prefix, f.name)
                    };
                    sigs.fns.push(FnInfo {
                        module: mi,
                        name: f.name.clone(),
                        is_pub: f.is_pub,
                        span: f.name_span,
                        decl: f.ret.span,
                        params: Vec::new(),
                        ret: Ty::Void,
                        c_name,
                        owner: None,
                        contract: f.contract.iter().map(|c| c.span).collect(),
                        test: None,
                        inst: None,
                        iface: None,
                        unmet: None,
                        from_decl: None,
                        from: None,
                    });
                    ItemRef::Fn(sigs.fns.len() - 1)
                }
                ast::Item::Struct(s) => {
                    let sid = StructId(sigs.structs.len());
                    let struct_c = format!("{}_{}", m.c_prefix, c_part(&s.name));
                    let mut fns = HashMap::new();
                    for f in &s.fns {
                        if fns.contains_key(&f.name) {
                            diags.push(
                                Diagnostic::new(
                                    "E0102",
                                    f.name_span,
                                    format!("`{}` is declared twice in `{}`", f.name, s.name),
                                )
                                .label("a second function with this name in the struct"),
                            );
                            continue;
                        }
                        sigs.fns.push(FnInfo {
                            module: mi,
                            name: f.name.clone(),
                            is_pub: f.is_pub,
                            span: f.name_span,
                            decl: f.ret.span,
                            params: Vec::new(),
                            ret: Ty::Void,
                            c_name: format!("{struct_c}_{}", f.name.replace('#', "_q")),
                            owner: Some(Ty::Struct(sid)),
                            contract: f.contract.iter().map(|c| c.span).collect(),
                            test: None,
                            inst: None,
                            iface: None,
                            unmet: None,
                            from_decl: None,
                            from: None,
                        });
                        fns.insert(f.name.clone(), sigs.fns.len() - 1);
                    }
                    let places = crate::pools::has_attr(s, "places", prog.pool_file);
                    sigs.structs.push(StructInfo {
                        module: mi,
                        name: plain_name(&s.name).to_string(),
                        is_pub: s.is_pub,
                        span: s.name_span,
                        fields: Vec::new(),
                        c_name: struct_c,
                        fns,
                        zero: names(s, "Zero"),
                        drops: names(s, "Drop"),
                        linear: names(s, "Linear"),
                        is_ref: s.is_ref,
                        inst: None,
                        ifaces: Vec::new(),
                        sequence: None,
                        text: false,
                        walk_only: false,
                        holes: None,
                        release: None,
                        closure: None,
                        kept: None,
                        pool: places && !s.name.contains('.'),
                        lender: m.ast.items.iter().find_map(|i| match i {
                            ast::Item::Struct(o) => o.pools.iter().find_map(|p| {
                                let own = places && s.name == format!("{}.{}", o.name, p.name);
                                own.then(|| crate::pools::lender(p, o).map(String::from))?
                            }),
                            _ => None,
                        }),
                        inner: places && s.name.contains('.'),
                        own_blocks: places
                            && !s.fields.iter().any(|f| f.name == crate::pools::ALLOC),
                        handle: crate::pools::has_attr(s, "handle", prog.pool_file),
                    });
                    ItemRef::Struct(sid)
                }
                ast::Item::Enum(e) => {
                    let eid = EnumId(sigs.enums.len());
                    let enum_c = format!("{}_{}", m.c_prefix, c_part(&e.name));
                    let mut fns = HashMap::new();
                    for f in &e.fns {
                        if fns.contains_key(&f.name) {
                            diags.push(
                                Diagnostic::new(
                                    "E0102",
                                    f.name_span,
                                    format!("`{}` is declared twice in `{}`", f.name, e.name),
                                )
                                .label("a second function with this name in the enum"),
                            );
                            continue;
                        }
                        sigs.fns.push(FnInfo {
                            module: mi,
                            name: f.name.clone(),
                            is_pub: f.is_pub,
                            span: f.name_span,
                            decl: f.ret.span,
                            params: Vec::new(),
                            ret: Ty::Void,
                            c_name: format!("{enum_c}_{}", f.name),
                            owner: Some(Ty::Enum(eid)),
                            contract: f.contract.iter().map(|c| c.span).collect(),
                            test: None,
                            inst: None,
                            iface: None,
                            unmet: None,
                            from_decl: None,
                            from: None,
                        });
                        fns.insert(f.name.clone(), sigs.fns.len() - 1);
                    }
                    sigs.enums.push(EnumInfo {
                        module: mi,
                        name: e.name.clone(),
                        is_pub: e.is_pub,
                        span: e.name_span,
                        repr: None,
                        variants: Vec::new(),
                        c_name: enum_c,
                        fns,
                    });
                    ItemRef::Enum(eid)
                }
                ast::Item::Interface(i) => {
                    sigs.ifaces.push(crate::ifaces::IfaceInfo {
                        module: Some(mi),
                        name: i.name.clone(),
                        is_pub: i.is_pub,
                        span: i.name_span,
                        core: None,
                        fns: Vec::new(),
                        template: (!i.generics.is_empty()).then(|| sigs.templates.len() - 1),
                        of: None,
                        made: OnceCell::new(),
                        given: Vec::new(),
                        table: OnceCell::new(),
                    });
                    ItemRef::Iface(sigs.ifaces.len() - 1)
                }
                ast::Item::Extend(_) | ast::Item::Pool(_) => continue,
                ast::Item::Const(c) => {
                    sigs.consts.push(ConstInfo {
                        module: mi,
                        name: c.name.clone(),
                        is_pub: c.is_pub,
                        span: c.name_span,
                        ty: Ty::Error,
                        value: ConstVal::Error,
                    });
                    ItemRef::Const(sigs.consts.len() - 1)
                }
                ast::Item::Range(r) => {
                    sigs.ranges.push(RangeInfo {
                        module: mi,
                        name: r.name.clone(),
                        is_pub: r.is_pub,
                        span: r.name_span,
                        base: IntTy::I32,
                        lo: 0,
                        max: 0,
                    });
                    ItemRef::Range(RangeId(sigs.ranges.len() - 1))
                }
            };
            items.insert(name.clone(), r);
        }
        sigs.modules.push(ModSigs {
            key: m.key.clone(),
            file: m.file,
            package: m.package,
            c_prefix: m.c_prefix.clone(),
            items,
            imports: m.imports.iter().map(|(a, t, _)| (a.clone(), *t)).collect(),
            named: m
                .ast
                .imports
                .iter()
                .filter_map(|imp| {
                    let alias = imp.name();
                    match m.imports.iter().find(|(a, _, _)| a == alias)?.1 {
                        Target::Module(other) => Some((imp, other)),
                        _ => None,
                    }
                })
                .flat_map(|(imp, other)| imp.names.iter().map(move |(n, _)| (n.clone(), other)))
                .collect(),
        });
    }
    // The names imported one by one exist and are public.
    for (mi, m) in prog.modules.iter().enumerate() {
        for imp in &m.ast.imports {
            for (n, span) in &imp.names {
                let Some(&other) = sigs.modules[mi].named.get(n) else {
                    continue;
                };
                if crate::names::is_cursor(n) {
                    crate::cursor::found(
                        true,
                        crate::cursor::Cursor {
                            module: mi,
                            owner: None,
                            env: Env::default(),
                            place: crate::cursor::Place::Module(Target::Module(other)),
                        },
                    );
                }
                match sigs.modules[other].items.get(n).copied() {
                    None => diags.push(
                        Diagnostic::new(
                            "E0101",
                            *span,
                            format!("the module `{}` has no `{n}`", sigs.modules[other].key),
                        )
                        .label("not found"),
                    ),
                    Some(item) if !sigs.item_is_pub(item) => diags.push(
                        Diagnostic::new(
                            "E0302",
                            *span,
                            format!(
                                "`{n}` is private to the module `{}`",
                                sigs.modules[other].key
                            ),
                        )
                        .label("not `pub`"),
                    ),
                    Some(_) => {}
                }
            }
        }
    }
    // The ranges, which every other type may use.
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            if let ast::Item::Range(r) = item {
                if let Some(ItemRef::Range(id)) = sigs.lookup(mi, &r.name) {
                    if sigs.ranges[id.0].span == r.name_span {
                        range_bounds(&mut sigs, mi, id, r, diags);
                    }
                }
            }
        }
    }
    // The types of the value parameters of the templates.
    for t in 0..sigs.templates.len() {
        let (mi, ii) = (sigs.templates[t].module, sigs.templates[t].item);
        let g = match &prog.modules[mi].ast.items[ii] {
            ast::Item::Fn(f) => &f.generics,
            ast::Item::Struct(s) => &s.generics,
            ast::Item::Interface(i) => &i.generics,
            _ => continue,
        };
        for (pi, p) in g.iter().enumerate() {
            if let Some(te) = &p.value_ty {
                let ty = resolve_type(&sigs, mi, None, &Env::default(), te, false, diags);
                if !matches!(ty, Ty::Int(_) | Ty::Bool | Ty::Error) {
                    diags.push(
                        Diagnostic::new(
                            "E0201",
                            te.span,
                            "a value parameter is an integer or a `bool`",
                        )
                        .label(format!("`{}`", sigs.type_name(&ty))),
                    );
                }
                sigs.templates[t].params[pi].val_ty = Some(ty);
            }
        }
    }
    // Constant values, in an order that follows their dependencies. The
    // constants of an integer, `bool` or ranged type come first, before any field or
    // signature, because a length or a value argument may name them
    // (`u8[MAX]`, `Shelf<u8, lim.CAP>`); the others follow the types.
    let decls: Vec<(usize, &ast::ConstDecl)> = prog
        .modules
        .iter()
        .enumerate()
        .flat_map(|(mi, m)| {
            m.ast.items.iter().filter_map(move |it| match it {
                ast::Item::Const(c) => Some((mi, c)),
                _ => None,
            })
        })
        .collect();
    let mut state = vec![0u8; sigs.consts.len()];
    for (mi, c) in &decls {
        if !matches!(c.ty.kind, ast::TypeKind::Named(..)) {
            continue;
        }
        if let Some(ItemRef::Const(id)) = sigs.lookup(*mi, &c.name) {
            if sigs.consts[id].span == c.name_span {
                // Errors in the type are reported once, by the later pass.
                let mut quiet = Diags::default();
                let ty = resolve_type(&sigs, *mi, None, &Env::default(), &c.ty, false, &mut quiet);
                if matches!(ty, Ty::Int(_) | Ty::Bool | Ty::Ranged(_)) {
                    sigs.consts[id].ty = ty;
                }
            }
        }
    }
    for (mi, c) in &decls {
        if let Some(ItemRef::Const(id)) = sigs.lookup(*mi, &c.name) {
            if sigs.consts[id].span == c.name_span && !sigs.consts[id].ty.is_error() {
                eval_const(&mut sigs, &decls, id, &mut state, diags);
            }
        }
    }
    // The interfaces with arguments the rounds before named, which the types
    // of the instances below may name too: their numbers do not change.
    for (base, args) in &known.ifaces {
        sigs.iface_of(*base, args.clone());
    }
    // The functions of the `extend`s have their numbers before those of the
    // instances, which grow from one round to the next.
    let ext_fns = reserve_extends(&mut sigs, prog);
    // The instances: first the one that checks each template on its own,
    // then every use found by the earlier rounds, in the order they were
    // found, so that their numbers do not change from one round to the next.
    for t in 0..sigs.templates.len() {
        if sigs.templates[t].kind == TemplKind::Iface {
            continue;
        }
        let args = abstract_args(&sigs.templates[t], t);
        make_instance(&mut sigs, prog, t, args, true);
    }
    for (t, args) in &known.instances {
        if !sigs.inst_index.contains_key(&(*t, args.clone())) && *t < sigs.templates.len() {
            make_instance(&mut sigs, prog, *t, args.clone(), false);
        }
    }
    // The interfaces: the functions each requires, the bounds of the
    // parameters of templates, and what every struct declares.
    iface_signatures(&mut sigs, prog, diags);
    sigs.ifaces_known.set(true);
    template_bounds(&mut sigs, prog, diags);
    instance_bounds(&mut sigs);
    collect_extends(&mut sigs, prog, &ext_fns, diags);
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Struct(sd) = item else {
                continue;
            };
            if !sd.generics.is_empty() {
                continue;
            }
            let Some(ItemRef::Struct(id)) = sigs.lookup(mi, &sd.name) else {
                continue;
            };
            if sigs.structs[id.0].span == sd.name_span {
                sigs.structs[id.0].ifaces = decl_ifaces(&sigs, mi, &Env::default(), sd, diags);
            }
        }
    }
    for i in 0..sigs.instances.len() {
        let inst = &sigs.instances[i];
        let (Some(sid), t) = (inst.sid, inst.template) else {
            continue;
        };
        let info = &sigs.templates[t];
        let ast::Item::Struct(sd) = &prog.modules[info.module].ast.items[info.item] else {
            continue;
        };
        let env = template_env(info, t, &inst.args);
        let mut quiet = Diags::default();
        let d = if inst.is_abstract {
            &mut *diags
        } else {
            &mut quiet
        };
        let ifaces = decl_ifaces(&sigs, info.module, &env, sd, d);
        sigs.structs[sid.0].ifaces = ifaces;
    }
    // Then the types of fields, parameters, results and constants.
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            match item {
                ast::Item::Fn(f) => {
                    let Some(ItemRef::Fn(id)) = sigs.lookup(mi, &f.name) else {
                        continue;
                    };
                    if sigs.fns[id].span != f.name_span {
                        continue;
                    }
                    let (params, ret) = fn_signature(&sigs, mi, None, &Env::default(), f, diags);
                    sigs.fns[id].test = test_info(f, &params, &ret, diags);
                    sigs.fns[id].params = params;
                    sigs.fns[id].from_decl = f.from.clone();
                    sigs.fns[id].ret = ret;
                }
                ast::Item::Struct(s) => {
                    let Some(ItemRef::Struct(id)) = sigs.lookup(mi, &s.name) else {
                        continue;
                    };
                    if sigs.structs[id.0].span != s.name_span {
                        continue;
                    }
                    let mut fields: Vec<FieldInfo> = Vec::new();
                    let owner = Ty::Struct(id);
                    for f in &s.fields {
                        let info = field_info(&sigs, mi, Some(&owner), &Env::default(), f, diags);
                        if fields.iter().any(|x| x.name == f.name) {
                            diags.error(
                                "E0102",
                                f.span,
                                format!("field `{}` is declared twice", f.name),
                            );
                        }
                        fields.push(info);
                    }
                    // A field and a function of the same struct never share a
                    // name, so `p.len` and `p.len()` cannot mean different things.
                    for f in &s.fns {
                        if fields.iter().any(|x| x.name == f.name) {
                            diags.push(
                                Diagnostic::new(
                                    "E0102",
                                    f.name_span,
                                    format!(
                                        "`{}` is both a field and a function of `{}`",
                                        f.name, s.name
                                    ),
                                )
                                .label("a function with the name of a field")
                                .help(format!(
                                    "give the function another name, such as `get_{}`",
                                    f.name
                                )),
                            );
                        }
                    }
                    if sigs.structs[id.0].pool || sigs.structs[id.0].inner {
                        pool_places(&fields, s, diags);
                    }
                    pool_lenders(&sigs, mi, &fields, s, diags);
                    let attrs = struct_attrs(&sigs, mi, s, &fields, diags);
                    attrs.keep_in(&mut sigs.structs[id.0]);
                    let info = &mut sigs.structs[id.0];
                    let grows = |f: &FieldInfo| {
                        f.name == crate::pools::VALUES && matches!(f.ty, Ty::Slice(..))
                    };
                    if info.inner || info.pool && fields.iter().any(grows) {
                        info.release = Some(crate::pools::END.into());
                    }
                    info.fields = fields;
                    for f in &s.fns {
                        let Some(&fid) = sigs.structs[id.0].fns.get(&f.name) else {
                            continue;
                        };
                        if sigs.fns[fid].span != f.name_span {
                            continue;
                        }
                        let (params, ret) =
                            fn_signature(&sigs, mi, Some(&owner), &Env::default(), f, diags);
                        sigs.fns[fid].params = params;
                        sigs.fns[fid].from_decl = f.from.clone();
                        sigs.fns[fid].ret = ret;
                    }
                }
                ast::Item::Enum(e) => {
                    let Some(ItemRef::Enum(id)) = sigs.lookup(mi, &e.name) else {
                        continue;
                    };
                    if sigs.enums[id.0].span != e.name_span {
                        continue;
                    }
                    enum_variants(&mut sigs, mi, id, e, diags);
                    let owner = Ty::Enum(id);
                    for f in &e.fns {
                        let Some(&fid) = sigs.enums[id.0].fns.get(&f.name) else {
                            continue;
                        };
                        if sigs.fns[fid].span != f.name_span {
                            continue;
                        }
                        let (params, ret) =
                            fn_signature(&sigs, mi, Some(&owner), &Env::default(), f, diags);
                        sigs.fns[fid].params = params;
                        sigs.fns[fid].from_decl = f.from.clone();
                        sigs.fns[fid].ret = ret;
                    }
                }
                ast::Item::Range(_)
                | ast::Item::Interface(_)
                | ast::Item::Extend(_)
                | ast::Item::Pool(_) => {}

                ast::Item::Const(c) => {
                    let Some(ItemRef::Const(id)) = sigs.lookup(mi, &c.name) else {
                        continue;
                    };
                    if sigs.consts[id].span != c.name_span || state[id] == 2 {
                        continue;
                    }
                    sigs.consts[id].ty =
                        resolve_type(&sigs, mi, None, &Env::default(), &c.ty, false, diags);
                }
            }
        }
    }
    instance_signatures(&mut sigs, prog, known, diags);
    // The `where` of each method of an instance, told again now that every
    // struct has its fields: a struct that holds a file is not `Copy`, and
    // that was not known when the instance was made.
    for k in 0..sigs.inst_fns.len() {
        let (fid, Some(m)) = (sigs.inst_fns[k].fn_id, sigs.inst_fns[k].method) else {
            continue;
        };
        let Some(i) = sigs.fns[fid].inst else {
            continue;
        };
        let inst = &sigs.instances[i];
        let bounds = sigs.templates[inst.template]
            .method_bounds
            .get(m)
            .cloned()
            .unwrap_or_default();
        let mut unmet = None;
        for (p, need) in bounds {
            if let Some(GenArg::Ty(a)) = inst.args.get(p) {
                if !sigs.implements(a, need, &Env::default()) {
                    unmet = Some((a.clone(), need));
                    break;
                }
            }
        }
        sigs.fns[fid].unmet = unmet;
    }
    for k in 0..sigs.extends.len() {
        let x = sigs.extends[k].clone();
        let ast::Item::Extend(decl) = &prog.modules[x.module].ast.items[x.item] else {
            continue;
        };
        for f in &decl.fns {
            let Some(&fid) = x.fns.get(&f.name) else {
                continue;
            };
            if sigs.fns[fid].span != f.name_span {
                continue;
            }
            let (params, ret) =
                fn_signature(&sigs, x.module, Some(&x.ty), &Env::default(), f, diags);
            sigs.fns[fid].params = params;
            sigs.fns[fid].from_decl = f.from.clone();
            sigs.fns[fid].ret = ret;
        }
    }
    resolve_froms(&mut sigs, diags);
    given::given_tables(&mut sigs);
    check_decl_ifaces(&sigs, diags);
    check_extends(&sigs, diags);
    given::check_given(&sigs, diags);
    check_recursive_structs(&mut sigs, diags);
    check_ref_structs(&sigs, prog, diags);
    // The other constant values, now that every type is known.
    for (mi, c) in &decls {
        if let Some(ItemRef::Const(id)) = sigs.lookup(*mi, &c.name) {
            if sigs.consts[id].span == c.name_span {
                eval_const(&mut sigs, &decls, id, &mut state, diags);
            }
        }
    }
    // The entry point.
    match sigs.lookup(prog.entry, "main") {
        Some(ItemRef::Fn(f)) => {
            let info = &sigs.fns[f];
            let void = match &info.ret {
                Ty::Void => true,
                Ty::Res(t, _) => **t == Ty::Void,
                _ => false,
            };
            // The arguments of the program are the only parameter.
            let args = Ty::Slice(Box::new(Ty::str()), View::Const);
            let takes = match &info.params[..] {
                [] => true,
                [p] => p.ty == args && p.mode == ParamMode::Value,
                _ => false,
            };
            if !void || !takes {
                let mut d = Diagnostic::new(
                    "E0205",
                    info.span,
                    "`main` must be `void main()` or `void main(const str[] args)`",
                );
                d = if void {
                    d.label("the only parameter is the arguments of the program")
                } else {
                    d.label("`main` returns no value, only an error: `void!E`")
                };
                diags.push(d.help(
                    "write `void main(const str[] args)`: `args[0]` is the first argument typed after the name of the program",
                ));
            }
            sigs.main_fn = Some(f);
        }
        _ if for_tests => {}
        _ => {
            let file = prog.modules[prog.entry].file;
            diags.push(Diagnostic::new(
                "E0101",
                Span::new(file, 0, 0),
                "the program has no `void main()`",
            ));
        }
    }
    sigs
}

/// The attributes of a function (Chapter 20, Appendix D): `@test`, with no
/// parameters and `void` or `void!E`, and `@trap(kind)` with it. Every other
/// attribute, and every misuse, is E0217.
fn test_info(
    f: &ast::FnDecl,
    params: &[ParamInfo],
    ret: &Ty,
    diags: &mut Diags,
) -> Option<TestInfo> {
    let mut test = None;
    let mut trap: Option<&ast::Attr> = None;
    for a in &f.attrs {
        match a.name.as_str() {
            "test" if a.has_args => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@test` takes no arguments")
                        .label("write `@test` alone"),
                );
            }
            "test" if test.is_some() => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@test` is written twice")
                        .label("a second `@test`"),
                );
            }
            "test" => test = Some(a),
            "trap" if trap.is_some() => {
                diags.push(
                    Diagnostic::new("E0217", a.span, "`@trap` is written twice")
                        .label("a second `@trap`"),
                );
            }
            "trap" => {
                if test.is_some() {
                    diags.push(
                        Diagnostic::new("E0217", a.span, "`@trap` goes before `@test`")
                            .label("move it above `@test`"),
                    );
                }
                match &a.arg {
                    Some((kind, _)) if TRAP_KINDS.contains(&kind.as_str()) => {}
                    Some((kind, span)) => diags.push(
                        Diagnostic::new(
                            "E0217",
                            *span,
                            format!("`{kind}` is not a trap a test can expect"),
                        )
                        .label("not a trap of this stage")
                        .help(format!(
                            "one of {}",
                            TRAP_KINDS.map(|k| format!("`{k}`")).join(", ")
                        )),
                    ),
                    None => diags.push(
                        Diagnostic::new(
                            "E0217",
                            a.span,
                            "`@trap` needs the kind of trap, as in `@trap(bounds)`",
                        )
                        .label("which trap the test expects"),
                    ),
                }
                trap = Some(a);
            }
            "pure" | "changes" => {
                diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not allowed here", a.name),
                    )
                    .label("what a function changes is found by the compiler")
                    .help("it goes on a field that keeps a function, or in an interface"),
                );
            }
            "at" | "packed" | "align" | "as" | "bits" | "export" | "deprecated" | "bench" => {
                diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not available yet", a.name),
                    )
                    .label("this stage accepts only `@test` and `@trap`"),
                );
            }
            other => {
                diags.push(
                    Diagnostic::new("E0217", a.span, format!("`@{other}` is not an attribute"))
                        .label("unknown attribute")
                        .help("the attributes are listed in Appendix D"),
                );
            }
        }
    }
    let Some(t) = test else {
        if let Some(a) = trap {
            diags.push(
                Diagnostic::new("E0217", a.span, "`@trap` is only allowed on a test")
                    .label("add `@test` to make this function a test"),
            );
        }
        return None;
    };
    let void = match ret {
        Ty::Void => true,
        Ty::Res(v, _) => **v == Ty::Void,
        _ => false,
    };
    if f.name == "main" {
        diags.push(
            Diagnostic::new("E0217", t.span, "`main` cannot be a test")
                .label("the program starts at `main`; give the test another name"),
        );
        return None;
    }
    // The only parameter a test takes is the bytes of its input.
    let bytes = matches!(params, [p] if p.ty == Ty::bytes() && p.mode == ParamMode::Value);
    if !(params.is_empty() || bytes) || !void {
        diags.push(
            Diagnostic::new("E0217", t.span, format!("`{}` cannot be a test", f.name))
                .label("a test takes no parameters, or only `const u8[] data`, and returns `void` or `void!E`"),
        );
        return None;
    }
    if let (true, Some(a)) = (bytes, trap) {
        diags.push(
            Diagnostic::new(
                "E0217",
                a.span,
                "a test that receives bytes cannot expect a trap",
            )
            .label("it asserts that no input stops it with a trap")
            .help("remove `@trap`, or the parameter"),
        );
        return None;
    }
    Some(TestInfo {
        trap: trap.and_then(|a| a.arg.as_ref()).map(|(k, _)| k.clone()),
        bytes,
    })
}

/// A struct or an enum cannot contain itself by value.
/// E0704 and E0705: a struct has every function the interfaces it declares
/// require, with their signatures, and no two of them require the same name
/// (Chapter 18). A template is checked through its abstract instance.
fn check_decl_ifaces(sigs: &Sigs, diags: &mut Diags) {
    use crate::ifaces::{subst_self, Core};
    for (si, info) in sigs.structs.all() {
        if info.inst.is_some_and(|i| !sigs.instances[i].is_abstract) {
            continue;
        }
        let me = Ty::Struct(StructId(si));
        let held = info.fields.iter().filter(|f| sigs.is_linear(&f.ty));
        for f in held.filter(|_| !info.linear && info.closure.is_none()) {
            let ty = sigs.type_name(&f.ty);
            diags.push(
                Diagnostic::new(
                    "E0510",
                    f.span,
                    format!(
                        "`{}` holds a `{ty}` and does not declare `Linear`",
                        info.name
                    ),
                )
                .label("could be left behind with the struct")
                .help(format!("declare `struct {} : Linear`", info.name)),
            );
        }
        let env = info
            .inst
            .map(|i| {
                let t = sigs.instances[i].template;
                template_env(&sigs.templates[t], t, &sigs.instances[i].args)
            })
            .unwrap_or_default();
        'each: for (k, d) in info.ifaces.iter().enumerate() {
            let iface = &sigs.ifaces[d.iface];
            // `Eq` and `Hash` are derived from the fields when the struct
            // writes no function for them.
            let derived = matches!(iface.core, Some(Core::Eq | Core::Hash))
                && iface.fns.iter().all(|f| !info.fns.contains_key(&f.name));
            let (iname, required) = (sigs.iface_name(d.iface), sigs.iface_fns(d.iface));
            if matches!(iface.core, Some(Core::Drop | Core::Linear)) {
                let why = if !d.cond.is_empty() {
                    Some("for every value of the type, with no condition")
                } else if iface.core == Some(Core::Linear) && info.drops {
                    Some("alone: `Drop` says what happens when a value is forgotten, and `Linear` that it cannot be")
                } else {
                    None
                };
                if let Some(why) = why {
                    diags.push(
                        Diagnostic::new(
                            "E0704",
                            d.span,
                            format!("`{}` cannot declare `{iname}` here", info.name),
                        )
                        .label(format!("`{iname}` is declared {why}")),
                    );
                    continue;
                }
            }
            for (j, other) in info.ifaces.iter().enumerate().take(k) {
                let _ = j;
                let shared = sigs
                    .iface_fns(other.iface)
                    .iter()
                    .find(|f| required.iter().any(|g| g.name == f.name));
                if sigs.iface_parts(other.iface).0 == sigs.iface_parts(d.iface).0 {
                    diags.push(already_is(sigs, &me, other.iface, d.span));
                    continue 'each;
                }
                if let Some(f) = shared {
                    diags.push(
                        Diagnostic::new(
                            "E0705",
                            d.span,
                            format!(
                                "`{}` and `{}` both require a function named `{}`",
                                sigs.iface_name(other.iface),
                                iname,
                                f.name
                            ),
                        )
                        .label(format!("the second interface with `{}`", f.name))
                        .help(format!(
                            "declare one of them on a struct that holds a `{}`",
                            info.name
                        )),
                    );
                }
            }
            if derived {
                if !sigs.implements(&me, d.iface, &env) {
                    diags.push(
                        Diagnostic::new(
                            "E0704",
                            d.span,
                            format!(
                                "`{}` declares `{}`, and not all its fields are",
                                info.name, iname
                            ),
                        )
                        .label(format!("a field is not `{iname}`")),
                    );
                }
                continue;
            }
            for req in required {
                let shown = |sigs: &Sigs| {
                    let ps: Vec<String> = req
                        .params
                        .iter()
                        .map(|p| {
                            let t = match &p.ty {
                                Ty::Param(crate::ifaces::SELF_T, _) => "Self".to_string(),
                                t => sigs.type_name(t),
                            };
                            match p.mode {
                                ParamMode::Ref => format!("ref {t}"),
                                ParamMode::ConstRef => format!("const ref {t}"),
                                ParamMode::Value => t,
                            }
                        })
                        .collect();
                    format!("{}({})", req.name, ps.join(", "))
                };
                let Some(&f) = info.fns.get(&req.name) else {
                    diags.push(
                        Diagnostic::new(
                            "E0704",
                            d.span,
                            format!(
                                "`{}` declares `{}`, and `{}` is missing from the struct",
                                info.name,
                                iname,
                                shown(sigs)
                            ),
                        )
                        .label(format!("`{iname}` requires `{}`", req.name)),
                    );
                    continue;
                };
                let have = &sigs.fns[f];
                let same =
                    have.params.len() == req.params.len()
                        && have.params.iter().zip(&req.params).all(|(h, r)| {
                            h.mode == r.mode && h.ty == subst_self(&r.ty, d.iface, &me)
                        })
                        && have.ret == subst_self(&req.ret, d.iface, &me);
                if !same {
                    diags.push(
                        Diagnostic::new(
                            "E0704",
                            d.span,
                            format!(
                                "`{}` declares `{}`, and its `{}` is not `{}`",
                                info.name,
                                iname,
                                req.name,
                                shown(sigs)
                            ),
                        )
                        .label(format!(
                            "`{iname}` requires `{} {}`",
                            sigs.type_name(&subst_self(&req.ret, d.iface, &me)),
                            shown(sigs)
                        )),
                    );
                }
            }
        }
    }
}

/// E0704 for an `extend`: every function the interface requires, with its
/// signature.
fn check_extends(sigs: &Sigs, diags: &mut Diags) {
    use crate::ifaces::subst_self;
    for x in &sigs.extends {
        let iname = sigs.iface_name(x.iface);
        let required = sigs.iface_fns(x.iface);
        let tn = sigs.type_name(&x.ty);
        for req in required {
            let Some(&f) = x.fns.get(&req.name) else {
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        x.span,
                        format!("`extend {tn} : {iname}` is missing `{}`", req.name),
                    )
                    .label(format!("`{iname}` requires `{}`", req.name)),
                );
                continue;
            };
            let have = &sigs.fns[f];
            let same =
                have.params.len() == req.params.len()
                    && have.params.iter().zip(&req.params).all(|(h, r)| {
                        h.mode == r.mode && h.ty == subst_self(&r.ty, x.iface, &x.ty)
                    })
                    && have.ret == subst_self(&req.ret, x.iface, &x.ty);
            if !same {
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        have.span,
                        format!("`{0}` is not the `{0}` that `{iname}` requires", req.name),
                    )
                    .label("a different signature"),
                );
            }
        }
        for (name, &f) in &x.fns {
            let given = sigs.given(&x.ty, name, &Env::default()).is_some();
            if !given && !required.iter().any(|r| r.name == *name) {
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        sigs.fns[f].span,
                        format!("`{iname}` does not require `{name}`"),
                    )
                    .label("only the functions of the interface go in an `extend`"),
                );
            }
        }
    }
}

/// E0507: a `pub struct` that holds references is declared `pub ref struct`
/// (Chapter 14). A template is checked once, through its abstract instance.
fn check_ref_structs(sigs: &Sigs, prog: &Program, diags: &mut Diags) {
    fn refs(sigs: &Sigs, ty: &Ty, seen: &mut Vec<usize>) -> bool {
        match ty {
            Ty::Slice(..) | Ty::Fn(_) => true,
            Ty::Array(t, _) | Ty::Opt(t) => refs(sigs, t, seen),
            Ty::Res(t, e) => refs(sigs, t, seen) || refs(sigs, e, seen),
            Ty::Struct(s) => {
                if seen.contains(&s.0) {
                    return false;
                }
                seen.push(s.0);
                let info = &sigs.structs[s.0];
                let mut fields = info.fields.iter();
                fields.any(|f| refs(sigs, info.held(f), seen))
            }
            Ty::Enum(e) => sigs.enums[e.0]
                .variants
                .iter()
                .any(|v| v.fields.iter().any(|f| refs(sigs, &f.ty, seen))),
            _ => false,
        }
    }
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Struct(sd) = item else {
                continue;
            };
            if !sd.is_pub || sd.is_ref {
                continue;
            }
            let sid = match sigs.lookup(mi, &sd.name) {
                Some(ItemRef::Struct(sid)) if sigs.structs[sid.0].span == sd.name_span => sid,
                Some(ItemRef::Template(t)) if sigs.templates[t].span == sd.name_span => {
                    let Some(sid) = sigs
                        .instances
                        .iter()
                        .find(|i| i.template == t && i.is_abstract)
                        .and_then(|i| i.sid)
                    else {
                        continue;
                    };
                    sid
                }
                _ => continue,
            };
            let info = &sigs.structs[sid.0];
            // A pool holds only references that last the whole program.
            if info.pool {
                continue;
            }
            let Some(i) = info
                .fields
                .iter()
                .position(|f| refs(sigs, info.held(f), &mut Vec::new()))
            else {
                continue;
            };
            let Some(field) = sd.fields.get(i) else {
                continue;
            };
            diags.push(
                Diagnostic::new(
                    "E0507",
                    field.ty.span,
                    "a `pub struct` that holds references must be declared `pub ref struct`",
                )
                .label(format!(
                    "`{}` is a reference",
                    sigs.type_name(&info.fields[i].ty)
                ))
                .help(format!("write `pub ref struct {}`", sd.name)),
            );
        }
    }
}

/// E0201 for a struct or an enum that holds itself. The field that closes the
/// circle loses its type, so what reads the types later comes to an end.
fn check_recursive_structs(sigs: &mut Sigs, diags: &mut Diags) {
    fn fields_of(sigs: &Sigs, ty: &Ty) -> Vec<Ty> {
        match ty {
            Ty::Struct(s) => sigs.structs[s.0]
                .fields
                .iter()
                .map(|f| f.ty.clone())
                .collect(),
            Ty::Enum(e) => sigs.enums[e.0]
                .variants
                .iter()
                .flat_map(|v| v.fields.iter().map(|f| f.ty.clone()))
                .collect(),
            _ => Vec::new(),
        }
    }
    fn contains(sigs: &Sigs, ty: &Ty, target: &Ty, seen: &mut Vec<Ty>) -> bool {
        match ty {
            Ty::Struct(_) | Ty::Enum(_) => {
                if ty == target {
                    return true;
                }
                if seen.contains(ty) {
                    return false;
                }
                seen.push(ty.clone());
                fields_of(sigs, ty)
                    .iter()
                    .any(|f| contains(sigs, f, target, seen))
            }
            Ty::Array(t, _) | Ty::Opt(t) => contains(sigs, t, target, seen),
            Ty::Res(t, e) => contains(sigs, t, target, seen) || contains(sigs, e, target, seen),
            _ => false,
        }
    }
    let all = (0..sigs.structs.len())
        .map(|i| {
            (
                Ty::Struct(StructId(i)),
                "struct",
                &sigs.structs[i].name,
                sigs.structs[i].span,
            )
        })
        .chain((0..sigs.enums.len()).map(|i| {
            (
                Ty::Enum(EnumId(i)),
                "enum",
                &sigs.enums[i].name,
                sigs.enums[i].span,
            )
        }));
    let mut circular = Vec::new();
    for (ty, what, name, span) in all {
        if fields_of(sigs, &ty)
            .iter()
            .any(|f| contains(sigs, f, &ty, &mut Vec::new()))
        {
            diags.error(
                "E0201",
                span,
                format!("{what} `{name}` contains itself, so it has no size"),
            );
            circular.push(ty);
        }
    }
    let closes = |sigs: &Sigs, f: &FieldInfo, ty: &Ty| contains(sigs, &f.ty, ty, &mut Vec::new());
    for ty in &circular {
        match ty {
            Ty::Struct(s) => {
                for k in 0..sigs.structs[s.0].fields.len() {
                    if closes(sigs, &sigs.structs[s.0].fields[k], ty) {
                        sigs.structs[s.0].fields[k].ty = Ty::Error;
                    }
                }
            }
            Ty::Enum(e) => {
                for v in 0..sigs.enums[e.0].variants.len() {
                    for k in 0..sigs.enums[e.0].variants[v].fields.len() {
                        if closes(sigs, &sigs.enums[e.0].variants[v].fields[k], ty) {
                            sigs.enums[e.0].variants[v].fields[k].ty = Ty::Error;
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The variants of an enum: their data, and the numbers of an enum with a
/// representation (Chapter 10).
fn enum_variants(sigs: &mut Sigs, module: usize, id: EnumId, e: &ast::EnumDecl, diags: &mut Diags) {
    let owner = Ty::Enum(id);
    let repr = e.repr.as_ref().and_then(|r| {
        match resolve_type(sigs, module, None, &Env::default(), r, false, diags) {
            Ty::Int(it) => Some(it),
            Ty::Error => None,
            other => {
                diags.error(
                    "E0201",
                    r.span,
                    format!(
                        "the numbers of an enum are integers, found `{}`",
                        sigs.type_name(&other)
                    ),
                );
                None
            }
        }
    });
    let mut variants: Vec<VariantInfo> = Vec::new();
    let mut next: i128 = 0;
    for v in &e.variants {
        if variants.iter().any(|x| x.name == v.name) {
            diags.error(
                "E0102",
                v.span,
                format!("variant `{}` is declared twice", v.name),
            );
        }
        let mut fields: Vec<FieldInfo> = Vec::new();
        for f in &v.fields {
            let ty = resolve_type(
                sigs,
                module,
                Some(&owner),
                &Env::default(),
                &f.ty,
                false,
                diags,
            );
            if let Some(d) = sigs.linear_kept(&ty, "an enum", f.ty.span) {
                diags.push(d);
            }
            if fields.iter().any(|x| x.name == f.name) {
                diags.error(
                    "E0102",
                    f.span,
                    format!("`{}` is declared twice in `{}`", f.name, v.name),
                );
            }
            fields.push(FieldInfo {
                name: f.name.clone(),
                ty,
                is_pub: true,
                span: f.span,
                cell: false,
                promise: None,
            });
        }
        let mut value = next;
        if let Some(x) = &v.value {
            match (repr, &x.kind) {
                (None, _) => {
                    diags.push(
                        Diagnostic::new(
                            "E0201",
                            x.span,
                            "only an enum with a number type has values",
                        )
                        .help(format!("declare the type, as in `enum {} : u32`", e.name)),
                    );
                }
                (Some(_), _) if !v.fields.is_empty() => {
                    diags.error("E0201", x.span, "a variant with data has no value");
                }
                (Some(_), ExprKind::Int(n)) => value = *n as i128,
                (Some(_), ExprKind::Unary(UnOp::Neg, inner))
                    if matches!(inner.kind, ExprKind::Int(_)) =>
                {
                    if let ExprKind::Int(n) = inner.kind {
                        value = -(n as i128);
                    }
                }
                (Some(_), _) => {
                    diags.error("E0201", x.span, "the value of a variant is a number");
                }
            }
        }
        let tag = repr.unwrap_or(IntTy::U16);
        if !tag.fits(value) {
            let at = v.value.as_ref().map_or(v.span, |x| x.span);
            diags.push(
                Diagnostic::new(
                    "E0214",
                    at,
                    format!("the value {value} does not fit in `{}`", tag.name()),
                )
                .label(format!(
                    "`{}` holds {} to {}",
                    tag.name(),
                    tag.min(),
                    tag.max()
                )),
            );
        } else if repr.is_some() {
            if let Some(other) = variants.iter().find(|x| x.value == value) {
                diags.error(
                    "E0102",
                    v.value.as_ref().map_or(v.span, |x| x.span),
                    format!(
                        "`{}` and `{}` have the same value, {value}",
                        other.name, v.name
                    ),
                );
            }
        }
        next = value + 1;
        variants.push(VariantInfo {
            name: v.name.clone(),
            span: v.span,
            fields,
            value,
        });
    }
    if variants.is_empty() {
        diags.error(
            "E0201",
            e.name_span,
            format!("enum `{}` has no variants", e.name),
        );
    }
    sigs.enums[id.0].repr = repr;
    sigs.enums[id.0].variants = variants;
}

/// The parameters and result of a function. `owner` is the struct the
/// function is declared in, which `Self` names.
fn fn_signature(
    sigs: &Sigs,
    module: usize,
    owner: Option<&Ty>,
    env: &Env,
    f: &ast::FnDecl,
    diags: &mut Diags,
) -> (Vec<ParamInfo>, Ty) {
    let ret = kept::counted_result(sigs, (module, owner, env), f, diags)
        .unwrap_or_else(|| resolve_held_type(sigs, module, owner, env, &f.ret, true, diags));
    let mut params: Vec<ParamInfo> = Vec::new();
    for p in &f.params {
        let ty = match &p.ty.kind {
            TypeKind::Dyn(m, n, a) => {
                let named = (m.as_deref(), n.as_str(), a.as_slice());
                resolve_dyn(sigs, (module, owner, env), named, p.ty.span, diags)
            }
            _ => resolve_type(sigs, module, owner, env, &p.ty, false, diags),
        };
        if params.iter().any(|x| x.name == p.name) {
            diags.error(
                "E0102",
                p.span,
                format!("parameter `{}` is declared twice", p.name),
            );
        }
        let (ty, mode) = param_type(sigs, ty, p, diags);
        params.push(ParamInfo {
            name: p.name.clone(),
            ty,
            mode,
            span: p.span,
            mode_span: p.mode_span,
            captured: false,
        });
    }
    (params, ret)
}

/// The type and mode of a parameter. A slice parameter says whether the
/// function only reads it (`const T[]`, or `str`) or changes it (`ref T[]`).
fn param_type(sigs: &Sigs, ty: Ty, p: &ast::Param, diags: &mut Diags) -> (Ty, ParamMode) {
    if let Ty::Dyn(i, _) = ty {
        return match p.mode {
            ParamMode::Ref => (Ty::Dyn(i, true), ParamMode::Ref),
            ParamMode::ConstRef => (Ty::Dyn(i, false), ParamMode::Value),
            ParamMode::Value => {
                let n = sigs.iface_name(i);
                diags.push(
                    Diagnostic::new(
                        "E0103",
                        p.ty.span,
                        format!("a `dyn {n}` is only reached through a reference"),
                    )
                    .label("write `ref` or `const ref` before `dyn`")
                    .help(format!(
                        "`ref dyn {n} {0}` can change the value; `const ref dyn {n} {0}` only reads it",
                        p.name
                    )),
                );
                (Ty::Error, ParamMode::Value)
            }
        };
    }
    let Ty::Slice(elem, view) = ty else {
        let ty = if p.is_const { ty.read_only() } else { ty };
        return (ty, p.mode);
    };
    let mutable = view == View::Mut;
    match p.mode {
        ParamMode::Ref if mutable => (Ty::Slice(elem, View::Mut), ParamMode::Ref),
        ParamMode::Ref => {
            diags.push(
                Diagnostic::new(
                    "E0201",
                    p.ty.span,
                    "a `str` cannot be changed through a parameter",
                )
                .help("to let the function write text, pass `ref u8[]`"),
            );
            (Ty::Error, ParamMode::Value)
        }
        ParamMode::ConstRef => (Ty::Slice(elem, view.read_only()), ParamMode::Value),
        ParamMode::Value if p.is_const || !mutable => {
            (Ty::Slice(elem, view.read_only()), ParamMode::Value)
        }
        ParamMode::Value => {
            let t = sigs.type_name(&elem);
            diags.push(
                Diagnostic::new(
                    "E0201",
                    p.ty.span,
                    "a slice parameter says whether the function changes it",
                )
                .label("write `const` or `ref` before the type")
                .help(format!(
                    "`const {t}[] {0}` only reads it; `ref {t}[] {0}` changes it",
                    p.name
                )),
            );
            (Ty::Error, ParamMode::Value)
        }
    }
}

/// Resolves the type of a result or a local, the two places where a
/// reference to one value may be written (Chapter 6): `ref T` is
/// `Ty::Ref`, and `ref? T` is `Ty::Opt(Ty::Ref)`.
pub fn resolve_held_type(
    sigs: &Sigs,
    module: usize,
    self_ty: Option<&Ty>,
    env: &Env,
    te: &TypeExpr,
    allow_void: bool,
    diags: &mut Diags,
) -> Ty {
    let TypeKind::Ref(inner, write, optional) = &te.kind else {
        return resolve_type(sigs, module, self_ty, env, te, allow_void, diags);
    };
    let t = resolve_type(sigs, module, self_ty, env, inner, false, diags);
    if t.is_error() {
        return Ty::Error;
    }
    if matches!(t, Ty::Dyn(..)) {
        diags.push(
            Diagnostic::new(
                "E0201",
                te.span,
                "a `dyn` is not held by a reference to one value",
            )
            .label("not a reference here"),
        );
        return Ty::Error;
    }
    let r = Ty::Ref(Box::new(t), *write);
    if *optional {
        Ty::Opt(Box::new(r))
    } else {
        r
    }
}

/// Resolves a written type in the context of a module. `self_ty` is the
/// struct whose body the type is written in, which `Self` names.
pub fn resolve_type(
    sigs: &Sigs,
    module: usize,
    self_ty: Option<&Ty>,
    env: &Env,
    te: &TypeExpr,
    allow_void: bool,
    diags: &mut Diags,
) -> Ty {
    match &te.kind {
        TypeKind::Named(None, name) if env.get(name).is_some() => match env.get(name) {
            Some((_, GenArg::Ty(t))) => t.clone(),
            _ => {
                diags.push(
                    Diagnostic::new("E0103", te.span, format!("`{name}` is a value, not a type"))
                        .label("a value parameter"),
                );
                Ty::Error
            }
        },
        TypeKind::Generic(m, name, args) => resolve_generic(
            sigs,
            module,
            self_ty,
            env,
            te,
            m.as_deref(),
            name,
            args,
            diags,
        ),
        TypeKind::Value(_) => {
            diags.push(
                Diagnostic::new("E0103", te.span, "a value where a type is expected")
                    .label("not a type"),
            );
            Ty::Error
        }
        TypeKind::Fn(f) => {
            let ret = resolve_type(sigs, module, self_ty, env, &f.ret, true, diags);
            let mut params = Vec::new();
            for (mode, te) in &f.params {
                let ty = match &te.kind {
                    TypeKind::Dyn(m, n, a) => {
                        let named = (m.as_deref(), n.as_str(), a.as_slice());
                        resolve_dyn(sigs, (module, self_ty, env), named, te.span, diags)
                    }
                    _ => resolve_type(sigs, module, self_ty, env, te, false, diags),
                };
                let written = ast::Param {
                    mode: *mode,
                    is_const: false,
                    ty: te.clone(),
                    name: "x".into(),
                    span: te.span,
                    mode_span: None,
                };
                let (ty, mode) = param_type(sigs, ty, &written, diags);
                params.push((mode, ty));
            }
            if ret.is_error() || params.iter().any(|(_, t)| t.is_error()) {
                return Ty::Error;
            }
            Ty::Fn(Box::new(FnTy { params, ret }))
        }
        TypeKind::Dyn(_, n, _) => {
            diags.push(
                Diagnostic::new(
                    "E0103",
                    te.span,
                    format!("`dyn {n}` is a type only for a parameter"),
                )
                .label("not a type here")
                .help(format!("take it as `ref dyn {n}` or `const ref dyn {n}`")),
            );
            Ty::Error
        }
        TypeKind::Ref(..) => {
            diags.push(
                Diagnostic::new(
                    "E0201",
                    te.span,
                    "a reference to one value is only a result or a local",
                )
                .label("not a reference here")
                .help("hold a slice, or the value itself"),
            );
            Ty::Error
        }
        TypeKind::Slice(inner) => {
            let t = resolve_type(sigs, module, self_ty, env, inner, false, diags);
            if t.is_error() {
                return Ty::Error;
            }
            if let Some(d) = sigs.linear_kept(&t, "a slice", te.span) {
                diags.push(d);
                return Ty::Error;
            }
            Ty::Slice(Box::new(t), View::Mut)
        }
        TypeKind::Const(inner) => {
            resolve_type(sigs, module, self_ty, env, inner, allow_void, diags).read_only()
        }
        TypeKind::Opt(inner) => {
            let t = resolve_type(sigs, module, self_ty, env, inner, false, diags);
            if matches!(t, Ty::Res(..)) {
                diags.push(
                    Diagnostic::new("E0201", te.span, "an error union cannot be optional")
                        .label("handle the error first, then make the value optional"),
                );
                return Ty::Error;
            }
            if matches!(t, Ty::Opt(_)) {
                diags.push(
                    Diagnostic::new("E0201", te.span, "an optional cannot be optional")
                        .label(format!("`{}?` is already optional", sigs.type_name(&t))),
                );
                return Ty::Error;
            }
            if t.is_error() {
                return Ty::Error;
            }
            if let Some(d) = sigs.linear_kept(&t, "an optional", te.span) {
                diags.push(d);
                return Ty::Error;
            }
            Ty::Opt(Box::new(t))
        }
        TypeKind::Res(ok, err) => {
            let t = resolve_type(sigs, module, self_ty, env, ok, allow_void, diags);
            let e = resolve_type(sigs, module, self_ty, env, err, false, diags);
            if t.is_error() || e.is_error() {
                return Ty::Error;
            }
            if !matches!(e, Ty::Enum(_)) {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        err.span,
                        format!(
                            "the error of a `T!E` is an enum, not `{}`",
                            sigs.type_name(&e)
                        ),
                    )
                    .label("not an enum"),
                );
                return Ty::Error;
            }
            if matches!(t, Ty::Opt(_) | Ty::Res(..)) {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        te.span,
                        format!("`{}` cannot be the value of a `T!E`", sigs.type_name(&t)),
                    )
                    .label("an optional or an error union inside an error union"),
                );
                return Ty::Error;
            }
            Ty::Res(Box::new(t), Box::new(e))
        }
        TypeKind::Named(None, name) if name == "Self" => match self_ty {
            Some(s) => s.clone(),
            None => {
                diags.push(
                    Diagnostic::new(
                        "E0103",
                        te.span,
                        "`Self` is only used inside a struct or an enum",
                    )
                    .label("not inside a struct or an enum"),
                );
                Ty::Error
            }
        },
        TypeKind::Void => {
            if allow_void {
                Ty::Void
            } else {
                diags.error("E0103", te.span, "`void` is only a function result");
                Ty::Error
            }
        }
        TypeKind::Array(inner, len) => {
            let t = resolve_type(sigs, module, self_ty, env, inner, false, diags);
            let n = match len {
                ast::ArrayLen::Lit(n) => *n,
                ast::ArrayLen::Expr(e) => match value_arg(sigs, module, env, e, diags) {
                    Some(Some(v)) if v >= 0 && v <= u32::MAX as i128 => v as u64,
                    Some(Some(_)) => {
                        diags.error(
                            "E0703",
                            e.span,
                            "this length is not a size an array can have",
                        );
                        return Ty::Error;
                    }
                    // `T[N]` is told apart from `T[M]`; any other unknown
                    // length waits for the instances.
                    Some(None) => match (&e.kind, env.template) {
                        (ExprKind::Name(n), Some(tp)) => {
                            match env.names.iter().position(|x| x == n) {
                                Some(i) => crate::types::param_len(tp, i),
                                None => crate::types::UNKNOWN_LEN,
                            }
                        }
                        _ => crate::types::UNKNOWN_LEN,
                    },
                    None => return Ty::Error,
                },
            };
            if n == 0 {
                // A pool of no places: told once, at its declaration.
                if !crate::pools::is_text(te.span, sigs.pool_file) {
                    diags.error("E0201", te.span, "an array needs at least one element");
                }
                return Ty::Error;
            }
            if t.is_error() {
                return Ty::Error;
            }
            if let Some(d) = sigs.linear_kept(&t, "an array", te.span) {
                diags.push(d);
                return Ty::Error;
            }
            Ty::Array(Box::new(t), n)
        }
        TypeKind::Named(None, name) => {
            if let Some(t) = Ty::from_primitive(name) {
                return t;
            }
            match sigs.lookup_form(module, name, 0) {
                Some(ItemRef::Struct(s)) if sigs.structs[s.0].pool => {
                    pool_as_type(sigs, s, te.span, diags)
                }
                Some(ItemRef::Struct(s)) => Ty::Struct(s),
                Some(ItemRef::Enum(e)) => Ty::Enum(e),
                Some(ItemRef::Range(r)) => Ty::Ranged(r),
                _ => {
                    diags.push(
                        Diagnostic::new("E0103", te.span, format!("unknown type `{name}`"))
                            .label("not a type in this module"),
                    );
                    Ty::Error
                }
            }
        }
        TypeKind::Named(Some(m), name) => {
            // `Tasks.Id` and `Tasks.Error`, of a pool of the module or one
            // brought by its name.
            match sigs.lookup(module, &format!("{m}.{name}")) {
                Some(ItemRef::Struct(s)) => return pool_as_type(sigs, s, te.span, diags),
                Some(ItemRef::Enum(e)) => return Ty::Enum(e),
                _ => {}
            }
            let target = sigs.modules[module].imports.get(m).copied();
            if target == Some(Target::StdFs) && name == "File" {
                return Ty::File;
            }
            if target == Some(Target::StdFs) && name == "Error" {
                return Ty::Enum(FS_ERROR);
            }
            if target == Some(Target::StdIo) && name == "Writer" {
                return Ty::Struct(WRITER);
            }
            let Some(Target::Module(other)) = target else {
                diags.push(Diagnostic::new(
                    "E0103",
                    te.span,
                    format!("unknown type `{m}.{name}`"),
                ));
                return Ty::Error;
            };
            match sigs.lookup_form(other, name, 0) {
                Some(ItemRef::Struct(s)) => {
                    if !sigs.structs[s.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("struct `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    pool_as_type(sigs, s, te.span, diags)
                }
                Some(ItemRef::Enum(e)) => {
                    if !sigs.enums[e.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("enum `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    Ty::Enum(e)
                }
                Some(ItemRef::Range(r)) => {
                    if !sigs.ranges[r.0].is_pub {
                        diags.push(
                            Diagnostic::new(
                                "E0302",
                                te.span,
                                format!("type `{name}` is private to module `{m}`"),
                            )
                            .help(format!("mark it `pub` in `{m}` to use it here")),
                        );
                    }
                    Ty::Ranged(r)
                }
                _ => {
                    diags.push(Diagnostic::new(
                        "E0103",
                        te.span,
                        format!("unknown type `{m}.{name}`"),
                    ));
                    Ty::Error
                }
            }
        }
    }
}

/// The base type and the bounds of `type Name = base in lo..hi;`. The bounds
/// are integer literals, with `-` for a negative one.
fn range_bounds(sigs: &mut Sigs, mi: usize, id: RangeId, r: &ast::RangeDecl, diags: &mut Diags) {
    let base = match resolve_type(sigs, mi, None, &Env::default(), &r.base, false, diags) {
        Ty::Int(i) => i,
        Ty::Error => return,
        t => {
            diags.push(
                Diagnostic::new(
                    "E0201",
                    r.base.span,
                    format!(
                        "a range is of an integer type, not `{}`",
                        sigs.type_name(&t)
                    ),
                )
                .label("not an integer type"),
            );
            return;
        }
    };
    fn literal(e: &ast::Expr) -> Option<i128> {
        match &e.kind {
            ExprKind::Int(v) => i128::try_from(*v).ok(),
            ExprKind::Unary(UnOp::Neg, inner) => literal(inner).map(|v| -v),
            _ => None,
        }
    }
    let (Some(lo), Some(hi)) = (literal(&r.lo), literal(&r.hi)) else {
        diags.push(
            Diagnostic::new(
                "E0201",
                r.lo.span.to(r.hi.span),
                "the bounds of a range are integer literals",
            )
            .label("not a literal"),
        );
        return;
    };
    for (v, e) in [(lo, &r.lo), (hi - 1, &r.hi)] {
        if !base.fits(v) {
            diags.push(
                Diagnostic::new("E0214", e.span, format!("{v} is outside `{}`", base.name()))
                    .label("does not fit the base type"),
            );
            return;
        }
    }
    if hi <= lo {
        diags.push(
            Diagnostic::new("E0201", r.lo.span.to(r.hi.span), "the range holds no value")
                .label(format!("`{lo}..{hi}` is empty")),
        );
        return;
    }
    let info = &mut sigs.ranges[id.0];
    info.base = base;
    info.lo = lo;
    info.max = hi - 1;
}

/// Computes the value of a module constant. A constant is made only of
/// literals, other constants, `T.min`, `T.max` and operators (D26).
fn eval_const(
    sigs: &mut Sigs,
    decls: &[(usize, &ast::ConstDecl)],
    id: usize,
    state: &mut [u8],
    diags: &mut Diags,
) -> ConstVal {
    match state[id] {
        2 => return sigs.consts[id].value.clone(),
        1 => {
            diags.error(
                "E0201",
                sigs.consts[id].span,
                format!(
                    "constant `{}` depends on its own value",
                    sigs.consts[id].name
                ),
            );
            return ConstVal::Error;
        }
        _ => {}
    }
    state[id] = 1;
    let info = sigs.consts[id].clone();
    let decl = decls
        .iter()
        .find(|(m, c)| *m == info.module && c.name_span == info.span)
        .map(|(_, c)| *c);
    let value = match decl {
        Some(c) if !info.ty.is_error() => {
            let mut ev = ConstEval {
                decls,
                state,
                diags,
                module: info.module,
            };
            ev.eval(sigs, &c.value, &info.ty, ArithMode::Checked)
                .unwrap_or(ConstVal::Error)
        }
        _ => {
            // The type is not known yet (a constant of a struct type asked
            // for by an early one) or is wrong: nothing is kept, so a later
            // pass computes it again once the types are known.
            state[id] = 0;
            return ConstVal::Error;
        }
    };
    sigs.consts[id].value = value.clone();
    state[id] = 2;
    value
}

struct ConstEval<'a, 'b> {
    decls: &'a [(usize, &'b ast::ConstDecl)],
    state: &'a mut [u8],
    diags: &'a mut Diags,
    module: usize,
}

impl ConstEval<'_, '_> {
    fn not_const(&mut self, span: Span) -> Option<ConstVal> {
        self.diags.push(
            Diagnostic::new(
                "E0201",
                span,
                "a module constant must be a constant expression",
            )
            .label("only literals, constants and operators are allowed here"),
        );
        None
    }

    fn fit(&mut self, v: i128, it: IntTy, mode: ArithMode, span: Span) -> Option<ConstVal> {
        if it.fits(v) {
            return Some(ConstVal::Int(v));
        }
        match mode {
            ArithMode::Wrap => {
                let bits = it.bits();
                let m = v.rem_euclid(1i128 << bits);
                let w = if it.signed() && m > it.max() {
                    m - (1i128 << bits)
                } else {
                    m
                };
                Some(ConstVal::Int(w))
            }
            ArithMode::Sat => Some(ConstVal::Int(v.clamp(it.min(), it.max()))),
            ArithMode::Checked | ArithMode::Report => {
                self.diags.push(
                    Diagnostic::new(
                        "E0214",
                        span,
                        format!("the value {v} does not fit in `{}`", it.name()),
                    )
                    .label(format!(
                        "`{}` holds {} to {}",
                        it.name(),
                        it.min(),
                        it.max()
                    )),
                );
                None
            }
        }
    }

    /// A function, given by its name or as a closure, where a constant is
    /// one (Chapter 22).
    fn function(&mut self, sigs: &mut Sigs, e: &ast::Expr, sig: &FnTy) -> Option<ConstVal> {
        let ty = Ty::Fn(Box::new(sig.clone()));
        let module = &sigs.modules[self.module];
        let found = match &e.kind {
            ExprKind::Closure(_) => {
                let id = sigs.closure_id(ClosureKey::Written(e.span, None));
                sigs.const_closures.push(ConstClosure {
                    module: self.module,
                    e: e.clone(),
                    sig: sig.clone(),
                    id,
                });
                return Some(ConstVal::Fn(id));
            }
            ExprKind::Name(n) => sigs.lookup(self.module, n),
            ExprKind::Field(b, n, _) => match &b.kind {
                ExprKind::Name(b) => match module.imports.get(b) {
                    Some(Target::Module(m)) => {
                        let item = sigs.lookup(*m, n);
                        if item.is_some_and(|i| !sigs.item_is_pub(i)) {
                            let msg = format!("function `{n}` is private to module `{b}`");
                            self.diags.error("E0302", e.span, msg);
                            return None;
                        }
                        item
                    }
                    _ => match sigs.lookup(self.module, b) {
                        Some(ItemRef::Struct(s)) => {
                            sigs.structs[s.0].fns.get(n).copied().map(ItemRef::Fn)
                        }
                        Some(ItemRef::Enum(x)) => {
                            sigs.enums[x.0].fns.get(n).copied().map(ItemRef::Fn)
                        }
                        _ => None,
                    },
                },
                _ => None,
            },
            _ => None,
        };
        let f = match (found, &e.kind) {
            (Some(ItemRef::Fn(f)), _) => f,
            (Some(ItemRef::Const(c)), _) => return self.const_ref(sigs, c, &ty, e.span),
            (None, ExprKind::Name(n)) => {
                let msg = format!("cannot find `{n}` in this scope");
                self.diags.error("E0101", e.span, msg);
                return None;
            }
            _ => return self.not_const(e.span),
        };
        if let Some(d) = sigs.fns[f].not_a_value(e.span) {
            self.diags.push(d);
            return None;
        }
        let own = fn_sig(&sigs.fns[f]);
        if own != *sig {
            let own = sigs.type_name(&Ty::Fn(Box::new(own)));
            return self.mismatch(sigs, e.span, &ty, &format!("`{own}`"));
        }
        Some(ConstVal::Fn(sigs.fn_struct(f, e.span)))
    }

    fn eval(
        &mut self,
        sigs: &mut Sigs,
        e: &ast::Expr,
        ty: &Ty,
        mode: ArithMode,
    ) -> Option<ConstVal> {
        if let Ty::Fn(sig) = ty {
            return self.function(sigs, e, sig);
        }
        // A type with a range: a value of its base type, inside the range.
        if let Ty::Ranged(r) = ty {
            let info = sigs.ranges[r.0].clone();
            let v = self.eval(sigs, e, &Ty::Int(info.base), mode)?;
            if let ConstVal::Int(x) = v {
                if !info.holds(x) {
                    self.diags.push(
                        Diagnostic::new(
                            "E0214",
                            e.span,
                            format!(
                                "{x} is outside `{}`, which holds {} to {}",
                                info.name, info.lo, info.max
                            ),
                        )
                        .label("does not fit"),
                    );
                    return None;
                }
            }
            return Some(v);
        }
        match &e.kind {
            ExprKind::Str(b) => match ty {
                Ty::Slice(t, View::Text | View::Const) if **t == Ty::Int(IntTy::U8) => {
                    Some(ConstVal::Str(b.clone()))
                }
                _ => self.mismatch(sigs, e.span, ty, "a text literal"),
            },
            ExprKind::InitList(items) => self.init_list(sigs, items, ty, e.span),
            ExprKind::Int(v) => match ty {
                Ty::Int(it) => self.fit(*v as i128, *it, mode, e.span),
                Ty::Float(_) => Some(ConstVal::Float(*v as f64)),
                _ => self.mismatch(sigs, e.span, ty, "an integer"),
            },
            ExprKind::Char(c) => match ty {
                Ty::Int(IntTy::U8) if c.is_ascii() => Some(ConstVal::Int(*c as i128)),
                Ty::Rune => Some(ConstVal::Int(*c as i128)),
                _ if c.is_ascii() => self.mismatch(sigs, e.span, ty, "`u8`"),
                _ => self.mismatch(sigs, e.span, ty, "`rune`"),
            },
            ExprKind::Float(f) => match ty {
                Ty::Float(_) => Some(ConstVal::Float(*f)),
                _ => self.mismatch(sigs, e.span, ty, "a floating-point number"),
            },
            ExprKind::Bool(b) => match ty {
                Ty::Bool => Some(ConstVal::Bool(*b)),
                _ => self.mismatch(sigs, e.span, ty, "`bool`"),
            },
            ExprKind::Mode(m, inner) => self.eval(sigs, inner, ty, *m),
            ExprKind::Name(n) => match sigs.lookup(self.module, n) {
                Some(ItemRef::Const(c)) => self.const_ref(sigs, c, ty, e.span),
                _ => {
                    self.diags
                        .error("E0101", e.span, format!("cannot find `{n}` in this scope"));
                    None
                }
            },
            ExprKind::Field(base, field, _) => {
                let ast::ExprKind::Name(b) = &base.kind else {
                    return self.not_const(e.span);
                };
                if let Some(prim) = Ty::from_primitive(b) {
                    if prim != *ty {
                        return self.mismatch(sigs, e.span, ty, &format!("`{b}`"));
                    }
                    return match (prim, field.as_str()) {
                        (Ty::Int(it), "min") => Some(ConstVal::Int(it.min())),
                        (Ty::Int(it), "max") => Some(ConstVal::Int(it.max())),
                        (Ty::Float(crate::types::FloatTy::F32), "max") => {
                            Some(ConstVal::Float(f32::MAX as f64))
                        }
                        (Ty::Float(crate::types::FloatTy::F32), "min") => {
                            Some(ConstVal::Float(f32::MIN as f64))
                        }
                        (Ty::Float(_), "max") => Some(ConstVal::Float(f64::MAX)),
                        (Ty::Float(_), "min") => Some(ConstVal::Float(f64::MIN)),
                        _ => self.not_const(e.span),
                    };
                }
                match sigs.modules[self.module].imports.get(b).copied() {
                    Some(Target::Module(other)) => match sigs.lookup(other, field) {
                        Some(ItemRef::Const(c)) => {
                            if !sigs.consts[c].is_pub {
                                self.diags.error(
                                    "E0302",
                                    e.span,
                                    format!("constant `{field}` is private to module `{b}`"),
                                );
                            }
                            self.const_ref(sigs, c, ty, e.span)
                        }
                        _ => self.not_const(e.span),
                    },
                    _ => self.not_const(e.span),
                }
            }
            ExprKind::Unary(op, inner) => {
                if let (UnOp::Neg, ExprKind::Int(v), Ty::Int(it)) = (op, &inner.kind, ty) {
                    return self.fit(-(*v as i128), *it, mode, e.span);
                }
                let v = self.eval(sigs, inner, ty, mode)?;
                match (op, v) {
                    (UnOp::Neg, ConstVal::Int(x)) => self.fit(-x, ty.as_int()?, mode, e.span),
                    (UnOp::Neg, ConstVal::Float(x)) => Some(ConstVal::Float(-x)),
                    (UnOp::Not, ConstVal::Bool(b)) => Some(ConstVal::Bool(!b)),
                    (UnOp::BitNot, ConstVal::Int(x)) => {
                        let it = ty.as_int()?;
                        let r = if it.signed() { !x } else { it.max() - x };
                        Some(ConstVal::Int(r))
                    }
                    _ => self.not_const(e.span),
                }
            }
            ExprKind::Binary(op, l, r, _) => {
                if op.is_comparison() || op.is_logic() {
                    return self.not_const(e.span);
                }
                let a = self.eval(sigs, l, ty, mode)?;
                let b = self.eval(sigs, r, ty, mode)?;
                match (a, b, ty) {
                    (ConstVal::Int(x), ConstVal::Int(y), Ty::Int(it)) => {
                        let v = match op {
                            BinOp::Add => x + y,
                            BinOp::Sub => x - y,
                            BinOp::Mul => x.checked_mul(y)?,
                            BinOp::Div | BinOp::Rem => {
                                if y == 0 {
                                    self.diags.error("E0214", e.span, "division by zero");
                                    return None;
                                }
                                if *op == BinOp::Div {
                                    x / y
                                } else {
                                    x % y
                                }
                            }
                            BinOp::BitAnd => x & y,
                            BinOp::BitOr => x | y,
                            BinOp::BitXor => x ^ y,
                            BinOp::Shl | BinOp::Shr => {
                                if y < 0 || y >= it.bits() as i128 {
                                    self.diags.error(
                                        "E0214",
                                        e.span,
                                        "the shift count is out of range",
                                    );
                                    return None;
                                }
                                if *op == BinOp::Shr {
                                    x >> y
                                } else {
                                    return self.fit(x << y, *it, ArithMode::Wrap, e.span);
                                }
                            }
                            _ => return self.not_const(e.span),
                        };
                        self.fit(v, *it, mode, e.span)
                    }
                    (ConstVal::Float(x), ConstVal::Float(y), Ty::Float(_)) => {
                        Some(ConstVal::Float(match op {
                            BinOp::Add => x + y,
                            BinOp::Sub => x - y,
                            BinOp::Mul => x * y,
                            BinOp::Div => x / y,
                            _ => return self.not_const(e.span),
                        }))
                    }
                    _ => self.not_const(e.span),
                }
            }
            _ => self.not_const(e.span),
        }
    }

    /// `{ ... }` for a struct or array constant: a table built at compile
    /// time (Chapter 8).
    fn init_list(
        &mut self,
        sigs: &mut Sigs,
        items: &[InitItem],
        ty: &Ty,
        span: Span,
    ) -> Option<ConstVal> {
        if items.is_empty() {
            return match ty {
                Ty::Struct(_) | Ty::Array(..) | Ty::Int(_) | Ty::Float(_) | Ty::Bool | Ty::Rune => {
                    Some(ConstVal::Zero)
                }
                _ => self.mismatch(sigs, span, ty, "`{}`"),
            };
        }
        match ty {
            Ty::Struct(sid) => {
                let sid = *sid;
                let mut out: Vec<Option<ConstVal>> = vec![None; sigs.structs[sid.0].fields.len()];
                let mut ok = true;
                for it in items {
                    let InitItem::Named(name, nspan, e) = it else {
                        self.diags
                            .error("E0002", span, "the fields of a struct are given by name");
                        return None;
                    };
                    let info = &sigs.structs[sid.0];
                    let Some(idx) = info.fields.iter().position(|f| f.name == *name) else {
                        let d = info.no_field(name, *nspan);
                        self.diags.push(d);
                        ok = false;
                        continue;
                    };
                    let fty = info.fields[idx].ty.clone();
                    match self.eval(sigs, e, &fty, ArithMode::Checked) {
                        Some(v) => out[idx] = Some(v),
                        None => ok = false,
                    }
                }
                ok.then_some(ConstVal::Struct(out))
            }
            Ty::Array(elem, n) => {
                let elem = (**elem).clone();
                let mut out = Vec::new();
                let mut ok = true;
                for it in items {
                    let InitItem::Positional(e) = it else {
                        self.diags
                            .error("E0002", span, "the elements of an array have no names");
                        return None;
                    };
                    match self.eval(sigs, e, &elem, ArithMode::Checked) {
                        Some(v) => out.push(v),
                        None => ok = false,
                    }
                }
                if ok && out.len() as u64 != *n {
                    self.diags.error(
                        "E0201",
                        span,
                        format!("expected {n} elements, found {}", out.len()),
                    );
                    return None;
                }
                ok.then_some(ConstVal::Array(out))
            }
            _ => self.mismatch(sigs, span, ty, "`{ ... }`"),
        }
    }

    fn const_ref(&mut self, sigs: &mut Sigs, c: usize, ty: &Ty, span: Span) -> Option<ConstVal> {
        if sigs.consts[c].ty != *ty && !sigs.consts[c].ty.is_error() {
            let found = sigs.type_name(&sigs.consts[c].ty);
            return self.mismatch(sigs, span, ty, &format!("`{found}`"));
        }
        match eval_const(sigs, self.decls, c, self.state, self.diags) {
            ConstVal::Error => None,
            v => Some(v),
        }
    }

    fn mismatch(&mut self, sigs: &Sigs, span: Span, ty: &Ty, found: &str) -> Option<ConstVal> {
        self.diags.push(Diagnostic::new(
            "E0201",
            span,
            format!("expected `{}`, found {found}", sigs.type_name(ty)),
        ));
        None
    }
}

/// Makes the instance of a template for its arguments: the struct, or the
/// function, and the functions of the struct, with their signatures left for
/// `instance_signatures`.
/// Whether a type depends on the parameters of a template, as `Box<T>` in
/// the body of a generic function: its instance is checked but never emitted.
fn depends(sigs: &Sigs, ty: &Ty) -> bool {
    match ty {
        Ty::Param(..) => true,
        Ty::Array(t, n) => crate::types::is_unknown_len(*n) || depends(sigs, t),
        Ty::Slice(t, _) | Ty::Opt(t) | Ty::Ref(t, _) => depends(sigs, t),
        Ty::Res(a, b) => depends(sigs, a) || depends(sigs, b),
        Ty::Dyn(i, _) => sigs.iface_parts(*i).1.iter().any(|a| match a {
            GenArg::Ty(t) => depends(sigs, t),
            GenArg::Val(v) => v.is_none(),
        }),
        Ty::Fn(f) => depends(sigs, &f.ret) || f.params.iter().any(|(_, t)| depends(sigs, t)),
        Ty::Struct(s) if sigs.structs[s.0].closure.is_some() => sigs.structs[s.0]
            .closure
            .as_ref()
            .and_then(|c| c.home)
            .is_some_and(|f| sigs.abstract_inst(f)),
        Ty::Struct(s) => sigs.structs[s.0]
            .inst
            .is_some_and(|i| sigs.instances[i].is_abstract || sigs.instances[i].dependent),
        _ => false,
    }
}

/// The names, arguments and bounds a body of template `t` sees.
pub fn template_env(tinfo: &TemplateInfo, t: usize, args: &[GenArg]) -> Env {
    Env {
        template: Some(t),
        names: tinfo.params.iter().map(|p| p.name.clone()).collect(),
        args: args.to_vec(),
        val_tys: tinfo.params.iter().map(|p| p.val_ty.clone()).collect(),
        bounds: tinfo.params.iter().map(|p| p.bounds.clone()).collect(),
    }
}

/// The parameters of template `t` as its own arguments.
pub fn abstract_args(tinfo: &TemplateInfo, t: usize) -> Vec<GenArg> {
    let arg = |(i, p): (usize, &TParam)| match p.val_ty {
        Some(_) => GenArg::Val(None),
        None => GenArg::Ty(Ty::Param(t, i)),
    };
    tinfo.params.iter().enumerate().map(arg).collect()
}

/// The interface a name in module `module` stands for: one of the module,
/// one imported (`mem.Allocator`), or one of the library.
/// `dyn I` for a parameter. The interface must have functions, each taking
/// `Self` first and by reference and nowhere else: a table holds one function
/// per name, and a call through it knows only one value of the type.
fn resolve_dyn(
    sigs: &Sigs,
    (module, owner, env): (usize, Option<&Ty>, &Env),
    (alias, name, args): (Option<&str>, &str, &[TypeExpr]),
    span: Span,
    diags: &mut Diags,
) -> Ty {
    let full = match alias {
        Some(m) => format!("{m}.{name}"),
        None => name.to_string(),
    };
    let named = Named {
        name: &full,
        args,
        span,
    };
    let Some(i) = named_iface(sigs, module, owner, env, &named, diags) else {
        return Ty::Error;
    };
    // Those of the declaration, whose functions say the same.
    let fns = &sigs.ifaces[sigs.iface_parts(i).0].fns;
    let bad = fns.iter().find(|f| !given::in_table(f));
    if fns.is_empty() || bad.is_some() {
        let why = match bad {
            Some(f) => format!("`{}` does not take one `Self` first, by reference", f.name),
            None => format!("`{name}` has no functions to put in a table"),
        };
        diags.push(
            Diagnostic::new("E0103", span, format!("`dyn {name}` is not a type"))
                .label(why)
                .help(format!(
                    "take a `T` bound by `{name}` instead: `<T: {name}>`"
                )),
        );
        return Ty::Error;
    }
    Ty::Dyn(i, true)
}

/// Whether `Self` of an interface appears in the type.
fn mentions_self(ty: &Ty) -> bool {
    match ty {
        Ty::Param(t, _) => *t == crate::ifaces::SELF_T,
        Ty::Array(t, _) | Ty::Slice(t, _) | Ty::Opt(t) | Ty::Ref(t, _) => mentions_self(t),
        Ty::Res(t, e) => mentions_self(t) || mentions_self(e),
        Ty::Fn(f) => mentions_self(&f.ret) || f.params.iter().any(|(_, t)| mentions_self(t)),
        _ => false,
    }
}

pub fn resolve_iface(
    sigs: &Sigs,
    module: usize,
    name: &str,
    span: Span,
    diags: &mut Diags,
) -> Option<usize> {
    let found = match name.split_once('.') {
        Some((alias, n)) => match sigs.modules[module].imports.get(alias) {
            Some(Target::Module(other)) => match sigs.modules[*other].items.get(n) {
                Some(ItemRef::Iface(i)) => {
                    if !sigs.ifaces[*i].is_pub {
                        diags.error(
                            "E0302",
                            span,
                            format!("interface `{n}` is private to its module"),
                        );
                    }
                    Some(*i)
                }
                _ => None,
            },
            _ => None,
        },
        None => match sigs.lookup(module, name) {
            Some(ItemRef::Iface(i)) => Some(i),
            Some(_) => {
                diags.error("E0103", span, format!("`{name}` is not an interface"));
                return None;
            }
            None => crate::ifaces::CORE
                .iter()
                .position(|(_, n)| *n == name)
                .or_else(|| sigs.iterator().filter(|_| name == "Iterator")),
        },
    };
    if found.is_none() {
        diags.push(
            Diagnostic::new("E0103", span, format!("unknown interface `{name}`"))
                .label("not an interface of this module or of the library"),
        );
    }
    found
}

/// The functions each interface of the program requires, with `Self`.
fn iface_signatures(sigs: &mut Sigs, prog: &Program, diags: &mut Diags) {
    for (mi, m) in prog.modules.iter().enumerate() {
        for item in &m.ast.items {
            let ast::Item::Interface(decl) = item else {
                continue;
            };
            let Some(ItemRef::Iface(id)) = sigs.lookup(mi, &decl.name) else {
                continue;
            };
            if sigs.ifaces[id].span != decl.name_span {
                continue;
            }
            let me = Ty::Param(crate::ifaces::SELF_T, id);
            let env = match sigs.ifaces[id].template {
                Some(t) => {
                    let info = &sigs.templates[t];
                    template_env(info, t, &abstract_args(info, t))
                }
                None => Env::default(),
            };
            let mut fns: Vec<crate::ifaces::IfaceFn> = Vec::new();
            for (k, (f, required)) in decl.fns.iter().zip(&decl.required).enumerate() {
                if *required && !f.generics.is_empty() {
                    diags.push(
                        Diagnostic::new(
                            "E0201",
                            f.name_span,
                            "a function that every type writes has no parameters of its own",
                        )
                        .label("give it a body, or bound the interface"),
                    );
                    continue;
                }
                if decl.fns[..k].iter().any(|x| x.name == f.name) {
                    diags.error(
                        "E0102",
                        f.name_span,
                        format!("`{}` is declared twice in `{}`", f.name, decl.name),
                    );
                    continue;
                }
                // One with a body is a template, checked on its own.
                if !required {
                    for a in &f.attrs {
                        diags.push(
                            Diagnostic::new(
                                "E0217",
                                a.span,
                                format!("`@{}` is not allowed here", a.name),
                            )
                            .label("only a function that each type writes makes a promise"),
                        );
                    }
                    continue;
                }
                let (params, ret) = fn_signature(sigs, mi, Some(&me), &env, f, diags);
                let promise = f
                    .attrs
                    .iter()
                    .fold(None, |p, a| promise(sigs, mi, a, p.is_some(), diags).or(p));
                fns.push(crate::ifaces::IfaceFn {
                    name: f.name.clone(),
                    params,
                    ret,
                    given: None,
                    promise,
                });
            }
            sigs.ifaces[id].fns = fns;
        }
    }
}

/// The interfaces each parameter of a template is bound by, from `T: I` in
/// the list and `where T: I` on the template; the `where` of each function
/// of a struct template; and, for every bound, the functions of the
/// interface on the parameter, which the template's body calls.
fn template_bounds(sigs: &mut Sigs, prog: &Program, diags: &mut Diags) {
    for t in 0..sigs.templates.len() {
        let (mi, ii) = (sigs.templates[t].module, sigs.templates[t].item);
        let (generics, wheres, methods): (&[ast::GenericParam], &[ast::Bound], Vec<&[ast::Bound]>) =
            match &prog.modules[mi].ast.items[ii] {
                ast::Item::Fn(f) => (&f.generics, &f.bounds, Vec::new()),
                ast::Item::Struct(sd) => (
                    &sd.generics,
                    &sd.bounds,
                    sd.fns.iter().map(|f| f.bounds.as_slice()).collect(),
                ),
                ast::Item::Interface(i) => (&i.generics, &[], Vec::new()),
                _ => continue,
            };
        let env = template_env(&sigs.templates[t], t, &abstract_args(&sigs.templates[t], t));
        let iface = |b: &ast::BoundTy, diags: &mut Diags| {
            let named = Named {
                name: &b.name,
                args: &b.args,
                span: b.span,
            };
            named_iface(sigs, mi, None, &env, &named, diags)
        };
        let param_of = |name: &str| generics.iter().position(|g| g.name == name);
        let mut all: Vec<(usize, usize)> = Vec::new();
        for (pi, g) in generics.iter().enumerate() {
            for b in g.bounds.iter().filter(|b| b.func.is_none()) {
                if let Some(i) = iface(b, diags) {
                    all.push((pi, i));
                }
            }
        }
        let bound = |b: &ast::Bound, diags: &mut Diags| -> Vec<(usize, usize)> {
            let Some(p) = param_of(&b.param) else {
                diags.push(
                    Diagnostic::new(
                        "E0101",
                        b.span,
                        format!("`{}` is not a parameter here", b.param),
                    )
                    .label("not a type parameter of this template"),
                );
                return Vec::new();
            };
            b.ifaces
                .iter()
                .filter(|x| x.func.is_none())
                .filter_map(|x| iface(x, diags))
                .map(|i| (p, i))
                .collect()
        };
        for b in wheres {
            let got = bound(b, diags);
            all.extend(got);
        }
        let mut per_method = Vec::new();
        for m in &methods {
            let mut mine = Vec::new();
            for b in m.iter() {
                mine.extend(bound(b, diags));
            }
            per_method.push(mine);
        }
        // `struct Pair<T> : Show if T: Show`: the functions the interface
        // requires exist only where the condition holds.
        if let ast::Item::Struct(sd) = &prog.modules[mi].ast.items[ii] {
            for d in sd.ifaces.iter().filter(|d| !d.cond.is_empty()) {
                let name = match &d.module {
                    Some(m) => format!("{m}.{}", d.name),
                    None => d.name.clone(),
                };
                let quiet = &mut Diags::default();
                let Some(declared) = resolve_iface(sigs, mi, &name, d.span, quiet) else {
                    continue;
                };
                let mut cond = Vec::new();
                for b in &d.cond {
                    if let Some(p) = param_of(&b.param) {
                        for x in &b.ifaces {
                            if let Some(i) = iface(x, &mut Diags::default()) {
                                cond.push((p, i));
                            }
                        }
                    }
                }
                for (fi, f) in sd.fns.iter().enumerate() {
                    let fns = &sigs.ifaces[declared].fns;
                    if fns.iter().any(|x| x.name == f.name) {
                        per_method[fi].extend(cond.iter().copied());
                    }
                }
            }
        }
        // The functions a parameter must be, as in `F: bool fn(T)`.
        let mut funcs: Vec<(usize, &ast::TypeExpr)> = Vec::new();
        for (pi, g) in generics.iter().enumerate() {
            funcs.extend(
                g.bounds
                    .iter()
                    .filter_map(|b| Some((pi, b.func.as_deref()?))),
            );
        }
        for b in wheres {
            if let Some(p) = param_of(&b.param) {
                funcs.extend(
                    b.ifaces
                        .iter()
                        .filter_map(|x| Some((p, x.func.as_deref()?))),
                );
            }
        }
        for b in methods.iter().flat_map(|m| m.iter()) {
            if let Some(x) = b.ifaces.iter().find(|x| x.func.is_some()) {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        x.span,
                        "a function type bounds a parameter where the parameter is declared",
                    )
                    .label("not in the `where` of one function"),
                );
            }
        }
        if !funcs.is_empty() {
            let args: Vec<GenArg> = abstract_args(&sigs.templates[t], t);
            let env = template_env(&sigs.templates[t], t, &args);
            for (p, te) in funcs {
                let ty = resolve_type(sigs, mi, None, &env, te, false, diags);
                if let Ty::Fn(f) = ty {
                    sigs.templates[t].params[p].func = Some(*f);
                }
            }
        }
        for &(p, i) in &all {
            if !sigs.templates[t].params[p].bounds.contains(&i) {
                sigs.templates[t].params[p].bounds.push(i);
            }
        }
        // The functions of every interface a parameter may be bound by in
        // some body of the template.
        let mut every = all.clone();
        every.extend(per_method.iter().flatten().copied());
        sigs.templates[t].method_bounds = per_method;
        for (p, i) in every {
            let key = (t, p);
            for f in sigs.iface_fns(i).to_vec() {
                if sigs
                    .param_fns
                    .get(&key)
                    .is_some_and(|m| m.contains_key(&f.name))
                {
                    continue;
                }
                let me = Ty::Param(t, p);
                sigs.fns.push(FnInfo {
                    module: mi,
                    name: f.name.clone(),
                    is_pub: true,
                    span: sigs.templates[t].params[p].span,
                    decl: Span::default(),
                    params: f
                        .params
                        .iter()
                        .map(|x| ParamInfo {
                            ty: crate::ifaces::subst_self(&x.ty, i, &me),
                            ..x.clone()
                        })
                        .collect(),
                    ret: crate::ifaces::subst_self(&f.ret, i, &me),
                    c_name: String::new(),
                    owner: Some(me),
                    contract: Vec::new(),
                    test: None,
                    inst: None,
                    iface: Some(i),
                    unmet: None,
                    from_decl: None,
                    from: None,
                });
                let fid = sigs.fns.len() - 1;
                sigs.param_fns
                    .entry(key)
                    .or_default()
                    .insert(f.name.clone(), fid);
            }
        }
    }
}

/// A place for each function of the `extend`s, by module and item.
fn reserve_extends(sigs: &mut Sigs, prog: &Program) -> HashMap<(usize, usize), Vec<usize>> {
    let mut out = HashMap::new();
    for (mi, m) in prog.modules.iter().enumerate() {
        for (ii, item) in m.ast.items.iter().enumerate() {
            let ast::Item::Extend(decl) = item else {
                continue;
            };
            let ids = decl.fns.iter().map(|f| {
                sigs.fns.push(FnInfo {
                    module: mi,
                    name: f.name.clone(),
                    is_pub: true,
                    span: f.name_span,
                    decl: f.ret.span,
                    params: Vec::new(),
                    ret: Ty::Error,
                    c_name: String::new(),
                    owner: None,
                    contract: Vec::new(),
                    test: None,
                    inst: None,
                    iface: None,
                    unmet: None,
                    from_decl: None,
                    from: None,
                });
                sigs.fns.len() - 1
            });
            out.insert((mi, ii), ids.collect());
        }
    }
    out
}

/// The interface `base`, with its arguments, that the struct of `ty` declares
/// itself.
fn declares(sigs: &Sigs, prog: &Program, ty: &Ty, base: usize) -> Option<usize> {
    let Ty::Struct(s) = ty else { return None };
    let info = &sigs.structs[s.0];
    let env = info.inst.map(|i| {
        let inst = &sigs.instances[i];
        template_env(&sigs.templates[inst.template], inst.template, &inst.args)
    });
    let items = &prog.modules.get(info.module)?.ast.items;
    let sd = items.iter().find_map(|i| match i {
        ast::Item::Struct(sd) if sd.name_span == info.span => Some(sd),
        _ => None,
    })?;
    let env = env.unwrap_or_default();
    let all = decl_ifaces(sigs, info.module, &env, sd, &mut Diags::default());
    all.into_iter()
        .map(|d| d.iface)
        .find(|&i| sigs.iface_parts(i).0 == base)
}

/// The bounds of the parameters in the bodies of the instances, now that
/// they are known: those of the template, and of the `where` of the method.
fn instance_bounds(sigs: &mut Sigs) {
    for k in 0..sigs.inst_fns.len() {
        let f = &sigs.inst_fns[k];
        let Some(t) = f.env.template else { continue };
        let info = &sigs.templates[t];
        let mut bounds: Vec<Vec<usize>> = info.params.iter().map(|p| p.bounds.clone()).collect();
        let own = f.method.and_then(|m| info.method_bounds.get(m));
        for &(p, need) in own.into_iter().flatten() {
            if let Some(b) = bounds.get_mut(p) {
                b.push(need);
            }
        }
        sigs.inst_fns[k].env.bounds = bounds;
    }
}

/// The `extend` declarations: in the module of the interface or of the type
/// (E0706), once per type and interface, with a function for each of theirs.
fn collect_extends(
    sigs: &mut Sigs,
    prog: &Program,
    reserved: &HashMap<(usize, usize), Vec<usize>>,
    diags: &mut Diags,
) {
    for (mi, m) in prog.modules.iter().enumerate() {
        for (ii, item) in m.ast.items.iter().enumerate() {
            let ast::Item::Extend(decl) = item else {
                continue;
            };
            let ids = &reserved[&(mi, ii)];
            let ty = resolve_type(sigs, mi, None, &Env::default(), &decl.ty, false, diags);
            let name = match &decl.iface.module {
                Some(md) => format!("{md}.{}", decl.iface.name),
                None => decl.iface.name.clone(),
            };
            let named = Named {
                name: &name,
                args: &decl.iface.args,
                span: decl.iface.span,
            };
            let env = Env::default();
            let Some(iface) = named_iface(sigs, mi, Some(&ty), &env, &named, diags) else {
                continue;
            };
            if ty.is_error() {
                continue;
            }
            // Whether a value is a resource is read where the type is.
            use crate::ifaces::Core;
            if matches!(sigs.ifaces[iface].core, Some(Core::Drop | Core::Linear)) {
                let iname = sigs.iface_name(iface);
                diags.push(
                    Diagnostic::new(
                        "E0704",
                        decl.iface.span,
                        format!("an `extend` cannot give `{iname}` to a type"),
                    )
                    .label(format!("`{iname}` changes what a value of the type is"))
                    .help(format!("declare it on the struct: `struct Name : {iname}`")),
                );
                continue;
            }
            let own_iface = sigs.ifaces[iface].module == Some(mi);
            let own_type = sigs.module_of(&ty) == Some(mi);
            if !own_iface && !own_type {
                diags.push(
                    Diagnostic::new(
                        "E0706",
                        decl.span,
                        format!(
                            "`extend {} : {}` is outside the module of `{}` and of `{}`",
                            sigs.type_name(&ty),
                            sigs.iface_name(iface),
                            sigs.type_name(&ty),
                            sigs.iface_name(iface)
                        ),
                    )
                    .label("a third module cannot give a type an interface")
                    .help("write it next to the interface or next to the type"),
                );
                continue;
            }
            let base = sigs.iface_parts(iface).0;
            let mut before = sigs.extends.iter().filter(|x| x.ty == ty).map(|x| x.iface);
            let first = before
                .find(|&i| sigs.iface_parts(i).0 == base)
                .or_else(|| declares(sigs, prog, &ty, base));
            if let Some(first) = first.filter(|&i| i != iface) {
                diags.push(already_is(sigs, &ty, first, decl.iface.span));
                continue;
            }
            if first.is_some() {
                diags.push(
                    Diagnostic::new(
                        "E0102",
                        decl.iface.span,
                        format!(
                            "`{}` is already a `{}`",
                            sigs.type_name(&ty),
                            sigs.iface_name(iface)
                        ),
                    )
                    .label("a second implementation")
                    .help("a type is an interface in one way only (Chapter 18)"),
                );
                continue;
            }
            let base: String = sigs
                .type_name(&ty)
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let mut fns = HashMap::new();
            for (f, &id) in decl.fns.iter().zip(ids) {
                if fns.contains_key(&f.name) {
                    diags.error(
                        "E0102",
                        f.name_span,
                        format!("`{}` is declared twice here", f.name),
                    );
                    continue;
                }
                sigs.fns[id] = FnInfo {
                    module: mi,
                    name: f.name.clone(),
                    is_pub: true,
                    span: f.name_span,
                    decl: f.ret.span,
                    params: Vec::new(),
                    ret: Ty::Void,
                    c_name: format!(
                        "{}_x{}_{base}_{}_{}",
                        m.c_prefix,
                        sigs.extends.len(),
                        sigs.ifaces[iface].name,
                        f.name
                    ),
                    owner: Some(ty.clone()),
                    contract: f.contract.iter().map(|c| c.span).collect(),
                    test: None,
                    inst: None,
                    iface: None,
                    unmet: None,
                    from_decl: None,
                    from: None,
                };
                fns.insert(f.name.clone(), id);
            }
            sigs.extends.push(crate::ifaces::ExtendInfo {
                module: mi,
                item: ii,
                ty,
                iface,
                span: decl.iface.span,
                fns,
            });
        }
    }
}

/// A field of a struct: its type, `ref dyn I` and `const ref dyn I`
/// included, and `@cell`, which only the standard library writes.
fn field_info(
    sigs: &Sigs,
    module: usize,
    owner: Option<&Ty>,
    env: &Env,
    f: &ast::FieldDecl,
    diags: &mut Diags,
) -> FieldInfo {
    let ty = match (&f.ty.kind, f.mode) {
        (TypeKind::Dyn(m, n, a), ParamMode::Ref | ParamMode::ConstRef) => {
            let named = (m.as_deref(), n.as_str(), a.as_slice());
            match resolve_dyn(sigs, (module, owner, env), named, f.ty.span, diags) {
                Ty::Dyn(i, _) => Ty::Dyn(i, f.mode == ParamMode::Ref),
                other => other,
            }
        }
        (_, ParamMode::Ref | ParamMode::ConstRef) => {
            diags.push(
                Diagnostic::new(
                    "E0103",
                    f.ty.span,
                    "a field is a reference only to a `dyn` interface",
                )
                .label("not a `dyn` type")
                .help("hold a slice, or a `ref dyn` of an interface"),
            );
            Ty::Error
        }
        _ => resolve_type(sigs, module, owner, env, &f.ty, false, diags),
    };
    let std = crate::modules::is_std(&sigs.modules[module].key);
    let mut cell = false;
    let mut promised = None;
    for a in &f.attrs {
        if a.name == "cell" && std && !a.has_args && !cell {
            cell = true;
            continue;
        }
        if matches!(a.name.as_str(), "pure" | "changes") {
            let stored = matches!(ty, Ty::Fn(_) | Ty::Error) || sigs.kept(&ty).is_some();
            if !stored {
                diags.push(
                    Diagnostic::new(
                        "E0217",
                        a.span,
                        format!("`@{}` is not allowed here", a.name),
                    )
                    .label("only a field that keeps a function makes a promise"),
                );
                continue;
            }
            promised = promise(sigs, module, a, promised.is_some(), diags).or(promised);
            continue;
        }
        diags.push(
            Diagnostic::new(
                "E0217",
                a.span,
                format!("`@{}` is not allowed here", a.name),
            )
            .label("a field takes only `@pure` and `@changes`"),
        );
    }
    FieldInfo {
        name: f.name.clone(),
        ty,
        is_pub: f.is_pub,
        span: f.span,
        cell,
        promise: promised,
    }
}

/// The pools of `@pure`, none, and of `@changes(A, B)`.
fn promise(
    sigs: &Sigs,
    module: usize,
    a: &ast::Attr,
    second: bool,
    diags: &mut Diags,
) -> Option<Vec<StructId>> {
    let mut wrong = |span: Span, message: String, label: &str| {
        diags.push(Diagnostic::new("E0217", span, message).label(label.to_string()));
        None
    };
    if second {
        let message = format!("`@{}` after another promise", a.name);
        return wrong(a.span, message, "one says it all");
    }
    match a.name.as_str() {
        "pure" if a.has_args => {
            let message = "`@pure` takes no arguments".into();
            wrong(a.span, message, "write `@pure` alone")
        }
        "pure" => Some(Vec::new()),
        "changes" if a.names.is_empty() => {
            let message = "`@changes` needs the names of pools, as in `@changes(Tasks)`".into();
            wrong(a.span, message, "which pools the function may change")
        }
        "changes" => {
            let mut pools = Vec::new();
            for (name, span) in &a.names {
                match sigs.pool_named(module, name) {
                    Some(p) => pools.push(p),
                    None => {
                        let message = format!("`{name}` is not a pool");
                        return wrong(
                            *span,
                            message,
                            "not a pool of this module or an imported one",
                        );
                    }
                }
            }
            Some(pools)
        }
        other => {
            let message = format!("`@{other}` is not allowed here");
            wrong(
                a.span,
                message,
                "a function of an interface takes only `@pure` and `@changes`",
            )
        }
    }
}

/// What the attributes of a struct say, as the fields of `StructInfo`.
#[derive(Default)]
struct StructAttrs {
    sequence: Option<(usize, usize)>,
    text: bool,
    walk_only: bool,
    holes: Option<(usize, usize)>,
    release: Option<String>,
}

impl StructAttrs {
    fn keep_in(self, info: &mut StructInfo) {
        info.sequence = self.sequence;
        info.text = self.text;
        info.walk_only = self.walk_only;
        info.holes = self.holes;
        info.release = self.release;
    }
}

/// The struct a program names as a type, or `E0201` when it is a pool: only
/// the declaration makes one.
fn pool_as_type(sigs: &Sigs, s: StructId, span: Span, diags: &mut Diags) -> Ty {
    let info = &sigs.structs[s.0];
    if !(info.pool || info.inner) || crate::pools::is_text(span, sigs.pool_file) {
        return Ty::Struct(s);
    }
    let name = &info.name;
    let help = if info.inner {
        "take the value that has the pool"
    } else {
        "every function reaches the pool by its name"
    };
    diags.push(
        Diagnostic::new("E0201", span, format!("`{name}` is a pool, not a type"))
            .label("used as a type")
            .help(format!("{help}; its handle is `{name}.Id`")),
    );
    Ty::Error
}

/// `E0205` for a pool whose memory comes from a field that is not a
/// `const ref dyn mem.Allocator`.
fn pool_lenders(
    sigs: &Sigs,
    module: usize,
    fields: &[FieldInfo],
    s: &ast::StructDecl,
    diags: &mut Diags,
) {
    let mem = sigs.modules[module].imports.get(crate::pools::MEM);
    let iface = mem.and_then(|t| match t {
        Target::Module(m) => match sigs.lookup(*m, "Allocator")? {
            ItemRef::Iface(i) => Some(i),
            _ => None,
        },
        _ => None,
    });
    for p in &s.pools {
        let Some(lender) = crate::pools::lender(p, s) else {
            continue;
        };
        let Some(f) = fields.iter().find(|f| f.name == lender) else {
            continue;
        };
        let good = matches!(f.ty, Ty::Dyn(i, false) if Some(i) == iface);
        if good || f.ty.is_error() {
            continue;
        }
        diags.push(
            Diagnostic::new(
                "E0205",
                p.span,
                format!(
                    "the pool `{}` cannot take its memory from `{lender}`",
                    p.name
                ),
            )
            .label(format!("`{lender}` is a `{}`", sigs.type_name(&f.ty)))
            .help("declare the field as `const ref dyn mem.Allocator`"),
        );
    }
}

/// `E0201` for a pool with more places than its handles can number.
fn pool_places(fields: &[FieldInfo], s: &ast::StructDecl, diags: &mut Diags) {
    for (info, f) in fields.iter().zip(&s.fields) {
        match info.ty {
            Ty::Array(_, n)
                if f.name == crate::pools::VALUES
                    && n > crate::pools::PLACES
                    && !crate::types::is_unknown_len(n) =>
            {
                diags.push(
                    Diagnostic::new(
                        "E0201",
                        f.ty.span,
                        format!("a pool has at most {} places", crate::pools::PLACES),
                    )
                    .label(format!("{n} places"))
                    .help("the place of a handle has 16 bits"),
                );
            }
            _ => {}
        }
    }
}

/// The attributes of a struct: `@sequence(data, count)`, `@walk`, `@text`
/// and `@release(f)` in the standard library, and `E0217` for any other, or
/// anywhere else.
fn struct_attrs(
    sigs: &Sigs,
    module: usize,
    sd: &ast::StructDecl,
    fields: &[FieldInfo],
    diags: &mut Diags,
) -> StructAttrs {
    let mut out = StructAttrs::default();
    let std = crate::modules::is_std(&sigs.modules[module].key);
    for a in &sd.attrs {
        let found = |n: &str| fields.iter().position(|f| f.name == n);
        if crate::pools::is_text(a.span, sigs.pool_file) {
            continue;
        }
        if a.name == "text" && std && !a.has_args {
            out.text = true;
            continue;
        }
        if a.name == "closure" && std && !a.has_args {
            continue;
        }
        if let ("release", Some((f, _)), true) = (a.name.as_str(), &a.arg, std) {
            if sd.fns.iter().any(|x| &x.name == f) {
                out.release = Some(f.clone());
                continue;
            }
        }
        if let ("walk", [_, _, (t, _), (h, _)]) = (a.name.as_str(), a.names.as_slice()) {
            out.holes = found(t).zip(found(h));
        }
        let got = match (a.name.as_str(), a.names.as_slice()) {
            ("sequence", [(d, _), (c, _)])
            | ("walk", [(d, _), (c, _)] | [(d, _), (c, _), _, _])
                if std =>
            {
                match (found(d), found(c)) {
                    (Some(d), Some(c))
                        if matches!(
                            fields[d].ty,
                            Ty::Array(..) | Ty::Slice(_, View::Mut) | Ty::Error
                        ) && matches!(fields[c].ty, Ty::Int(IntTy::Usize)) =>
                    {
                        Some((d, c))
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        match got {
            Some(s) => {
                out.sequence = Some(s);
                out.walk_only = a.name == "walk";
            }
            None => diags.push(
                Diagnostic::new(
                    "E0217",
                    a.span,
                    format!("`@{}` is not allowed here", a.name),
                )
                .label("a struct takes no attributes"),
            ),
        }
    }
    out
}

/// The interfaces a struct declares after `:`, with their conditions.
/// Whether a struct declares this interface of the language.
fn names(sd: &ast::StructDecl, iface: &str) -> bool {
    let mut all = sd.ifaces.iter();
    all.any(|i| i.module.is_none() && i.name == iface)
}

fn decl_ifaces(
    sigs: &Sigs,
    module: usize,
    env: &Env,
    sd: &ast::StructDecl,
    diags: &mut Diags,
) -> Vec<crate::ifaces::DeclIface> {
    let mut out = Vec::new();
    for d in &sd.ifaces {
        let name = match &d.module {
            Some(m) => format!("{m}.{}", d.name),
            None => d.name.clone(),
        };
        let named = Named {
            name: &name,
            args: &d.args,
            span: d.span,
        };
        let Some(iface) = named_iface(sigs, module, None, env, &named, diags) else {
            continue;
        };
        let mut cond = Vec::new();
        for b in &d.cond {
            let Some(p) = sd.generics.iter().position(|g| g.name == b.param) else {
                diags.error(
                    "E0101",
                    b.span,
                    format!("`{}` is not a parameter of `{}`", b.param, sd.name),
                );
                continue;
            };
            for x in &b.ifaces {
                let named = Named {
                    name: &x.name,
                    args: &x.args,
                    span: x.span,
                };
                if let Some(i) = named_iface(sigs, module, None, env, &named, diags) {
                    cond.push((p, i));
                }
            }
        }
        out.push(crate::ifaces::DeclIface {
            iface,
            span: d.span,
            cond,
        });
    }
    out
}

fn make_instance(sigs: &mut Sigs, prog: &Program, t: usize, args: Vec<GenArg>, is_abstract: bool) {
    let tinfo = sigs.templates[t].clone();
    let inst = sigs.instances.len();
    let env = template_env(&tinfo, t, &args);
    let shown = format!("{}<{}>", plain_name(&tinfo.name), args_text(sigs, &args));
    let c_name = if is_abstract {
        format!("{}_T", tinfo.c_base)
    } else {
        format!("{}_{}", tinfo.c_base, mangle_args(sigs, &args))
    };
    // A name the program already uses, as a struct `Pair_u8_u8` next to
    // `Pair<u8, u8>`, gets the number of the instance until it is free.
    let taken = |name: &str| {
        let method = |f: &FnInfo| {
            f.c_name.len() > name.len()
                && f.c_name.starts_with(name)
                && f.c_name.as_bytes()[name.len()] == b'_'
        };
        sigs.structs.iter().any(|x| x.c_name == name)
            || sigs.enums.iter().any(|x| x.c_name == name)
            || sigs
                .fns
                .iter()
                .any(|f| f.c_name == name || (f.inst.is_none() && method(f)))
    };
    let mut c_name = c_name;
    while taken(&c_name) {
        c_name = format!("{c_name}_{inst}");
    }
    let mut instance = Instance {
        template: t,
        args: args.clone(),
        sid: None,
        fid: None,
        is_abstract,
        dependent: args.iter().any(|a| match a {
            GenArg::Ty(t) => depends(sigs, t),
            GenArg::Val(v) => v.is_none(),
        }),
    };
    match &prog.modules[tinfo.module].ast.items[tinfo.item] {
        ast::Item::Struct(sd) => {
            let sid = StructId(sigs.structs.len());
            let mut fns = HashMap::new();
            for (fi, f) in sd.fns.iter().enumerate() {
                if fns.contains_key(&f.name) {
                    continue;
                }
                sigs.fns.push(FnInfo {
                    module: tinfo.module,
                    name: f.name.clone(),
                    is_pub: f.is_pub,
                    span: f.name_span,
                    decl: f.ret.span,
                    params: Vec::new(),
                    ret: Ty::Void,
                    c_name: format!("{c_name}_{}", f.name),
                    owner: Some(Ty::Struct(sid)),
                    contract: f.contract.iter().map(|c| c.span).collect(),
                    test: None,
                    inst: Some(inst),
                    iface: None,
                    unmet: None,
                    from_decl: None,
                    from: None,
                });
                let fid = sigs.fns.len() - 1;
                fns.insert(f.name.clone(), fid);
                sigs.inst_fns.push(InstFn {
                    fn_id: fid,
                    module: tinfo.module,
                    item: tinfo.item,
                    method: Some(fi),
                    env: env.clone(),
                    is_abstract,
                });
            }
            sigs.structs.push(StructInfo {
                module: tinfo.module,
                name: shown,
                is_pub: sd.is_pub,
                span: sd.name_span,
                fields: Vec::new(),
                c_name,
                fns,
                zero: names(sd, "Zero"),
                drops: names(sd, "Drop"),
                linear: names(sd, "Linear"),
                is_ref: sd.is_ref,
                inst: Some(inst),
                ifaces: Vec::new(),
                sequence: None,
                text: false,
                walk_only: false,
                holes: None,
                release: None,
                closure: None,
                kept: sigs.kept_args(t, &args),
                pool: false,
                handle: false,
                inner: false,
                lender: None,
                own_blocks: false,
            });
            instance.sid = Some(sid);
        }
        ast::Item::Fn(f) => {
            sigs.fns.push(FnInfo {
                module: tinfo.module,
                name: plain_name(&f.name).to_string(),
                is_pub: f.is_pub,
                span: f.name_span,
                decl: f.ret.span,
                params: Vec::new(),
                ret: Ty::Void,
                c_name,
                owner: None,
                contract: f.contract.iter().map(|c| c.span).collect(),
                test: None,
                inst: Some(inst),
                iface: None,
                unmet: None,
                from_decl: None,
                from: None,
            });
            let fid = sigs.fns.len() - 1;
            sigs.inst_fns.push(InstFn {
                fn_id: fid,
                module: tinfo.module,
                item: tinfo.item,
                method: None,
                env,
                is_abstract,
            });
            instance.fid = Some(fid);
        }
        _ => return,
    }
    sigs.inst_index.insert((t, args), inst);
    sigs.instances.push(instance);
}

/// The fields of the struct instances and the signatures of the functions of
/// every instance, with the template's parameters replaced by its arguments.
fn instance_signatures(sigs: &mut Sigs, prog: &Program, known: &Known, diags: &mut Diags) {
    for i in 0..sigs.instances.len() {
        let inst = sigs.instances[i].clone();
        let tinfo = sigs.templates[inst.template].clone();
        let env = template_env(&tinfo, inst.template, &inst.args);
        // Only the instance that checks the template on its own reports the
        // errors of its declarations; the others would repeat them.
        let mut scratch = Diags::default();
        let d: &mut Diags = if inst.is_abstract {
            diags
        } else {
            &mut scratch
        };
        instance_signature(sigs, prog, &inst, &tinfo, &env, d);
        if !inst.is_abstract {
            // What only a concrete instance shows, as a length that does
            // not fit, names the instance.
            let name = sigs.instance_name(i);
            // Of a type of the library, the place is where it was written,
            // as `Text<0>`.
            let library = sigs.modules[tinfo.module].key.starts_with("std.");
            let asked = known.asked.get(&(inst.template, inst.args.clone()));
            for mut e in scratch.list {
                if let (true, Some(at)) = (library, asked) {
                    e.span = *at;
                }
                diags.push(e.note(format!("in the instance `{name}`")));
            }
        }
    }
}

fn instance_signature(
    sigs: &mut Sigs,
    prog: &Program,
    inst: &Instance,
    tinfo: &TemplateInfo,
    env: &Env,
    d: &mut Diags,
) {
    {
        let mi = tinfo.module;
        let env = env.clone();
        match &prog.modules[mi].ast.items[tinfo.item] {
            ast::Item::Struct(sd) => {
                let Some(sid) = inst.sid else { return };
                let owner = Ty::Struct(sid);
                let mut fields: Vec<FieldInfo> = Vec::new();
                for f in &sd.fields {
                    let info = field_info(sigs, mi, Some(&owner), &env, f, d);
                    if fields.iter().any(|x| x.name == f.name) {
                        d.error(
                            "E0102",
                            f.span,
                            format!("field `{}` is declared twice", f.name),
                        );
                    }
                    fields.push(info);
                }
                let attrs = struct_attrs(sigs, mi, sd, &fields, d);
                attrs.keep_in(&mut sigs.structs[sid.0]);
                sigs.structs[sid.0].fields = fields;
                for f in &sd.fns {
                    let Some(&fid) = sigs.structs[sid.0].fns.get(&f.name) else {
                        continue;
                    };
                    if sigs.fns[fid].span != f.name_span {
                        continue;
                    }
                    let (params, ret) = fn_signature(sigs, mi, Some(&owner), &env, f, d);
                    sigs.fns[fid].params = params;
                    sigs.fns[fid].from_decl = f.from.clone();
                    sigs.fns[fid].ret = ret;
                }
            }
            ast::Item::Fn(f) => {
                let Some(fid) = inst.fid else { return };
                let owner = owner_type(sigs, tinfo, &inst.args);
                let (params, ret) = fn_signature(sigs, mi, owner.as_ref(), &env, f, d);
                sigs.fns[fid].owner = owner;
                sigs.fns[fid].params = params;
                sigs.fns[fid].from_decl = f.from.clone();
                sigs.fns[fid].ret = ret;
            }
            _ => {}
        }
    }
}

/// What `Self` is in a function written in an interface or a struct that is
/// a template of its own, for these arguments.
fn owner_type(sigs: &Sigs, tinfo: &TemplateInfo, args: &[GenArg]) -> Option<Ty> {
    match tinfo.owner.as_ref()? {
        ast::Owner::Given(_) => match args.first()? {
            GenArg::Ty(t) => Some(t.clone()),
            GenArg::Val(_) => None,
        },
        ast::Owner::Method(name, n) => match sigs.modules[tinfo.module].items.get(name)? {
            ItemRef::Struct(s) => Some(Ty::Struct(*s)),
            ItemRef::Enum(e) => Some(Ty::Enum(*e)),
            ItemRef::Template(t) => {
                let i = sigs.instance(*t, args.get(..*n)?, tinfo.span)?;
                Some(Ty::Struct(sigs.instances[i].sid?))
            }
            _ => None,
        },
    }
}

/// `E0705`: a type is declared an interface a second time, with other
/// arguments.
fn already_is(sigs: &Sigs, ty: &Ty, first: usize, span: Span) -> Diagnostic {
    Diagnostic::new(
        "E0705",
        span,
        format!(
            "`{}` is already a `{}`",
            sigs.type_name(ty),
            sigs.iface_name(first)
        ),
    )
    .label("the same interface, once more")
    .help("a type is each interface once, with one set of arguments")
}

/// The arguments of an instance as the book writes them: `u8, 4`.
pub fn args_text(sigs: &Sigs, args: &[GenArg]) -> String {
    args.iter()
        .map(|a| match a {
            GenArg::Ty(t) => sigs.type_name(t),
            GenArg::Val(Some(v)) => v.to_string(),
            GenArg::Val(None) => "?".into(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The arguments of an instance in a C name: `u8_4`.
fn mangle_args(sigs: &Sigs, args: &[GenArg]) -> String {
    fn ty(sigs: &Sigs, t: &Ty) -> String {
        match t {
            Ty::Int(i) => i.name().into(),
            Ty::Float(crate::types::FloatTy::F32) => "f32".into(),
            Ty::Float(crate::types::FloatTy::F64) => "f64".into(),
            Ty::Bool => "bool".into(),
            Ty::Rune => "rune".into(),
            Ty::Void => "void".into(),
            Ty::Struct(s) => sigs.structs[s.0].c_name.clone(),
            Ty::Enum(e) => sigs.enums[e.0].c_name.clone(),
            Ty::Ranged(r) => sigs.ranges[r.0].name.clone(),
            Ty::File => "File".into(),
            Ty::Array(t, n) => format!("A{n}{}", ty(sigs, t)),
            Ty::Slice(_, View::Text) => "str".into(),
            Ty::Slice(t, v) => {
                let m = if *v == View::Mut { "m" } else { "" };
                format!("S{m}{}", ty(sigs, t))
            }
            Ty::Opt(t) => format!("O{}", ty(sigs, t)),
            Ty::Ref(t, m) => format!("F{}{}", if *m { "m" } else { "" }, ty(sigs, t)),
            Ty::Res(t, e) => format!("R{}E{}", ty(sigs, t), ty(sigs, e)),
            Ty::Param(_, i) => format!("P{i}"),
            Ty::Dyn(i, m) => format!("D{}{}", if *m { "m" } else { "" }, sigs.iface_c(*i)),
            Ty::Fn(f) => {
                let ps: String = f
                    .params
                    .iter()
                    .map(|(m, t)| {
                        let m = match m {
                            ParamMode::Value => "",
                            ParamMode::Ref => "r",
                            ParamMode::ConstRef => "c",
                        };
                        format!("_{m}{}", ty(sigs, t))
                    })
                    .collect();
                format!("fn{}{ps}_{}", f.params.len(), ty(sigs, &f.ret))
            }
            Ty::Error => "err".into(),
        }
    }
    args.iter()
        .map(|a| match a {
            GenArg::Ty(t) => ty(sigs, t),
            GenArg::Val(Some(v)) if *v < 0 => format!("m{}", -v),
            GenArg::Val(Some(v)) => v.to_string(),
            GenArg::Val(None) => "V".into(),
        })
        .collect::<Vec<_>>()
        .join("_")
}

/// The value of the constant `c`, named `n`, where a value known at compile
/// time is expected.
fn const_value(
    sigs: &Sigs,
    c: usize,
    n: &str,
    span: Span,
    diags: &mut Diags,
) -> Option<Option<i128>> {
    match &sigs.consts[c].value {
        ConstVal::Int(v) => Some(Some(*v)),
        ConstVal::Bool(b) => Some(Some(*b as i128)),
        // Its own error was reported at the constant.
        ConstVal::Error => None,
        _ => {
            diags.error("E0205", span, format!("`{n}` is not a number"));
            None
        }
    }
}

/// `CAP` or `lim.CAP` written where a type could be, read as a value.
pub fn named_value(module: Option<&str>, name: &str, span: Span) -> ast::Expr {
    let name_expr = |n: &str| ast::Expr {
        kind: ExprKind::Name(n.to_string()),
        span,
        paren: false,
    };
    match module {
        None => name_expr(name),
        Some(m) => ast::Expr {
            kind: ExprKind::Field(Box::new(name_expr(m)), name.to_string(), span),
            span,
            paren: false,
        },
    }
}

/// The value of an argument or a length written in a type: `4`, `N`, `N * 2`
/// or a constant. `Some(None)` when it depends on a value parameter not known
/// yet; `None` after an error.
pub fn value_arg(
    sigs: &Sigs,
    module: usize,
    env: &Env,
    e: &ast::Expr,
    diags: &mut Diags,
) -> Option<Option<i128>> {
    match &e.kind {
        ExprKind::Int(v) => Some(Some(*v as i128)),
        ExprKind::Bool(b) => Some(Some(*b as i128)),
        ExprKind::Name(n) => {
            if let Some((_, a)) = env.get(n) {
                return match a {
                    GenArg::Val(v) => Some(*v),
                    GenArg::Ty(_) => {
                        diags.error(
                            "E0205",
                            e.span,
                            format!("`{n}` is a type, and a value is expected here"),
                        );
                        None
                    }
                };
            }
            if let Some(ItemRef::Const(c)) = sigs.lookup(module, n) {
                return const_value(sigs, c, n, e.span, diags);
            }
            diags.push(
                Diagnostic::new("E0101", e.span, format!("unknown name `{n}`"))
                    .label("not a value known at compile time"),
            );
            None
        }
        // `lim.CAP`: a constant of another module.
        ExprKind::Field(base, n, _) if matches!(&base.kind, ExprKind::Name(_)) => {
            let ExprKind::Name(m) = &base.kind else {
                unreachable!()
            };
            let Some(Target::Module(other)) = sigs.modules[module].imports.get(m).copied() else {
                diags.push(
                    Diagnostic::new("E0201", e.span, "this is not a value known at compile time")
                        .label("a number, a value parameter or a constant"),
                );
                return None;
            };
            let Some(ItemRef::Const(c)) = sigs.lookup(other, n) else {
                diags.push(
                    Diagnostic::new("E0201", e.span, "this is not a value known at compile time")
                        .label("a number, a value parameter or a constant"),
                );
                return None;
            };
            if !sigs.consts[c].is_pub {
                diags.error(
                    "E0302",
                    e.span,
                    format!("constant `{n}` is private to module `{m}`"),
                );
                return None;
            }
            const_value(sigs, c, n, e.span, diags)
        }
        ExprKind::Unary(UnOp::Neg, x) => Some(value_arg(sigs, module, env, x, diags)?.map(|v| -v)),
        ExprKind::Unary(UnOp::Not, x) => {
            Some(value_arg(sigs, module, env, x, diags)?.map(|v| (v == 0) as i128))
        }
        ExprKind::Binary(op, a, b, _) => {
            let a = value_arg(sigs, module, env, a, diags)?;
            let b = value_arg(sigs, module, env, b, diags)?;
            let (Some(a), Some(b)) = (a, b) else {
                return Some(None);
            };
            let v = match op {
                BinOp::Add => a.checked_add(b),
                BinOp::Sub => a.checked_sub(b),
                BinOp::Mul => a.checked_mul(b),
                BinOp::Div if b != 0 => Some(a / b),
                BinOp::Rem if b != 0 => Some(a % b),
                BinOp::Eq => Some((a == b) as i128),
                BinOp::Ne => Some((a != b) as i128),
                BinOp::Lt => Some((a < b) as i128),
                BinOp::Le => Some((a <= b) as i128),
                BinOp::Gt => Some((a > b) as i128),
                BinOp::Ge => Some((a >= b) as i128),
                BinOp::And => Some((a != 0 && b != 0) as i128),
                BinOp::Or => Some((a != 0 || b != 0) as i128),
                _ => None,
            };
            match v {
                Some(v) => Some(Some(v)),
                None => {
                    diags.error(
                        "E0703",
                        e.span,
                        "this value cannot be computed for these arguments",
                    );
                    None
                }
            }
        }
        _ => {
            diags.push(
                Diagnostic::new("E0201", e.span, "this is not a value known at compile time")
                    .label("a number, a value parameter or a constant"),
            );
            None
        }
    }
}

/// `Queue<u8, 4>`: the instance of a template for the arguments written. The
/// conditions of its `where` are checked here, at the use (E0703).
#[allow(clippy::too_many_arguments)]
fn resolve_generic(
    sigs: &Sigs,
    module: usize,
    self_ty: Option<&Ty>,
    env: &Env,
    te: &TypeExpr,
    m: Option<&str>,
    name: &str,
    args: &[TypeExpr],
    diags: &mut Diags,
) -> Ty {
    let item = match m {
        None => sigs.lookup_form(module, name, args.len()),
        Some(m) => match sigs.modules[module].imports.get(m) {
            Some(Target::Module(other)) => sigs.lookup_form(*other, name, args.len()),
            _ => None,
        },
    };
    let Some(ItemRef::Template(t)) = item else {
        diags.push(
            Diagnostic::new("E0103", te.span, format!("unknown template `{name}`"))
                .label("not a generic struct"),
        );
        return Ty::Error;
    };
    let tinfo = &sigs.templates[t];
    if tinfo.kind != TemplKind::Struct {
        diags.error(
            "E0103",
            te.span,
            format!("`{name}` is a function, not a type"),
        );
        return Ty::Error;
    }
    if m.is_some() && !tinfo.is_pub {
        diags.push(
            Diagnostic::new(
                "E0302",
                te.span,
                format!("struct `{name}` is private to its module"),
            )
            .help("mark it `pub` to use it here"),
        );
    }
    if args.len() != tinfo.params.len() {
        diags.push(
            Diagnostic::new(
                "E0205",
                te.span,
                format!(
                    "`{name}` takes {} argument(s), and {} are written",
                    tinfo.params.len(),
                    args.len()
                ),
            )
            .label(format!(
                "`{name}<{}>`",
                tinfo
                    .params
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        );
        return Ty::Error;
    }
    let mut out = Vec::new();
    for (p, a) in tinfo.params.iter().zip(args) {
        match &p.val_ty {
            Some(vt) => {
                let v = match &a.kind {
                    TypeKind::Value(e) => value_arg(sigs, module, env, e, diags),
                    TypeKind::Named(None, n) if n == "auto" => {
                        diags.push(
                            Diagnostic::new(
                                "E0216",
                                a.span,
                                format!("`auto` in place of `{}` here", p.name),
                            )
                            .label("only a local variable with its initial value counts it")
                            .help("write the number"),
                        );
                        None
                    }
                    TypeKind::Named(m, n) => value_arg(
                        sigs,
                        module,
                        env,
                        &named_value(m.as_deref(), n, a.span),
                        diags,
                    ),
                    _ => {
                        diags.push(
                            Diagnostic::new(
                                "E0205",
                                a.span,
                                format!("`{}` is a value, and this is a type", p.name),
                            )
                            .label("a value is expected here"),
                        );
                        None
                    }
                };
                let Some(v) = v else { return Ty::Error };
                if let (Some(x), Ty::Int(it)) = (v, vt) {
                    if !it.fits(x) {
                        diags.error("E0703", a.span, format!("{x} does not fit `{}`", it.name()));
                        return Ty::Error;
                    }
                }
                out.push(GenArg::Val(v));
            }
            None => {
                if let TypeKind::Value(_) = a.kind {
                    diags.push(
                        Diagnostic::new(
                            "E0205",
                            a.span,
                            format!("`{}` is a type, and this is a value", p.name),
                        )
                        .label("a type is expected here"),
                    );
                    return Ty::Error;
                }
                let ty = resolve_type(sigs, module, self_ty, env, a, false, diags);
                if ty.is_error() {
                    return Ty::Error;
                }
                out.push(GenArg::Ty(ty));
            }
        }
    }
    if !conds_hold(sigs, t, &out, te.span, diags) {
        return Ty::Error;
    }
    if let (true, Some(GenArg::Ty(ty))) = (tinfo.kept, out.first()) {
        if !matches!(ty, Ty::Fn(_) | Ty::Param(..)) {
            let tn = sigs.type_name(ty);
            diags.push(
                Diagnostic::new(
                    "E0702",
                    args[0].span,
                    format!("`{tn}` is not the type of a function"),
                )
                .label("a function is expected here, as in `u32 fn(u32)`"),
            );
            return Ty::Error;
        }
    }
    // Each type must be what its parameter is bound by (E0702).
    for (i, a) in out.iter().enumerate() {
        let GenArg::Ty(ty) = a else { continue };
        if let Some(d) = sigs.linear_arg(ty, args.get(i).map_or(te.span, |x| x.span)) {
            diags.push(d);
            return Ty::Error;
        }
        for &need in &sigs.templates[t].params[i].bounds {
            let known: Vec<Option<GenArg>> = out.iter().cloned().map(Some).collect();
            let Some(need) = sigs.subst_iface(need, t, &known) else {
                return Ty::Error;
            };
            if !sigs.implements(ty, need, env) {
                let at = args.get(i).map_or(te.span, |x| x.span);
                let (tn, iname) = (sigs.type_name(ty), sigs.iface_name(need));
                diags.push(
                    Diagnostic::new("E0702", at, format!("`{tn}` is not a `{iname}`"))
                        .label(format!("this is a `{tn}`"))
                        .note(format!(
                            "`{}` requires `{iname}`",
                            sigs.templates[t].params[i].name
                        )),
                );
                return Ty::Error;
            }
        }
    }
    for (i, a) in out.iter().enumerate() {
        let GenArg::Ty(ty) = a else { continue };
        let Some(f) = &sigs.templates[t].params[i].func else {
            continue;
        };
        let found: Vec<Option<GenArg>> = out.iter().cloned().map(Some).collect();
        let Some(want) = sigs.subst(&Ty::Fn(Box::new(f.clone())), t, &found, te.span) else {
            return Ty::Error;
        };
        let fits = matches!(&want, Ty::Fn(w) if sigs.callable(ty) == Some(w));
        if !fits {
            let at = args.get(i).map_or(te.span, |x| x.span);
            let (tn, wn) = (sigs.type_name(ty), sigs.type_name(&want));
            diags.push(
                Diagnostic::new("E0702", at, format!("`{tn}` is not a `{wn}`"))
                    .label(format!("this is a `{tn}`"))
                    .note(format!(
                        "`{}` requires `{wn}`",
                        sigs.templates[t].params[i].name
                    )),
            );
            return Ty::Error;
        }
    }
    match sigs.instance(t, &out, te.span) {
        Some(i) => match sigs.instances[i].sid {
            Some(sid) => Ty::Struct(sid),
            None => Ty::Error,
        },
        None => Ty::Error,
    }
}

/// The `where` conditions of a struct template for these arguments. A
/// condition that does not hold is E0703 at the use.
pub fn conds_hold(sigs: &Sigs, t: usize, args: &[GenArg], at: Span, diags: &mut Diags) -> bool {
    let tinfo = &sigs.templates[t];
    let env = template_env(tinfo, t, args);
    for c in &tinfo.conds {
        let mut scratch = Diags::default();
        if let Some(Some(0)) = value_arg(sigs, tinfo.module, &env, c, &mut scratch) {
            let shown = format!("{}<{}>", plain_name(&tinfo.name), args_text(sigs, args));
            let text = c_text(c);
            diags.push(
                Diagnostic::new("E0703", at, format!("`{shown}` does not meet `{text}`"))
                    .label(format!("`{shown}`")),
            );
            return false;
        }
    }
    true
}

/// A condition as it was written, for a message.
fn c_text(e: &ast::Expr) -> String {
    match &e.kind {
        ExprKind::Int(v) => v.to_string(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Name(n) => n.clone(),
        ExprKind::Unary(UnOp::Neg, x) => format!("-{}", c_text(x)),
        ExprKind::Unary(UnOp::Not, x) => format!("!{}", c_text(x)),
        ExprKind::Binary(op, a, b, _) => format!("{} {} {}", c_text(a), op.symbol(), c_text(b)),
        _ => "...".into(),
    }
}

/// `from(...)` of every function, by the positions of its parameters and
/// the fields named after them (research.md R16). A name that is not a
/// parameter, or a field the parameter does not have, is `E0101`.
fn resolve_froms(sigs: &mut Sigs, diags: &mut Diags) {
    for fid in 0..sigs.fns.len() {
        let Some(decl) = sigs.fns[fid].from_decl.clone() else {
            continue;
        };
        // An instance repeats its template's errors; they are told once.
        let quiet = sigs.fns[fid]
            .inst
            .is_some_and(|i| !sigs.instances[i].is_abstract);
        let mut local = Diags::default();
        let path = |sigs: &Sigs, p: &ast::FromPath, d: &mut Diags| -> Option<(usize, Vec<usize>)> {
            let f = &sigs.fns[fid];
            let Some(k) = f.params.iter().position(|x| x.name == p.parts[0]) else {
                d.push(
                    Diagnostic::new(
                        "E0101",
                        p.span,
                        format!("`{}` is not a parameter of `{}`", p.parts[0], f.name),
                    )
                    .label("`from` names the parameters"),
                );
                return None;
            };
            let mut ty = f.params[k].ty.clone();
            let mut fields = Vec::new();
            for name in &p.parts[1..] {
                let found = match &ty {
                    Ty::Struct(s) => sigs.structs[s.0]
                        .fields
                        .iter()
                        .position(|x| &x.name == name)
                        .map(|i| (i, sigs.structs[s.0].fields[i].ty.clone())),
                    _ => None,
                };
                let Some((i, t)) = found else {
                    d.push(
                        Diagnostic::new(
                            "E0101",
                            p.span,
                            format!("`{}` has no field `{name}`", sigs.type_name(&ty)),
                        )
                        .label("not a field of the parameter"),
                    );
                    return None;
                };
                fields.push(i);
                ty = t;
            }
            Some((k, fields))
        };
        let mut info = FromInfo {
            result: None,
            stores: Vec::new(),
        };
        if !decl.result.is_empty() {
            let mut list = Vec::new();
            for p in &decl.result {
                if let Some(x) = path(sigs, p, &mut local) {
                    list.push(x);
                }
            }
            info.result = Some(list);
        }
        for (dest, origin) in &decl.stores {
            if let (Some((d, _)), Some((o, _))) =
                (path(sigs, dest, &mut local), path(sigs, origin, &mut local))
            {
                info.stores.push((d, o));
            }
        }
        if !quiet {
            diags.extend(local);
        }
        sigs.fns[fid].from = Some(info);
    }
}
