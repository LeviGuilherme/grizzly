//! Throwaway analyzer of the risk prototype (specs/008-risk-prototype).
pub mod analysis;
pub mod case;
pub mod generate;

use case::{Expectation, Program, StackAnswer};

/// The result of checking one expectation of a case.
pub struct Line {
    pub ok: bool,
    pub text: String,
}

fn pool_names(program: &Program, pools: &[usize]) -> String {
    if pools.is_empty() {
        return "-".into();
    }
    pools
        .iter()
        .map(|&p| program.pools[p].as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Runs the analysis on a case and checks each of its expectations.
pub fn check(program: &Program) -> Vec<Line> {
    let answers = analysis::analyze(program);
    let mut lines = Vec::new();
    for expectation in &program.expectations {
        let (ok, text) = match expectation {
            Expectation::Pools { function, pools } => {
                let got = &answers.pools[*function];
                let name = &program.functions[*function].name;
                (
                    got == pools,
                    format!(
                        "pools {name}: expected {}, got {}",
                        pool_names(program, pools),
                        pool_names(program, got)
                    ),
                )
            }
            Expectation::Stack { task, answer } => {
                let (got, why) = &answers.stacks[*task];
                let name = &program.tasks[*task].name;
                let note = if why.is_empty() {
                    String::new()
                } else {
                    format!(" ({why})")
                };
                (
                    got == answer,
                    format!("stack {name}: expected {answer}, got {got}{note}"),
                )
            }
            Expectation::BrokenPure { function } => {
                let name = &program.functions[*function].name;
                (
                    answers.broken_pure.contains(function),
                    format!("broken pure promise of {name}"),
                )
            }
        };
        lines.push(Line { ok, text });
    }
    // A broken promise no case expects is a difference too.
    for &f in &answers.broken_pure {
        let expected = program
            .expectations
            .iter()
            .any(|e| matches!(e, Expectation::BrokenPure { function } if *function == f));
        if !expected {
            lines.push(Line {
                ok: false,
                text: format!(
                    "unexpected broken pure promise of {}",
                    program.functions[f].name
                ),
            });
        }
    }
    lines
}

/// The stack answer of the first task, for the scaling report.
pub fn first_stack(program: &Program, resolution: analysis::Resolution) -> StackAnswer {
    analysis::analyze_with(program, resolution).stacks[0]
        .0
        .clone()
}
