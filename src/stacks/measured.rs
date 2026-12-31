//! The size of each task of a program, for the runtime and for `--stacks`.

use super::{Program, Sizes};
use crate::diag::{Diagnostic, Diags};
use crate::emit::{self, CFile, Stacks, Task};
use std::collections::BTreeMap;

/// Why there are no sizes.
pub enum Stop {
    Errors(Diags),
    Other(String),
}

/// The sizes of the tasks of a program.
pub struct Measured {
    /// The size of each task of the program, or why it has none.
    pub tasks: Vec<Result<u64, String>>,
    pub main: Result<u64, String>,
    pub rooms: Vec<(String, u64)>,
    pub needs: BTreeMap<String, u64>,
}

impl Measured {
    /// Every stack grows, and no size is the one of the program.
    pub fn with_sanitizers(stacks: &Stacks, program: &Program) -> Measured {
        let none = || Err("not calculated with the sanitizers".to_string());
        // Zero is a task with no size: any other number is one that has it.
        let room = |t: &Task| (t.run.clone(), u64::from(t.endless.is_none()));
        let rooms: BTreeMap<String, u64> = stacks.tasks.iter().map(room).collect();
        Measured {
            tasks: stacks.tasks.iter().map(|_| none()).collect(),
            main: none(),
            rooms: rooms.into_iter().collect(),
            needs: program.asking().map(|f| (f.to_string(), 0)).collect(),
        }
    }

    /// The stack of each task, from a program whose C was read. `E0512` for a
    /// declared size that is not enough.
    pub fn of(program: &Program, stacks: &Stacks, release: bool) -> Result<Measured, Stop> {
        let mut sizes = Sizes::new(program);
        let mut out = Measured {
            tasks: Vec::new(),
            main: Ok(0),
            rooms: Vec::new(),
            needs: BTreeMap::new(),
        };
        let mut diags = Diags::default();
        let endless = |f: String| format!("`{f}` calls itself");
        for t in &stacks.tasks {
            let least = sizes.task(&t.run).map_err(endless);
            if stacks.packed {
                let enough = match (&least, &t.endless, t.declared) {
                    (Err(why), ..) if t.packed || t.declared.is_some() => Err(why.clone()),
                    (Ok(n), Some(_), Some(d)) if *n > d => {
                        Err(format!("its first calls need {n} bytes"))
                    }
                    (Ok(n), None, Some(d)) if *n > d => Err(format!("this task needs {n} bytes")),
                    _ => Ok(()),
                };
                if let Err(why) = enough {
                    diags.push(too_small(t, &least, why, release));
                }
            }
            let size = match &t.endless {
                Some(why) => Err(why.clone()),
                None => least,
            };
            if out.rooms.iter().all(|(run, _)| *run != t.run) {
                out.rooms
                    .push((t.run.clone(), *size.as_ref().unwrap_or(&0)));
            }
            out.tasks.push(size.map_err(|why| why.replace('`', "")));
        }
        if !diags.is_empty() {
            return Err(Stop::Errors(diags));
        }
        out.main = sizes.main().map_err(|f| format!("{f} calls itself"));
        out.needs = sizes.needs().map_err(|f| Stop::Other(endless(f)))?;
        Ok(out)
    }

    pub fn file(&self) -> CFile {
        emit::sizes_file(&self.rooms, &self.needs)
    }

    /// The table of `--stacks`.
    pub fn show(&self, stacks: &Stacks) {
        let mut rows: Vec<(&str, String)> = Vec::new();
        let said = |size: &Result<u64, String>| match size {
            Ok(n) => format!("{n} bytes"),
            Err(why) => why.clone(),
        };
        for (t, size) in stacks.tasks.iter().zip(&self.tasks) {
            let row = (t.name.as_str(), said(size));
            if !rows.contains(&row) {
                rows.push(row);
            }
        }
        rows.push(("main", said(&self.main)));
        let wide = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
        outln!("{:wide$}    stack", "task");
        for (name, size) in rows {
            outln!("{name:wide$}    {size}");
        }
    }
}

/// `E0512`: a declared size that the task passes, or a stack that turned out
/// to have no size.
fn too_small(t: &Task, least: &Result<u64, String>, why: String, release: bool) -> Diagnostic {
    let (Some(declared), Ok(n)) = (t.declared, least) else {
        let what = "the stack this task needs cannot be calculated";
        return Diagnostic::new("E0512", t.at, what).label(why);
    };
    let what = format!("this task may need {n} bytes of stack, and {declared} are declared");
    let d = Diagnostic::new("E0512", t.at, what).label(why);
    let d = match release {
        true => d,
        false => d.note("the sizes are the ones of this build, and `--release` has smaller ones"),
    };
    d.help(format!(
        "declare {n} or more, or put less in the variables of the functions it calls"
    ))
}
