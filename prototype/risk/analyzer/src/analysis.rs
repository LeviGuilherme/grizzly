//! The whole-program analysis: the call graph with indirect calls resolved in
//! a closed world, its cycles condensed (Tarjan), the pools each function
//! changes, the promises of `pure`, and the stack each task may use.

use crate::case::{Callee, CannotReason, Program, StackAnswer};

/// Edges of the call graph, and the calls that cannot be resolved.
///
/// Nodes are the functions first, then one node per fn type and one per
/// interface method, which stand for "any of the candidates". A call through
/// a fn type is one edge to its node, and the node has one edge to each
/// candidate, so the graph grows with the program and not with the product of
/// indirect calls and candidates.
pub struct CallGraph {
    pub edges: Vec<Vec<usize>>,
    /// `unresolved[n]`: node `n` makes a call whose targets are unknown.
    pub unresolved: Vec<Option<String>>,
    pub functions: usize,
}

/// How indirect calls become edges.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resolution {
    /// One node per fn type and interface method (linear).
    TypeNodes,
    /// An edge from each indirect call to each candidate (the plain reading).
    EdgePerCandidate,
}

pub fn call_graph(program: &Program) -> CallGraph {
    call_graph_with(program, Resolution::TypeNodes)
}

pub fn call_graph_with(program: &Program, resolution: Resolution) -> CallGraph {
    let functions = program.functions.len();
    let type_node = |t: usize| functions + t;
    let method_node = |m: usize| functions + program.fn_types.len() + m;
    let count = functions + program.fn_types.len() + program.interfaces.len();
    let mut edges = vec![Vec::new(); count];
    let mut unresolved = vec![None; count];
    for (t, fn_type) in program.fn_types.iter().enumerate() {
        edges[type_node(t)].extend(&fn_type.values);
        if fn_type.open {
            unresolved[type_node(t)] = Some(format!(
                "`{}` can hold functions from outside the program",
                fn_type.name
            ));
        }
    }
    for (m, method) in program.interfaces.iter().enumerate() {
        edges[method_node(m)].extend(&method.implementations);
    }
    for (caller, callee) in &program.calls {
        let (node, candidates) = match callee {
            Callee::Direct(f) => {
                edges[*caller].push(*f);
                continue;
            }
            Callee::FnType(t) => (type_node(*t), &program.fn_types[*t].values),
            Callee::Interface(m) => (method_node(*m), &program.interfaces[*m].implementations),
        };
        match resolution {
            Resolution::TypeNodes => edges[*caller].push(node),
            Resolution::EdgePerCandidate => {
                edges[*caller].extend(candidates);
                if let Some(why) = unresolved[node].clone() {
                    unresolved[*caller] = Some(why);
                }
            }
        }
    }
    for list in &mut edges {
        list.sort_unstable();
        list.dedup();
    }
    CallGraph {
        edges,
        unresolved,
        functions,
    }
}

impl CallGraph {
    fn frame_bytes(&self, program: &Program, node: usize) -> u64 {
        if node < self.functions {
            program.functions[node].frame_bytes
        } else {
            0
        }
    }

    fn changes<'p>(&self, program: &'p Program, node: usize) -> &'p [usize] {
        if node < self.functions {
            &program.functions[node].changes
        } else {
            &[]
        }
    }

    fn name(&self, program: &Program, node: usize) -> String {
        if node < self.functions {
            return program.functions[node].name.clone();
        }
        let t = node - self.functions;
        match program.fn_types.get(t) {
            Some(fn_type) => format!("any `{}`", fn_type.name),
            None => format!(
                "any `{}`",
                program.interfaces[t - program.fn_types.len()].name
            ),
        }
    }
}

/// Strongly connected components in reverse topological order (callees first).
pub struct Components {
    pub of: Vec<usize>,
    pub members: Vec<Vec<usize>>,
    /// The component is a cycle: more than one function, or one that calls itself.
    pub cyclic: Vec<bool>,
}

