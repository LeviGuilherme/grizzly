# Global variables

r[global.types]
A variable of a module shall be an `Atomic`, a `Mutex` or a `Channel` (`E0201`). A `const` and a `pool` are declared on their own, and are not variables.
@ 26: etapa-7/fail/f26 etapa-7/pass/p22

r[global.start]
It starts with `{}`, or with `sync.atomic` or `sync.mutex` of a constant (`E0201`).
@ 26: etapa-7/fail/f26 etapa-7/pass/p22

r[global.const]
A `const` shall not hold an `Atomic`, a `Mutex` or a `Channel` (`E0201`).
@ 26: etapa-7/fail/f26

r[global.every-task]
Every task may use it. It may be `pub`, as any other item.
@ 26: etapa-7/pass/p22

r[global.change]
It changes only through its functions: it shall not be assigned (`E0208`), nor passed to a function that may change it (`E0505`), nor moved (`E0503`).
@ 26: etapa-7/fail/f24 etapa-7/fail/f27

r[global.lasts]
It lasts until the program ends, and what it holds does not end then: no `drop` runs. The references put in it shall refer only to what lasts as long as the program (`E0504`).
@ 26: etapa-7/fail/f28
