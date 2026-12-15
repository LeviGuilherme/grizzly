# Analyzer: pools and stack

Output of `cargo run --release -- cases/` in `prototype/risk/analyzer` (rustc 1.97.0, Intel(R) Xeon(R) Processor @ 2.30GHz).

```text
cases/01-direct-calls.case: ok
  ok   pools main: expected Nodes Edges, got Nodes Edges
  ok   pools build: expected Nodes Edges, got Nodes Edges
  ok   pools add_node: expected Nodes, got Nodes
  ok   pools count: expected -, got -
cases/02-shared-callee.case: ok
  ok   pools a: expected Tasks Log, got Tasks Log
  ok   pools b: expected Tasks, got Tasks
cases/03-mutual-recursion.case: ok
  ok   pools walk: expected Tree, got Tree
  ok   pools visit: expected Tree, got Tree
  ok   pools main: expected Tree, got Tree
  ok   stack worker: expected cannot recursion, got cannot recursion (cycle: visit, walk)
cases/04-self-recursion.case: ok
  ok   stack t: expected cannot recursion, got cannot recursion (cycle: fact)
  ok   pools fact: expected -, got -
cases/05-fn-values.case: ok
  ok   pools dispatch: expected Jobs Stats, got Jobs Stats
  ok   pools main: expected Jobs Stats, got Jobs Stats
  ok   pools unused_handler: expected -, got -
  ok   stack t: expected 96, got 96
cases/06-fn-value-elsewhere.case: ok
  ok   pools core_run: expected Queue, got Queue
  ok   pools net_register: expected -, got -
  ok   stack t: expected 80, got 80
cases/07-interface-methods.case: ok
  ok   pools total: expected Cache, got Cache
  ok   pools circle_area: expected -, got -
  ok   pools add_shape: expected Shapes, got Shapes
  ok   stack t: expected 96, got 96
cases/08-pure-kept.case: ok
  ok   pools sort: expected Items, got Items
  ok   pools by_size: expected -, got -
cases/09-pure-broken.case: ok
  ok   pools by_size: expected Log, got Log
  ok   broken pure promise of by_size
cases/10-pure-function.case: ok
  ok   broken pure promise of lookup
  ok   pools lookup: expected Cache, got Cache
cases/11-stack-tree.case: ok
  ok   stack t: expected 320, got 320
cases/12-stack-diamond.case: ok
  ok   stack t: expected 158, got 158
cases/13-stack-fn-value-known.case: ok
  ok   stack t: expected 448, got 448
cases/14-stack-fn-value-recursive.case: ok
  ok   stack t: expected cannot recursion, got cannot recursion (cycle: any `Visitor`, visit_children, walk)
cases/15-open-callback.case: ok
  ok   stack t: expected cannot unresolved, got cannot unresolved (any `Callback`: `Callback` can hold functions from outside the program)
  ok   pools main: expected Events, got Events
cases/16-two-tasks.case: ok
  ok   stack sensor_task: expected 96, got 96
  ok   stack monitor_task: expected 64, got 64
  ok   pools sensor: expected Readings, got Readings
  ok   pools monitor: expected Alarms, got Alarms
cases/17-recursion-not-reached.case: ok
  ok   stack t: expected 32, got 32
cases/18-interface-unimplemented.case: ok
  ok   stack t: expected 16, got 16
  ok   pools main: expected A, got A
cases/19-cycle-with-pools.case: ok
  ok   pools d: expected P1 P2 P3, got P1 P2 P3
  ok   pools outside: expected P1 P2 P3, got P1 P2 P3
cases/20-scale-100.case: 100 functions, 297 calls, stack 1647; type nodes 0.03 ms (best of 5), edge per candidate 0.03 ms (best of 5)
cases/21-scale-1000.case: 1000 functions, 2997 calls, stack 3478; type nodes 0.45 ms (best of 5), edge per candidate 0.74 ms (best of 5)
cases/22-scale-10000.case: 10000 functions, 29997 calls, stack 5681; type nodes 8.92 ms (best of 5), edge per candidate 38.01 ms (best of 5)
cases/23-scale-100000.case: 100000 functions, 299997 calls, stack 8708; type nodes 158.94 ms (best of 5), edge per candidate 5240.92 ms (best of 1)
```
