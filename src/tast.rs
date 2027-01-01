//! The typed tree that phase 3 produces and phase 4 reads. Every type decision
//! is already made here; emission only translates.

use crate::ast::{ArithMode, BinOp, UnOp};
use crate::sigs::Sigs;
use crate::span::Span;
use crate::types::{EnumId, IntTy, StructId, Ty};

pub type LocalId = usize;

#[derive(Debug, Clone)]
pub struct Local {
    pub name: String,
    pub ty: Ty,
    /// Constants and loop variables cannot be assigned.
    pub mutable: bool,
    pub c_name: String,
    /// A `ref` or `const ref` parameter: in C, a pointer to the caller's value.
    pub by_ref: bool,
    /// A `const ref` parameter: it can only be read.
    pub read_only: bool,
    /// Where the variable is declared, for the notes of the borrow checker.
    pub span: Span,
    /// Stands for a pool of a module (Chapter 24): one variable of the
    /// program, which every function that uses it has under its name.
    pub pool: bool,
    /// Stands for a variable of a module (Chapter 26), as one for a pool
    /// does. `pool` is also `true`.
    pub global: bool,
    /// Not a variable: a field or a variant of a type, in a `for` that is
    /// written out (Chapter 32).
    pub part: Option<Box<Part>>,
}

/// What the name of a `for` over `T.fields` or `T.variants` is, in each copy.
#[derive(Debug, Clone)]
pub struct Part {
    pub of: Ty,
    /// Whether it is a variant, and not a field.
    pub variant: bool,
    pub at: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvKind {
    /// `T(e)`: trap `convert` when the value does not fit.
    Checked,
    /// `T.wrap(e)`: keep the low bits.
    Wrap,
    /// `T.sat(e)`: stop at the type's limit.
    Sat,
    /// `T(e)` inside `checked(...)`: `none` when the value does not fit.
    Report,
}

#[derive(Debug, Clone)]
pub enum FmtPart {
    Text(Vec<u8>),
    Value(TExpr, Form),
}

/// How a value is written in a text: what goes after the `:` in the braces
/// (Chapter 21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// `{x}`.
    Plain,
    /// `{x:x}` and `{x:02x}`: in hexadecimal, with at least so many digits.
    Hex(u8),
    /// `{x:c}`: as a letter.
    Letter,
}

#[derive(Debug, Clone)]
pub struct TExpr {
    pub kind: TExprKind,
    pub ty: Ty,
    pub span: Span,
    /// The value when it is known at compile time (literals, constants and
    /// operators over them).
    pub cval: Option<i128>,
}

impl TExpr {
    /// Whether nothing runs after it: a `panic`, or `trap.end()`.
    pub fn ends_program(&self) -> bool {
        matches!(
            self.kind,
            TExprKind::Panic(_) | TExprKind::Builtin(Builtin::Task(TaskFn::TrapEnd), _)
        )
    }
}