/// Tarjan's algorithm, iterative so a deep call graph does not overflow the stack.
pub fn components(graph: &CallGraph) -> Components {
    const UNVISITED: usize = usize::MAX;
    let count = graph.edges.len();
    let mut index = vec![UNVISITED; count];
    let mut low = vec![0; count];
    let mut on_stack = vec![false; count];
    let mut stack = Vec::new();
    let mut of = vec![0; count];
    let mut members: Vec<Vec<usize>> = Vec::new();
    let mut next_index = 0;
    for root in 0..count {
        if index[root] != UNVISITED {
            continue;
        }
        let mut work = vec![(root, 0usize)];
        while let Some(&mut (node, ref mut edge)) = work.last_mut() {
            if *edge == 0 && index[node] == UNVISITED {
                index[node] = next_index;
                low[node] = next_index;
                next_index += 1;
                stack.push(node);
                on_stack[node] = true;
            }
            if let Some(&next) = graph.edges[node].get(*edge) {
                *edge += 1;
                if index[next] == UNVISITED {
                    work.push((next, 0));
                } else if on_stack[next] {
                    low[node] = low[node].min(index[next]);
                }
                continue;
            }
            work.pop();
            if let Some(&(parent, _)) = work.last() {
                low[parent] = low[parent].min(low[node]);
            }
            if low[node] == index[node] {
                let mut component = Vec::new();
                loop {
                    let member = stack.pop().expect("Tarjan stack holds the component");
                    on_stack[member] = false;
                    of[member] = members.len();
                    component.push(member);
                    if member == node {
                        break;
                    }
                }
                members.push(component);
            }
        }
    }
    let cyclic = members
        .iter()
        .map(|m| m.len() > 1 || graph.edges[m[0]].contains(&m[0]))
        .collect();
    Components {
        of,
        members,
        cyclic,
    }
}

pub struct Answers {
    /// Sorted pools each function changes, itself or through what it calls.
    pub pools: Vec<Vec<usize>>,
    /// Functions marked `pure`, or stored in a `pure` fn type, that change a pool.
    pub broken_pure: Vec<usize>,
    pub stacks: Vec<(StackAnswer, String)>,
}

pub fn analyze(program: &Program) -> Answers {
    analyze_with(program, Resolution::TypeNodes)
}

pub fn analyze_with(program: &Program, resolution: Resolution) -> Answers {
    let graph = call_graph_with(program, resolution);
    let parts = components(&graph);
    let pools = pool_sets(program, &graph, &parts);
    let broken_pure = broken_pure(program, &pools);
    let stacks = program
        .tasks
        .iter()
        .map(|task| stack_of(program, &graph, &parts, task.entry))
        .collect();
    Answers {
        pools,
        broken_pure,
        stacks,
    }
}

fn pool_sets(program: &Program, graph: &CallGraph, parts: &Components) -> Vec<Vec<usize>> {
    // Components come callees first, so each one sees its callees finished.
    let mut of_component: Vec<Vec<usize>> = vec![Vec::new(); parts.members.len()];
    for (c, members) in parts.members.iter().enumerate() {
        let mut set: Vec<usize> = Vec::new();
        for &f in members {
            set.extend(graph.changes(program, f));
            for &callee in &graph.edges[f] {
                let other = parts.of[callee];
                if other != c {
                    set.extend(&of_component[other]);
                }
            }
        }
        set.sort_unstable();
        set.dedup();
        of_component[c] = set;
    }
    (0..graph.functions)
        .map(|f| of_component[parts.of[f]].clone())
        .collect()
}

fn broken_pure(program: &Program, pools: &[Vec<usize>]) -> Vec<usize> {
    let mut promised: Vec<bool> = program.functions.iter().map(|f| f.pure).collect();
    for fn_type in program.fn_types.iter().filter(|t| t.pure) {
        for &f in &fn_type.values {
            promised[f] = true;
        }
    }
    (0..program.functions.len())
        .filter(|&f| promised[f] && !pools[f].is_empty())
        .collect()
}

