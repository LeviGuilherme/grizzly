//! The room for calls inside one another. The first thread of a process has
//! the stack that the system gives, which holds a few of them; a program that
//! needs more is compiled again, from the start, in a thread with a stack of
//! its own (ADR-0069).

use std::cell::Cell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

/// How many expressions may be inside one another in the first thread, and
/// in the other: a call, and what it computes, are inside the one that makes
/// it.
const FEW: usize = 100;
const MOST: usize = 10_000;

/// The stack of the other thread, of which the system gives what is used.
const STACK: usize = 256 << 20;

thread_local! {
    static ROOM: Cell<bool> = const { Cell::new(false) };
}

/// What leaves the work when the first thread has no room for it.
struct Deep;

/// Whether there is room for one more. Leaves the work when only this thread
/// has none.
pub(super) fn fits(inside: usize) -> bool {
    if inside >= FEW && !ROOM.with(Cell::get) {
        resume_unwind(Box::new(Deep));
    }
    inside < MOST
}

/// Does the work in this thread, or gives nothing when it has no room.
pub fn unless_deep<T>(work: impl FnOnce() -> T) -> Option<T> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(done) => Some(done),
        Err(why) if why.is::<Deep>() => None,
        Err(why) => resume_unwind(why),
    }
}

/// Does the work in a thread with room for every call.
pub fn with_room<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let thread = std::thread::Builder::new().stack_size(STACK);
    let whole = thread.spawn(|| {
        ROOM.with(|r| r.set(true));
        work()
    });
    match whole.map(|t| t.join()) {
        Ok(Ok(done)) => Ok(done),
        // It wrote why it stopped.
        Ok(Err(why)) => resume_unwind(why),
        Err(e) => Err(format!("cannot start: {e}")),
    }
}