#[derive(Debug, Clone)]
pub enum TExprKind {
    Int(i128),
    Float(f64),
    Bool(bool),
    Local(LocalId),
    /// A text literal: a `str` that lives for the whole program.
    Str(Vec<u8>),
    /// A module constant that is not a number (a struct, an array, a `str`):
    /// it lives in read-only memory.
    Global(usize),
    Call(usize, Vec<TExpr>),
    Field(Box<TExpr>, usize),
    /// `base[idx]` on an array (`len` is its length) or a slice (`len` is
    /// `None`). `proven` when the position is known to be in range, so the
    /// check is not emitted (FR-052).
    Index {
        base: Box<TExpr>,
        idx: Box<TExpr>,
        len: Option<u64>,
        proven: bool,
    },
    /// `.len()` of a slice.
    Len(Box<TExpr>),
    /// A slice of an array or slice: `base[lo..hi]`, or all of it when there
    /// is no range (an array passed where a slice is expected). `mutable`
    /// when it was written with `&`.
    SliceOf {
        base: Box<TExpr>,
        range: Option<(Box<TExpr>, Box<TExpr>)>,
        mutable: bool,
        /// A `str` cut at positions the program gives: each one is checked
        /// not to be in the middle of a letter (Chapter 6).
        cut: bool,
    },
    /// A call whose two arguments are evaluated in the order written and
    /// passed in the other: `a > b` is `less(b, a)` with `a` first.
    CallSwap(usize, Vec<TExpr>),
    /// An index checked against a count known only at run time, as a
    /// position of a list against its count (`true`: may equal it, for the
    /// end of a range). Traps `bounds` otherwise.
    Within(Box<TExpr>, Box<TExpr>, bool),
    /// A value used in two places and computed once, at the first: a list
    /// returned by a call, whose array and count are both read. The second
    /// place is `SharedAgain` with the same number.
    Shared(u32, Box<TExpr>),
    /// `u8.parse(s)` and the others: the result of the library's function,
    /// `u64!ParseError`, `i64!ParseError` or `str!ParseError`, as the type
    /// named. An integer is narrowed, as it always fits; a float is computed
    /// from the checked text, and the error (`Range`) is given when it is
    /// infinite.
    ParseNum(Box<TExpr>, Option<Box<TExpr>>),
    /// `Percent.parse(s)`: the `u64!ParseError` or `i64!ParseError` of the
    /// base type's parse, and the error (`Range`) for a value outside the
    /// range of the type.
    ParseRange(crate::types::RangeId, Box<TExpr>, Box<TExpr>),
    SharedAgain(u32),
    /// `text.format("...")`: the `Print` written into the text given as
    /// `&text`, or the error (the third) when it does not fit (Chapter 16).
    FormatInto(Box<TExpr>, Box<TExpr>, Box<TExpr>),
    /// `&place`, the argument of a `ref` parameter, and the address a
    /// reference to one value is bound to.
    Borrow(Box<TExpr>),
    /// The value a reference to one value names: the result of a call
    /// that returns `ref T` or `const ref T`, read or written in place.
    Deref(Box<TExpr>),
    /// A place of a type that is an interface, as a `ref dyn` or
    /// `const ref dyn` of it: the value's address and the table of its type.
    ToDyn(Box<TExpr>),
    /// `value.name(args)` on a `dyn I`: the function at position `k` of the
    /// interface, called through the table.
    DynCall(usize, usize, Box<TExpr>, Vec<TExpr>),
    /// A call of a value that is a function: a `fn`, a closure, or a
    /// parameter bound by a `fn` type (Chapter 22).
    CallFn(Box<TExpr>, Vec<TExpr>),
    /// A closure as a `fn`: the address of what it captured and its function.
    /// What captures nothing needs no place.
    ToFn(Box<TExpr>),
    /// A closure kept in a variable of its own, with no name, while a `fn`
    /// refers to it.
    Stored(LocalId, Box<TExpr>),
    /// A closure put in a `Closure<F, N>`, with what it carries.
    Keep(Box<TExpr>),
    /// A read of a resource that moves it out of a variable: the variable is
    /// no longer cleaned up at the end of its scope.
    Move(LocalId),
    /// A function of the standard library that is not a format.
    Builtin(Builtin, Vec<TExpr>),
    Unary(UnOp, Box<TExpr>, ArithMode),
    Binary(BinOp, Box<TExpr>, Box<TExpr>, ArithMode),
    /// Implicit widening between integer types.
    Widen(Box<TExpr>),
    Convert(ConvKind, Box<TExpr>),
    InitStruct(StructId, Vec<(usize, TExpr)>),
    InitArray(Vec<TExpr>),
    /// `{}`: every byte zero.
    Zero,
    Print {
        newline: bool,
        parts: Vec<FmtPart>,
    },
    Ask(IntTy, Vec<u8>),
    /// `x.bit(p)`, `x.with_bit(p, b)`, `x.field(s, w)`, `x.with_field(s, w, v)`:
    /// the receiver, then the arguments in the order written.
    BitMethod(BitOp, Box<TExpr>, Vec<TExpr>),
    /// `Type.Variant` or `Type.Variant(data, ...)`.
    EnumValue(EnumId, usize, Vec<TExpr>),
    /// The number of an enum with a representation: `u32(Baud.Fast)`.
    EnumNumber(Box<TExpr>),
    /// `Type.from(n)`: the variant whose number is `n`, or `none`.
    EnumFrom(EnumId, Box<TExpr>),
    /// `none`, of the optional type of the expression.
    NoneValue,
    /// A `T` where a `T?` is expected.
    WrapSome(Box<TExpr>),
    /// `e is pattern`.
    Is(Box<TExpr>, TPat),
    /// `opt else value`.
    OrElse(Box<TExpr>, Box<TExpr>),
    /// `opt else { ... }`: the block leaves when `opt` is `none`.
    OrElseBlock(Box<TExpr>, Vec<TStmt>),
    /// A `T` where a `T!E` is expected: it succeeded.
    WrapOk(Box<TExpr>),
    /// The success of a `void!E`: `return;` or the end of the function.
    OkVoid,
    /// An `E` where a `T!E` is expected: the error starts here, and so does
    /// its path (research.md R10).
    WrapErr(Box<TExpr>),
    /// `try e`: the error unions inside `e` are unwrapped, and the first
    /// error returns from the function.
    Try(Box<TExpr>),
    /// An error union inside a `try`, unwrapped to its value. When the
    /// `try` passes the error on and the function's error type is another
    /// enum, the variant that carries the error (Chapter 12).
    Unwrap(Box<TExpr>, Option<usize>),
    /// `try e else value`.
    TryElse(Box<TExpr>, Box<TExpr>),
    /// `try e else { ... }`: the block leaves when `e` fails.
    TryElseBlock(Box<TExpr>, Vec<TStmt>),
    /// `checked(e)`: `none` when an operation in `e` overflows.
    Checked(Box<TExpr>),
    /// `panic(text)`: trap `panic` with the program's own message.
    Panic(Box<TExpr>),
    /// `assert(cond, format, values...)`: the condition, its text as written
    /// and the parts of the message, empty when there is none.
    Assert {
        cond: Box<TExpr>,
        text: Vec<u8>,
        msg: Vec<FmtPart>,
    },
    /// `take(place)`: the value of the place, which is left with the zero
    /// value of its type (Chapter 17).
    Take(Box<TExpr>),
    /// A value parameter of a template checked on its own: a constant whose
    /// value is not known yet (never emitted).
    ValueParam(usize),
    Error,
}

