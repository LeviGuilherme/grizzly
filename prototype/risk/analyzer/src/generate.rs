//! Programs of a given size for the scaling test: a call graph without cycles
//! where each function calls up to three later ones, some through fn types and
//! interface methods, with pools changed here and there.

use crate::case::{Callee, FnType, Function, Interface, Program, Task};

const POOLS: usize = 16;
const FN_TYPES: usize = 8;
const INTERFACES: usize = 8;
const CALLS_PER_FUNCTION: usize = 3;

/// A small deterministic generator, so every run builds the same program.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % bound as u64) as usize
    }
}

pub fn program(count: usize) -> Program {
    let mut rng = Lcg(count as u64);
    let mut program = Program {
        pools: (0..POOLS).map(|p| format!("P{p}")).collect(),
        ..Program::default()
    };
    for f in 0..count {
        let changes = if rng.next(4) == 0 {
            vec![rng.next(POOLS)]
        } else {
            Vec::new()
        };
        program.functions.push(Function {
            name: format!("f{f}"),
            frame_bytes: 16 + rng.next(240) as u64,
            changes,
            pure: false,
        });
    }
    program.fn_types = (0..FN_TYPES)
        .map(|t| FnType {
            name: format!("T{t}"),
            pure: false,
            open: false,
            values: Vec::new(),
        })
        .collect();
    program.interfaces = (0..INTERFACES)
        .map(|m| Interface {
            name: format!("I{m}.run"),
            implementations: Vec::new(),
        })
        .collect();
    // Values and implementations come from the last tenth of the program, and
    // only functions before it call through them, so no cycle appears.
    let tail = count - count / 10;
    for f in tail..count {
        match rng.next(2) {
            0 => program.fn_types[rng.next(FN_TYPES)].values.push(f),
            _ => program.interfaces[rng.next(INTERFACES)]
                .implementations
                .push(f),
        }
    }
    for f in 0..count.saturating_sub(1) {
        for _ in 0..CALLS_PER_FUNCTION {
            let callee = match rng.next(10) {
                0 if f < tail => Callee::FnType(rng.next(FN_TYPES)),
                1 if f < tail => Callee::Interface(rng.next(INTERFACES)),
                _ => Callee::Direct(f + 1 + rng.next(count - f - 1)),
            };
            program.calls.push((f, callee));
        }
    }
    program.tasks.push(Task {
        name: "main".into(),
        entry: 0,
    });
    program
}
