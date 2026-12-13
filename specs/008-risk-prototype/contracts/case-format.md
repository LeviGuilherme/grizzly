# Contract: analyzer case format

One case per file, `prototype/risk/analyzer/cases/<name>.case`, plain text, one declaration per line, `#` starts a comment.

```text
pool Nodes
pool Tasks
fntype Visitor
iface Shape.area

fn main frame 64
fn walk frame 32 changes Nodes
fn visit_a frame 16 pure
fn grow frame 48 changes Tasks

call main walk
call walk via Visitor          # a call through a value of fn type Visitor
call main via Shape.area       # a call through an interface method
value Visitor visit_a          # visit_a is taken as a Visitor somewhere
impl Shape.area grow

task worker main

expect pools main Nodes Tasks
expect pools visit_a -
expect stack worker 144
```

Rules:

- Every name is declared before use; a line the reader does not understand is an error that names the file and line.
- `changes` lists the pools a function changes itself; the analyzer adds what it reaches.
- `expect stack <task> cannot <reason>` expects no number, with reason `recursion` or `unresolved`.
- `generate <n>` in place of declarations asks the analyzer to build a program of `n` functions for the scaling test; such a case has no `expect` lines.

Output, per case: one line per expectation, `ok` or `different: expected X, got Y`, and for `cannot` the cycle or call named.