/// A pattern, with its names already declared as variables (Chapter 10).
#[derive(Debug, Clone, PartialEq)]
pub enum TPat {
    Wild,
    Bind(LocalId),
    Int(i128),
    Str(Vec<u8>),
    /// A variant of an enum and the patterns of its data, one per field.
    Variant(EnumId, usize, Vec<TPat>),
    Some(Box<TPat>),
    None,
    /// `ok p` and `err p` of an error union.
    Ok(Box<TPat>),
    Err(Box<TPat>),
}

impl TPat {
    /// The variables the pattern declares.
    pub fn binds(&self, out: &mut Vec<LocalId>) {
        match self {
            TPat::Bind(id) => out.push(*id),
            TPat::Variant(_, _, ps) => ps.iter().for_each(|p| p.binds(out)),
            TPat::Some(p) | TPat::Ok(p) | TPat::Err(p) => p.binds(out),
            _ => {}
        }
    }
}

/// One `case` of a typed `switch`: its patterns (`default` is `_`) and body.
#[derive(Debug, Clone)]
pub struct TCase {
    pub pats: Vec<TPat>,
    pub body: Vec<TStmt>,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    /// `io.read_line(ref u8[] buffer)`.
    ReadLine,
    /// `io.ask_str(str prompt, ref u8[] buffer)`.
    AskStr,
    /// `fs.open(str path)`, to read.
    FsOpen,
    /// `fs.create(str path)`, to write.
    FsCreate,
    /// `fs.write(ref fs.File file, str text)`.
    FsWrite,
    /// `fs.read_line(ref fs.File file, ref u8[] buffer)`.
    FsReadLine,
    /// `file.read(&block)`: the next bytes of a file (Chapter 21).
    FsRead,
    /// `value.hash()` of a type whose `Hash` the language gives: a number,
    /// `bool`, a simple enum, or a struct or array of such (Chapter 18).
    Hash,
    /// The raw memory of `std.mem`, which only the standard library calls
    /// (R9, R11). `mem.pad(const u8[] bytes, usize align)`: the bytes to skip
    /// to an address that is a multiple of `align`.
    MemPad,
    /// `mem.pool_number()`: the next number of a pool of a struct.
    MemPoolNumber,
    /// `mem.as_text(bytes)`: bytes the library checked, or copied from a
    /// text, as a `str`. For the standard library only.
    MemAsText,
    /// `mem.text_len(bytes)`: the length of the longest beginning that is
    /// valid UTF-8.
    MemTextLen,
    /// `mem.text_bad(bytes)`: how many bytes at the start, one at least, are
    /// the piece that `Text.set_lossy` replaces.
    MemTextBad,
    /// `mem.next_rune(text, &at)`: the letter that starts at the byte `at` of
    /// a text, trusted to be there and whole; `at` goes to the next one.
    MemNextRune,
    /// `mem.put_rune(bytes, letter)`: the letter in UTF-8 at the start of the
    /// bytes, trusted to have room for it.
    MemPutRune,
    /// The bytes of one block over the beginning of another, with one check
    /// of the lengths.
    MemCopy,
    /// `mem.find(text, what)` and `mem.find_last(text, what)`: the position of
    /// the first or the last `what`, or one past any text when there is none.
    MemFind,
    MemFindLast,
    /// `Tasks[id]`: the place of a handle, from the uses of the places of the
    /// pool and the handle; a handle of a value that left is a trap `handle`
    /// (Chapter 24).
    PoolPlace,
    /// The same for a handle known to be good (`bounds`).
    PoolHeld,
    /// `rune.from(n)`: the letter of a number, or `none`.
    RuneFrom,
    /// `r.len()`: how many bytes a letter takes in UTF-8.
    RuneLen,
    /// `mem.renew(const ref dyn Allocator alloc, T[] block, usize count)`: a
    /// block of `count` elements from `alloc` that keeps the elements of
    /// `block` (taken with `allocate` when it is empty, `grow` otherwise), with
    /// the new elements zero when they own resources; `T[]!mem.Error`.
    MemRenew,
    /// `mem.discard(const ref dyn Allocator alloc, T[] block)`: the block
    /// given back with `free`.
    MemDiscard,
    /// `mem.drop_each(T[] elements)`: each element that owns a resource
    /// gives it back and is left zero, so it is never given back twice;
    /// elements of other types are not touched (R11).
    MemDropEach,
    /// `mem.slide_down(T[] elements)`: the elements from the second on move
    /// one place down, and the last place is zero; `mem.slide_up` moves
    /// them one place up and zeroes the first. The place left behind is
    /// taken first, so nothing is dropped or copied twice (`List.remove`
    /// and `insert`).
    MemSlideDown,
    MemSlideUp,
    /// `mem.clear_each(T[] elements)`: each element that owns a resource
    /// gives it back, and every place is zero (`List<T, N>.clear`).
    MemClearEach,
    /// `mem.system_alloc(usize size, usize align)`, `mem.system_grow(u8[]
    /// block, usize size, usize align)` and `mem.system_free(u8[] block)`:
    /// `malloc`, `realloc` and `free`, `none` on failure.
    SysAlloc,
    SysGrow,
    SysFree,
    /// `mem.program_file()`: the path of the file of the program, as a
    /// `str!fs.Error` (`src/rt/grz_exe.c`).
    ProgramFile,
    /// `mem.at_address(address)`: a reference to what is at a number
    /// (`hardware.at`, Chapter 29).
    MemAt,
    /// The address of a place, or of the first element of a slice, that a
    /// pointer is made of (`Ptr.to`, Chapter 30). `true` when what has it may
    /// change the place.
    MemAddress(bool),
    /// The pointer to a function that C calls, of an exported one.
    Exported(usize),
    /// `mem.text_there(address)`: the bytes from an address to the first
    /// zero, as a `u8[]`, for the text of C.
    MemTextThere,
    /// `mem.pointer_read(address)`: a copy of the value there, and
    /// `mem.pointer_write(address, value)`.
    MemPointerRead,
    MemPointerWrite,
    /// A pointer, or one that may be missing, as a pointer that only reads.
    MemPointerAs,
    /// `v.sum()` of a `Vector`: the lanes added by halves (Chapter 30).
    LanesSum(ArithMode),
    /// `a.mul_add(b, c)` of an `f32`, an `f64` or a `Vector` of them: `a * b
    /// + c` with one rounding.
    MulAdd,
    /// `mem.dot_i8(a, b)` and `mem.dot_i16(a, b)`: the sum of the products of
    /// two slices, trusted to have the same length, as an `i64`.
    MemDot(IntTy),
    /// `mem.short_of(x)`: the `F16` or the `Bf16` nearest to an `f32`, by the
    /// type of the result, and `mem.short_value(x)`, the way back.
    ShortOf,
    ShortValue,
    /// `mem.packed_get(bytes, i)` and `mem.packed_set(&bytes, i, value)`: a
    /// value of a type with a range in the bits of some bytes, at a position
    /// trusted to be there (`Packed<T, N>`). The second has how many bits.
    PackedGet,
    PackedSet(u32),
    /// A function of the runtime of tasks, for the library alone.
    Task(TaskFn),
}