fn stack_of(
    program: &Program,
    graph: &CallGraph,
    parts: &Components,
    entry: usize,
) -> (StackAnswer, String) {
    // Everything the entry reaches, in the order components were found.
    let mut reached = vec![false; parts.members.len()];
    let mut work = vec![parts.of[entry]];
    reached[parts.of[entry]] = true;
    while let Some(c) = work.pop() {
        for &f in &parts.members[c] {
            for &callee in &graph.edges[f] {
                let other = parts.of[callee];
                if !reached[other] {
                    reached[other] = true;
                    work.push(other);
                }
            }
        }
    }
    for c in (0..parts.members.len()).filter(|&c| reached[c]) {
        if parts.cyclic[c] {
            let mut names: Vec<String> = parts.members[c]
                .iter()
                .map(|&n| graph.name(program, n))
                .collect();
            names.sort_unstable();
            return (
                StackAnswer::Cannot(CannotReason::Recursion),
                format!("cycle: {}", names.join(", ")),
            );
        }
        for &f in &parts.members[c] {
            if let Some(why) = &graph.unresolved[f] {
                return (
                    StackAnswer::Cannot(CannotReason::Unresolved),
                    format!("{}: {why}", graph.name(program, f)),
                );
            }
        }
    }
    // No cycle: every reached component is one function; deepest path first.
    let mut deepest = vec![0u64; graph.edges.len()];
    for c in (0..parts.members.len()).filter(|&c| reached[c]) {
        let n = parts.members[c][0];
        let below = graph.edges[n]
            .iter()
            .map(|&g| deepest[g])
            .max()
            .unwrap_or(0);
        deepest[n] = graph.frame_bytes(program, n) + below;
    }
    (StackAnswer::Bytes(deepest[entry]), String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::case::parse;

    fn answers(text: &str) -> (Program, Answers) {
        let program = parse(text).unwrap();
        let answers = analyze(&program);
        (program, answers)
    }

    #[test]
    fn pools_flow_up_from_callees() {
        let (_, a) = answers("pool A\npool B\nfn main frame 8\nfn f frame 8 changes A\nfn g frame 8 changes B\ncall main f\ncall f g\n");
        assert_eq!(a.pools, vec![vec![0, 1], vec![0, 1], vec![1]]);
    }

    #[test]
    fn a_cycle_shares_its_pools_and_has_no_stack() {
        let (_, a) = answers("pool A\nfn main frame 8\nfn even frame 8 changes A\nfn odd frame 8\ncall main even\ncall even odd\ncall odd even\ntask t main\n");
        assert_eq!(a.pools[2], vec![0]);
        assert_eq!(a.stacks[0].0, StackAnswer::Cannot(CannotReason::Recursion));
        assert!(a.stacks[0].1.contains("even, odd"));
    }

    #[test]
    fn the_stack_is_the_deepest_path() {
        let (_, a) = answers("fn main frame 10\nfn a frame 100\nfn b frame 5\nfn c frame 7\ncall main a\ncall main b\ncall b c\ntask t main\n");
        assert_eq!(a.stacks[0].0, StackAnswer::Bytes(110));
    }

    #[test]
    fn an_open_fn_type_leaves_the_stack_unresolved() {
        let (_, a) = answers("fntype Cb open\nfn main frame 8\ncall main via Cb\ntask t main\n");
        assert_eq!(a.stacks[0].0, StackAnswer::Cannot(CannotReason::Unresolved));
    }

    #[test]
    fn a_pure_promise_is_checked_through_fn_types() {
        let (_, a) = answers("pool A\nfntype Cmp pure\nfn bad frame 8 changes A\nfn good frame 8\nvalue Cmp bad\nvalue Cmp good\n");
        assert_eq!(a.broken_pure, vec![0]);
    }

    #[test]
    fn both_resolutions_give_the_same_answers() {
        for count in [50, 500, 2000] {
            let program = crate::generate::program(count);
            let by_type = analyze_with(&program, Resolution::TypeNodes);
            let per_candidate = analyze_with(&program, Resolution::EdgePerCandidate);
            assert_eq!(by_type.pools, per_candidate.pools);
            assert_eq!(by_type.stacks, per_candidate.stacks);
        }
    }

    #[test]
    fn a_deep_chain_does_not_overflow() {
        let mut text = String::new();
        for i in 0..200_000 {
            text.push_str(&format!("fn f{i} frame 1\n"));
        }
        for i in 1..200_000 {
            text.push_str(&format!("call f{} f{i}\n", i - 1));
        }
        text.push_str("task t f0\n");
        let (_, a) = answers(&text);
        assert_eq!(a.stacks[0].0, StackAnswer::Bytes(200_000));
    }
}
