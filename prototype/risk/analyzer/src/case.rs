//! Reads a case description (specs/008-risk-prototype/contracts/case-format.md).

use std::collections::HashMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callee {
    Direct(usize),
    FnType(usize),
    Interface(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub frame_bytes: u64,
    pub changes: Vec<usize>,
    pub pure: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnType {
    pub name: String,
    pub pure: bool,
    /// Values of this type can come from outside the program (C callbacks).
    pub open: bool,
    pub values: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    pub name: String,
    pub implementations: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub name: String,
    pub entry: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StackAnswer {
    Bytes(u64),
    Cannot(CannotReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CannotReason {
    Recursion,
    Unresolved,
}

impl fmt::Display for StackAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StackAnswer::Bytes(n) => write!(f, "{n}"),
            StackAnswer::Cannot(CannotReason::Recursion) => write!(f, "cannot recursion"),
            StackAnswer::Cannot(CannotReason::Unresolved) => write!(f, "cannot unresolved"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expectation {
    Pools { function: usize, pools: Vec<usize> },
    Stack { task: usize, answer: StackAnswer },
    BrokenPure { function: usize },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Program {
    pub pools: Vec<String>,
    pub fn_types: Vec<FnType>,
    pub interfaces: Vec<Interface>,
    pub functions: Vec<Function>,
    pub calls: Vec<(usize, Callee)>,
    pub tasks: Vec<Task>,
    pub expectations: Vec<Expectation>,
    /// `generate <n>`: a program of `n` functions built for the scaling test.
    pub generate: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for CaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

#[derive(Default)]
struct Names {
    pools: HashMap<String, usize>,
    fn_types: HashMap<String, usize>,
    interfaces: HashMap<String, usize>,
    functions: HashMap<String, usize>,
    tasks: HashMap<String, usize>,
}

fn find(map: &HashMap<String, usize>, what: &str, name: &str) -> Result<usize, String> {
    map.get(name)
        .copied()
        .ok_or_else(|| format!("{what} `{name}` is not declared"))
}

fn declare(
    map: &mut HashMap<String, usize>,
    what: &str,
    name: &str,
    index: usize,
) -> Result<(), String> {
    if map.insert(name.to_string(), index).is_some() {
        return Err(format!("{what} `{name}` is declared twice"));
    }
    Ok(())
}

/// Parses a whole case; the first error names its line.
pub fn parse(text: &str) -> Result<Program, CaseError> {
    let mut program = Program::default();
    let mut names = Names::default();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        parse_line(&words, &mut program, &mut names).map_err(|message| CaseError {
            line: index + 1,
            message,
        })?;
    }
    Ok(program)
}

fn parse_line(words: &[&str], program: &mut Program, names: &mut Names) -> Result<(), String> {
    match words {
        ["pool", name] => {
            declare(&mut names.pools, "pool", name, program.pools.len())?;
            program.pools.push(name.to_string());
        }
        ["fntype", name, flags @ ..] => {
            declare(&mut names.fn_types, "fn type", name, program.fn_types.len())?;
            program.fn_types.push(FnType {
                name: name.to_string(),
                pure: flags.contains(&"pure"),
                open: flags.contains(&"open"),
                values: Vec::new(),
            });
        }
        ["iface", name] => {
            declare(
                &mut names.interfaces,
                "interface method",
                name,
                program.interfaces.len(),
            )?;
            program.interfaces.push(Interface {
                name: name.to_string(),
                implementations: Vec::new(),
            });
        }
        ["fn", name, "frame", bytes, rest @ ..] => {
            parse_function(name, bytes, rest, program, names)?
        }
        ["call", caller, "via", target] => {
            let caller = find(&names.functions, "function", caller)?;
            let callee = if let Some(&t) = names.fn_types.get(*target) {
                Callee::FnType(t)
            } else {
                Callee::Interface(find(
                    &names.interfaces,
                    "fn type or interface method",
                    target,
                )?)
            };
            program.calls.push((caller, callee));
        }
        ["call", caller, callee] => {
            let caller = find(&names.functions, "function", caller)?;
            let callee = find(&names.functions, "function", callee)?;
            program.calls.push((caller, Callee::Direct(callee)));
        }
        ["value", fn_type, function] => {
            let t = find(&names.fn_types, "fn type", fn_type)?;
            let f = find(&names.functions, "function", function)?;
            program.fn_types[t].values.push(f);
        }
        ["impl", method, function] => {
            let m = find(&names.interfaces, "interface method", method)?;
            let f = find(&names.functions, "function", function)?;
            program.interfaces[m].implementations.push(f);
        }
        ["task", name, entry] => {
            let entry = find(&names.functions, "function", entry)?;
            declare(&mut names.tasks, "task", name, program.tasks.len())?;
            program.tasks.push(Task {
                name: name.to_string(),
                entry,
            });
        }
        ["expect", "pools", function, pools @ ..] => {
            let function = find(&names.functions, "function", function)?;
            let mut list = Vec::new();
            if pools != ["-"] {
                for pool in pools {
                    list.push(find(&names.pools, "pool", pool)?);
                }
            }
            list.sort_unstable();
            program.expectations.push(Expectation::Pools {
                function,
                pools: list,
            });
        }
        ["expect", "stack", task, answer @ ..] => {
            let task = find(&names.tasks, "task", task)?;
            let answer =
                match answer {
                    ["cannot", "recursion"] => StackAnswer::Cannot(CannotReason::Recursion),
                    ["cannot", "unresolved"] => StackAnswer::Cannot(CannotReason::Unresolved),
                    [bytes] => StackAnswer::Bytes(
                        bytes
                            .parse()
                            .map_err(|_| format!("`{bytes}` is not a number of bytes"))?,
                    ),
                    _ => return Err(
                        "expected `expect stack <task> <bytes>` or `cannot recursion|unresolved`"
                            .into(),
                    ),
                };
            program
                .expectations
                .push(Expectation::Stack { task, answer });
        }
        ["expect", "broken-pure", function] => {
            let function = find(&names.functions, "function", function)?;
            program
                .expectations
                .push(Expectation::BrokenPure { function });
        }
        ["generate", count] => {
            program.generate = Some(
                count
                    .parse()
                    .map_err(|_| format!("`{count}` is not a number"))?,
            );
        }
        _ => return Err(format!("cannot read `{}`", words.join(" "))),
    }
    Ok(())
}

fn parse_function(
    name: &str,
    bytes: &str,
    rest: &[&str],
    program: &mut Program,
    names: &mut Names,
) -> Result<(), String> {
    let frame_bytes = bytes
        .parse()
        .map_err(|_| format!("`{bytes}` is not a number of bytes"))?;
    let mut changes = Vec::new();
    let mut pure = false;
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match *word {
            "pure" => pure = true,
            "changes" => {
                for pool in words.by_ref() {
                    changes.push(find(&names.pools, "pool", pool)?);
                }
            }
            other => return Err(format!("cannot read `{other}` after the frame size")),
        }
    }
    declare(
        &mut names.functions,
        "function",
        name,
        program.functions.len(),
    )?;
    program.functions.push(Function {
        name: name.to_string(),
        frame_bytes,
        changes,
        pure,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_kind_of_line() {
        let program = parse(
            "pool Nodes\nfntype Visitor pure\niface Shape.area\n\
             fn main frame 64\nfn walk frame 32 changes Nodes\nfn visit frame 16 pure\n\
             call main walk\ncall walk via Visitor\ncall main via Shape.area\n\
             value Visitor visit\nimpl Shape.area walk\ntask worker main\n\
             expect pools main Nodes\nexpect stack worker cannot recursion\n",
        )
        .unwrap();
        assert_eq!(program.functions.len(), 3);
        assert_eq!(program.calls[1], (1, Callee::FnType(0)));
        assert_eq!(program.calls[2], (0, Callee::Interface(0)));
        assert!(program.fn_types[0].pure);
        assert_eq!(program.expectations.len(), 2);
    }

    #[test]
    fn an_unknown_name_names_its_line() {
        let error = parse("pool Nodes\nfn main frame 8 changes Tasks\n").unwrap_err();
        assert_eq!(error.line, 2);
        assert!(error.message.contains("Tasks"));
    }

    #[test]
    fn a_line_it_cannot_read_is_an_error() {
        assert_eq!(parse("fn main\n").unwrap_err().line, 1);
    }
}