/// What the library of tasks asks the runtime (Chapters 25 and 26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskFn {
    /// `mem.task_group()`: a new group.
    Group,
    /// `mem.task_group_in(alloc)`: a group with its stacks in the memory of
    /// an allocator.
    GroupIn,
    /// `mem.task_supervised()`: a group in which a trap ends only its task.
    Supervised,
    /// `mem.task_failed(group, &held)`: waits for the next task that a trap
    /// ended, and leaves `none` when every task is over.
    Failed,
    /// `mem.task_start(group, work, priority)`: a task that owns `work`. With
    /// a fourth argument, the size declared for its stack.
    Start,
    Stop,
    Join,
    Stopping,
    Yield,
    /// `mem.task_sleep(from, ns)`: waits until `ns` after `from`.
    Sleep,
    Now,
    /// `mem.task_tick(last, ns)`: the last tick that has passed.
    Tick,
    /// `mem.chan_open(state, data, sends)`: one more end of the channel.
    Open,
    /// `mem.chan_leave(state, sends)`: one end less.
    Leave,
    /// `mem.chan_send(state, &held, waits)`: moves the value of a `T?` to the
    /// channel and leaves `none`. Whether it was sent.
    Send,
    /// `mem.chan_receive(state, &held, waits)`: moves a value from the
    /// channel to a `T?` that is `none`.
    Receive,
    /// A `select`: three values for each case, and whether there is a
    /// `default`. A case is `(state, &held, false)` of a `receive`, `(state,
    /// &value, true)` of a `send`, `(from, ns, _)` of a time, `(group, &held, _)` of a `failed`, or a `bool` for
    /// `task.stopped()`. It gives `2 * k` when case `k` happened, one more
    /// when it is a `send` and the channel is over, and `2 * n` for the
    /// `default`.
    Select,
    /// A value that a `select` sent: its place is left empty.
    Sent,
    /// `mem.lock_take(state)`: waits for a `Mutex`.
    Take,
    /// `mem.lock_both(state, state)`: waits for two, in the order they are in
    /// memory; trap `contract` when they are one.
    TakeBoth,
    /// `mem.lock_free(state)`: gives it to who waits, if someone does.
    Free,
    /// `mem.atomic_get(value)` and the others: the first argument is the
    /// place, by reference.
    Atomic(AtomicOp),
    /// `mem.task_interrupt(group, handler, number)`: the group owns the
    /// handler, which runs at each interrupt with that number (Chapter 30).
    Interrupt,
    /// `mem.critical_enter()`: turns the interrupts off, and gives how they
    /// were for `mem.critical_leave`.
    Enter,
    Exit,
    /// `mem.watch(step)` and `mem.watch_feed()`: the watchdog of the Uno,
    /// which only some instructions change.
    Watch,
    Feed,
    /// `mem.trap_end()`: the end of the program after a trap.
    TrapEnd,
    /// `mem.hardware_fence()`: what the program wrote is in the memory before
    /// it, and what the hardware wrote is read after it.
    Fence,
    /// `mem.dma_reaches(bytes)`, `mem.dma_link(from, to)` and
    /// `mem.dma_count()`: the lists that the DMA of the ESP32-S3 reads.
    DmaReaches,
    DmaLink,
    DmaCount,
}

/// One operation on the value of an `Atomic` (Chapter 26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomicOp {
    Get,
    Set,
    Swap,
    /// Writes only over the value expected. Whether it wrote.
    Compare,
    /// Gives the value before; trap `overflow` when the new one does not fit.
    Add,
    Sub,
    /// `Reg.read` and `Reg.write`: one access to the register that the
    /// compiler of C neither drops nor moves (Chapter 29).
    Read,
    Write,
}

impl TaskFn {
    pub fn from_name(name: &str) -> Option<TaskFn> {
        Some(match name {
            "task_group" => TaskFn::Group,
            "task_group_in" => TaskFn::GroupIn,
            "task_supervised" => TaskFn::Supervised,
            "task_failed" => TaskFn::Failed,
            "task_start" => TaskFn::Start,
            "task_interrupt" => TaskFn::Interrupt,
            "critical_enter" => TaskFn::Enter,
            "critical_leave" => TaskFn::Exit,
            "watch" => TaskFn::Watch,
            "watch_feed" => TaskFn::Feed,
            "trap_end" => TaskFn::TrapEnd,
            "hardware_fence" => TaskFn::Fence,
            "dma_reaches" => TaskFn::DmaReaches,
            "dma_link" => TaskFn::DmaLink,
            "dma_count" => TaskFn::DmaCount,
            "task_stop" => TaskFn::Stop,
            "task_join" => TaskFn::Join,
            "task_stopping" => TaskFn::Stopping,
            "task_yield" => TaskFn::Yield,
            "task_sleep" => TaskFn::Sleep,
            "task_now" => TaskFn::Now,
            "task_tick" => TaskFn::Tick,
            "chan_open" => TaskFn::Open,
            "chan_leave" => TaskFn::Leave,
            "chan_send" => TaskFn::Send,
            "chan_receive" => TaskFn::Receive,
            "lock_take" => TaskFn::Take,
            "lock_both" => TaskFn::TakeBoth,
            "lock_free" => TaskFn::Free,
            "atomic_get" => TaskFn::Atomic(AtomicOp::Get),
            "atomic_set" => TaskFn::Atomic(AtomicOp::Set),
            "atomic_swap" => TaskFn::Atomic(AtomicOp::Swap),
            "atomic_compare" => TaskFn::Atomic(AtomicOp::Compare),
            "atomic_add" => TaskFn::Atomic(AtomicOp::Add),
            "atomic_sub" => TaskFn::Atomic(AtomicOp::Sub),
            "register_read" => TaskFn::Atomic(AtomicOp::Read),
            "register_write" => TaskFn::Atomic(AtomicOp::Write),
            _ => return None,
        })
    }
}

/// The bit methods every integer type has (Chapter 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BitOp {
    Bit,
    WithBit,
    Field,
    WithField,
    Rotl,
    Rotr,
    TrailingZeros,
    LeadingZeros,
    CountOnes,
    /// `x.to_be()` and `u32.from_be(x)`, which are one exchange of bytes, and
    /// `x.to_le()` and `u32.from_le(x)`, which are none (Chapter 30).
    ToBe,
    ToLe,
}

impl BitOp {
    pub fn from_name(name: &str) -> Option<BitOp> {
        Some(match name {
            "bit" => BitOp::Bit,
            "with_bit" => BitOp::WithBit,
            "field" => BitOp::Field,
            "with_field" => BitOp::WithField,
            "rotl" => BitOp::Rotl,
            "rotr" => BitOp::Rotr,
            "trailing_zeros" => BitOp::TrailingZeros,
            "leading_zeros" => BitOp::LeadingZeros,
            "count_ones" => BitOp::CountOnes,
            "to_be" => BitOp::ToBe,
            "to_le" => BitOp::ToLe,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            BitOp::Bit => "bit",
            BitOp::WithBit => "with_bit",
            BitOp::Field => "field",
            BitOp::WithField => "with_field",
            BitOp::Rotl => "rotl",
            BitOp::Rotr => "rotr",
            BitOp::TrailingZeros => "trailing_zeros",
            BitOp::LeadingZeros => "leading_zeros",
            BitOp::CountOnes => "count_ones",
            BitOp::ToBe => "to_be",
            BitOp::ToLe => "to_le",
        }
    }

    /// The parameters, as the book writes them.
    pub fn params(self) -> &'static str {
        match self {
            BitOp::Bit => "(position)",
            BitOp::WithBit => "(position, on)",
            BitOp::Field => "(start, width)",
            BitOp::WithField => "(start, width, value)",
            BitOp::Rotl | BitOp::Rotr => "(count)",
            BitOp::TrailingZeros
            | BitOp::LeadingZeros
            | BitOp::CountOnes
            | BitOp::ToBe
            | BitOp::ToLe => "()",
        }
    }

    pub fn arity(self) -> usize {
        match self {
            BitOp::Bit | BitOp::Rotl | BitOp::Rotr => 1,
            BitOp::WithBit | BitOp::Field => 2,
            BitOp::WithField => 3,
            BitOp::TrailingZeros
            | BitOp::LeadingZeros
            | BitOp::CountOnes
            | BitOp::ToBe
            | BitOp::ToLe => 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TStmt {
    Let(LocalId, TExpr, Span),
    /// `place = value` or `place op= value`.
    Assign(TExpr, Option<(BinOp, ArithMode)>, TExpr, Span),
    Expr(TExpr, Span),
    /// `_ = e;`
    Discard(TExpr, Span),
    If(TExpr, Vec<TStmt>, Vec<TStmt>, Span),
    While(TExpr, Vec<TStmt>, Span),
    For {
        var: LocalId,
        ty: IntTy,
        rev: bool,
        start: TExpr,
        end: TExpr,
        step: u64,
        body: Vec<TStmt>,
        span: Span,
    },
    /// `for (var in iter)`: `iter` is an array or a slice. `holes` is the
    /// variable with a bit for each element the walk goes over.
    ForEach {
        var: LocalId,
        iter: TExpr,
        holes: Option<LocalId>,
        body: Vec<TStmt>,
        span: Span,
    },
    /// The variables with no name of the closures of a block (`Stored`).
    Hold(Vec<LocalId>, Span),
    Break(Span),
    Continue(Span),
    Return(Option<TExpr>, Span),
    /// `defer stmt`: registered in the enclosing block, run at each of its
    /// ways out, the last registered first (research.md R11).
    Defer(Box<TStmt>, Span),
    Block(Vec<TStmt>, Span),
    /// `switch`: the first case whose pattern matches runs. `moved` when the
    /// value is moved into the `switch`, because a case keeps a resource.
    Switch {
        scrutinee: TExpr,
        cases: Vec<TCase>,
        moved: bool,
        span: Span,
    },
}

#[derive(Debug, Clone)]
pub struct TFn {
    pub id: usize,
    pub locals: Vec<Local>,
    pub params: Vec<LocalId>,
    pub body: Vec<TStmt>,
    /// The `where` conditions joined with `&&`, over the parameters
    /// (Chapter 12).
    pub contract: Option<TExpr>,
    /// What the library says holds when the function returns without an
    /// error (`@after`): tested once at each such return, and a fact for
    /// who called it.
    pub after: Option<TExpr>,
    /// The types this function turns into a `dyn` of an interface: each
    /// pair has a table of functions in the program.
    pub dyn_uses: Vec<(Ty, usize)>,
    /// The closures it turns into a `fn`: each has a function that takes the
    /// address of what it captured.
    pub fn_uses: Vec<Ty>,
    /// The types whose `hash` the language gives that this function asks.
    pub hashed: Vec<Ty>,
}

impl TFn {
    /// A function with no parameters that gives an expression outside the
    /// functions. `held` are the variables that wait for a value in it.
    pub fn giving(e: TExpr, locals: Vec<Local>, held: Vec<LocalId>) -> TFn {
        let span = e.span;
        let mut body = Vec::new();
        if !held.is_empty() {
            body.push(TStmt::Hold(held, span));
        }
        body.push(TStmt::Return(Some(e), span));
        TFn {
            id: usize::MAX,
            locals,
            params: Vec::new(),
            body,
            contract: None,
            after: None,
            dyn_uses: Vec::new(),
            fn_uses: Vec::new(),
            hashed: Vec::new(),
        }
    }
}

/// Whether no reference to this place may exist: a field of bits has no
/// address, and a field of a `@packed` struct may have one that its type
/// does not accept (Chapter 30). The same in every target.
pub fn no_address(sigs: &Sigs, place: &TExpr) -> bool {
    let mut at = place;
    loop {
        match &at.kind {
            TExprKind::Field(b, i) => {
                if let Ty::Struct(s) = &b.ty {
                    let info = &sigs.structs[s.0];
                    if info.fields[*i].bits.is_some() {
                        return true;
                    }
                    if info.form.packed && !sigs.anywhere(&place.ty) {
                        return true;
                    }
                }
                at = b;
            }
            TExprKind::Index {
                base, len: Some(_), ..
            } => at = base,
            _ => return false,
        }
    }
}

/// An expression and every one inside it, each before its parts.
pub fn each_part(e: &TExpr, out: &mut dyn FnMut(&TExpr)) {
    out(e);
    match &e.kind {
        TExprKind::Call(_, a)
        | TExprKind::CallSwap(_, a)
        | TExprKind::Builtin(_, a)
        | TExprKind::InitArray(a) => a.iter().for_each(|x| each_part(x, out)),
        TExprKind::BitMethod(_, r, a)
        | TExprKind::DynCall(_, _, r, a)
        | TExprKind::CallFn(r, a) => {
            each_part(r, out);
            a.iter().for_each(|x| each_part(x, out));
        }
        TExprKind::FormatInto(t, p, f) => {
            each_part(t, out);
            each_part(p, out);
            each_part(f, out);
        }
        TExprKind::Field(b, _)
        | TExprKind::Len(b)
        | TExprKind::Borrow(b)
        | TExprKind::Deref(b)
        | TExprKind::Take(b)
        | TExprKind::ToDyn(b)
        | TExprKind::ToFn(b)
        | TExprKind::Keep(b)
        | TExprKind::Stored(_, b)
        | TExprKind::Unary(_, b, _)
        | TExprKind::Widen(b)
        | TExprKind::Shared(_, b)
        | TExprKind::ParseNum(b, _)
        | TExprKind::ParseRange(_, b, _)
        | TExprKind::Convert(_, b) => each_part(b, out),
        TExprKind::Index { base, idx, .. } => {
            each_part(base, out);
            each_part(idx, out);
        }
        TExprKind::SliceOf { base, range, .. } => {
            each_part(base, out);
            if let Some((l, h)) = range {
                each_part(l, out);
                each_part(h, out);
            }
        }
        TExprKind::Binary(_, a, b, _) | TExprKind::Within(a, b, _) => {
            each_part(a, out);
            each_part(b, out);
        }
        TExprKind::InitStruct(_, f) => f.iter().for_each(|(_, x)| each_part(x, out)),
        TExprKind::Print { parts, .. } => {
            for p in parts {
                if let FmtPart::Value(v, _) = p {
                    each_part(v, out);
                }
            }
        }
        TExprKind::Assert { cond, msg, .. } => {
            each_part(cond, out);
            for p in msg {
                if let FmtPart::Value(v, _) = p {
                    each_part(v, out);
                }
            }
        }
        TExprKind::EnumValue(_, _, a) => a.iter().for_each(|x| each_part(x, out)),
        TExprKind::EnumNumber(b)
        | TExprKind::EnumFrom(_, b)
        | TExprKind::WrapSome(b)
        | TExprKind::WrapOk(b)
        | TExprKind::WrapErr(b)
        | TExprKind::Try(b)
        | TExprKind::Unwrap(b, _)
        | TExprKind::Checked(b)
        | TExprKind::Panic(b)
        | TExprKind::Is(b, _) => each_part(b, out),
        TExprKind::TryElse(a, b) => {
            each_part(a, out);
            each_part(b, out);
        }
        TExprKind::TryElseBlock(a, body) => {
            each_part(a, out);
            each_expr(body, out);
        }
        TExprKind::OrElse(a, b) => {
            each_part(a, out);
            each_part(b, out);
        }
        TExprKind::OrElseBlock(a, body) => {
            each_part(a, out);
            each_expr(body, out);
        }
        _ => {}
    }
}

/// Every variable an expression names.
pub fn named_in(e: &TExpr, f: &mut dyn FnMut(LocalId)) {
    match &e.kind {
        TExprKind::Local(id) | TExprKind::Move(id) => f(*id),
        TExprKind::Field(b, _)
        | TExprKind::Widen(b)
        | TExprKind::Borrow(b)
        | TExprKind::ToDyn(b) => named_in(b, f),
        TExprKind::Index { base, .. } | TExprKind::SliceOf { base, .. } => named_in(base, f),
        _ => {}
    }
}

/// Every expression of a list of statements, each one before its parts.
pub fn each_expr(stmts: &[TStmt], out: &mut dyn FnMut(&TExpr)) {
    let expr = each_part;
    for s in stmts {
        match s {
            TStmt::Let(_, e, _) | TStmt::Expr(e, _) | TStmt::Discard(e, _) => expr(e, out),
            TStmt::Assign(p, _, v, _) => {
                expr(p, out);
                expr(v, out);
            }
            TStmt::If(c, t, e, _) => {
                expr(c, out);
                each_expr(t, out);
                each_expr(e, out);
            }
            TStmt::While(c, b, _) => {
                expr(c, out);
                each_expr(b, out);
            }
            TStmt::For {
                start, end, body, ..
            } => {
                expr(start, out);
                expr(end, out);
                each_expr(body, out);
            }
            TStmt::ForEach { iter, body, .. } => {
                expr(iter, out);
                each_expr(body, out);
            }
            TStmt::Return(Some(e), _) => expr(e, out),
            TStmt::Defer(s, _) => each_expr(std::slice::from_ref(s), out),
            TStmt::Block(b, _) => each_expr(b, out),
            TStmt::Switch {
                scrutinee, cases, ..
            } => {
                expr(scrutinee, out);
                for c in cases {
                    each_expr(&c.body, out);
                }
            }
            _ => {}
        }
    }
}
