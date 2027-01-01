# Pools and resources

## Pools

{{grammar pool_decl}}

r[pool.declare]
`pool Tasks : Task[16];` in a module declares the pool `Tasks`, the type `Tasks.Id` of its handles and the enum `Tasks.Error`. It is empty at the start of the program. It is not declared in a function (`E0002`), and its name is one of the module (`E0102`).
@ 24: etapa-6/pass/p52 etapa-6/pass/p53 etapa-6/fail/f190 etapa-6/fail/f191 etapa-6/fail/f195

r[pool.visible]
A pool is seen by other modules when it is `pub`, as a type is.
@ 24: etapa-6/pass/p55 etapa-6/pass/p64

r[pool.capacity]
The capacity is a constant from 1 to 65536 (`E0201`), and is written (`E0002`).
@ 24: etapa-6/pass/p68 etapa-6/fail/f192 etapa-6/fail/f193 etapa-6/fail/f194

r[pool.grows]
`pool Nodes : Node[] in mem.heap;` has no fixed capacity and takes its memory from the allocator. A pool has either a capacity or an allocator (`E0002`), and that of a pool of a module is a constant.
@ 24: etapa-6/pass/p61 etapa-8/pass/p68 etapa-6/fail/f208 etapa-6/fail/f209 etapa-6/fail/f210

r[pool.not-a-value]
A pool is not a value: it is not copied, assigned, passed nor used as a type (`E0201`).
@ 24: etapa-6/fail/f175 etapa-6/fail/f176 etapa-6/fail/f217 etapa-6/fail/f218

r[pool.operations]
`add` stores a value and returns its handle, or an error when there is no room. `remove` takes the value out and returns it, or `none`. `has`, `find`, `edit`, `ids`, `len`, `cap` and `clear` are as in Chapter 24.
@ 24: etapa-6/pass/p53 etapa-6/pass/p61

r[pool.element]
`Tasks[id]` is the place of the value of a handle. It may be read, changed and lent. A handle whose value left the pool traps with `handle`, and never reaches another value.
@ 24: etapa-6/pass/p53 etapa-6/trap/t17 etapa-6/trap/t18 etapa-6/trap/t19 etapa-6/trap/t20 etapa-6/trap/t21

r[pool.check]
Where the compiler proves that the handle is good, it tests nothing. What the program does is the same.
@ 24: etapa-6/pass/p57 etapa-6/pass/p58

r[pool.stays]
A handle stays good when the pool grows.
@ 24: etapa-6/pass/p61 etapa-6/trap/t20

## Handles

r[handle.copy]
A handle is a small value that is copied, compared with `==` and not a reference: it does not put the pool in use.
@ 24: etapa-6/pass/p52 etapa-6/pass/p53

r[handle.own]
A handle is of its pool. That of another pool (`E0205`) or a number (`E0205`) does not take its place, and it has no arithmetic (`E0201`).
@ 24: etapa-6/fail/f169 etapa-6/fail/f170 etapa-6/fail/f173 etapa-6/fail/f174 etapa-6/fail/f215

r[handle.zero]
A handle comes only from `add` and has no zero value (`E0212`). An optional of a handle has the size of a handle.
@ 24: etapa-6/pass/p66 etapa-6/fail/f171 etapa-6/fail/f172

## Pools and references

r[pool.in-use]
A pool is as one variable for the rules of references: while a reference to a value of it is in use, the pool shall not be changed (`E0501`), also by a function that is called, by `drop` or by what computes a position.
@ 24: etapa-6/pass/p56 etapa-6/fail/f180 etapa-6/fail/f181 etapa-6/fail/f182 etapa-6/fail/f183 etapa-6/fail/f185 etapa-6/fail/f213 etapa-6/fail/f220

r[pool.ids]
A `for` over `ids()` lets the values change, and shall not add or remove any (`E0501`), also through a function that it calls.
@ 24: etapa-6/pass/p56 etapa-6/fail/f177 etapa-6/fail/f178 etapa-6/fail/f179 etapa-6/fail/f214

r[pool.known]
The compiler knows which pools each function changes, and whether it adds or removes values or changes only those that are there.
@ 24: etapa-6/pass/p56 etapa-6/pass/p60 etapa-6/fail/f179 etapa-6/fail/f180

r[pool.unknown]
A call by a value of a type `fn` or by a `dyn` is taken to change every pool.
@ 24: etapa-6/fail/f184 etapa-6/fail/f203 etapa-6/fail/f204

r[pool.promise]
`@pure` before a field or a function of an interface promises that no pool is changed, and `@changes(A, B)` that only these are. What is stored in the field (`E0205`) and the function of the type (`E0704`) shall keep the promise. They are written only on a field whose type is a function or on a function of an interface, and name pools (`E0217`).
@ 24: etapa-6/pass/p59 etapa-6/fail/f197 etapa-6/fail/f198 etapa-6/fail/f199 etapa-6/fail/f200 etapa-6/fail/f201 etapa-6/fail/f202 etapa-6/fail/f205 etapa-6/fail/f206 etapa-6/fail/f207

r[pool.stored]
A value in a pool shall not refer to what ends before the program (`E0504`), and a reference to a value of a pool is not stored where the caller sees it (`E0508`).
@ 24: etapa-6/fail/f186 etapa-6/fail/f187 etapa-6/fail/f188 etapa-6/fail/f189

## A pool in a struct

r[pool.field]
A pool may be a member of a struct without parameters (`E0201`). Each value has its own, which begins empty and ends with the value, and the allocator may be a field of the struct.
@ 24: etapa-6/pass/p62 etapa-6/pass/p63 etapa-6/fail/f211 etapa-6/fail/f219

r[pool.field.handle]
Its handle carries which pool it came from. In the pool of another value it traps with `handle`.
@ 24: etapa-6/pass/p62 etapa-6/trap/t19 etapa-6/trap/t21

r[pool.field.move]
Such a struct is moved, and not copied (`E0503`). By a `const ref`, its pool is not changed (`E0505`).
@ 24: etapa-6/pass/p62 etapa-6/fail/f212 etapa-6/fail/f216 etapa-6/fail/f221

## When a value ends

r[drop.declare]
A type that declares `Drop` has the function `void drop(ref Self value)`, in the type itself, with no condition and no other form (`E0704`). Its values are resources: moved, and not copied (`E0503`).
@ 24: etapa-6/pass/p47 etapa-6/fail/f132 etapa-6/fail/f136 etapa-6/fail/f137 etapa-6/fail/f138 etapa-6/fail/f139

r[drop.call]
`drop` is called by the compiler only. Calling it or using it as a value is `E0704`.
@ 24: etapa-6/fail/f134 etapa-6/fail/f135

r[drop.when]
The `drop` of a value runs once, when the value ends: at the end of the block of its variable, on every way out of it, when its place takes another value, when it is taken out of a collection and given to nobody, and when what holds it ends.
@ 24: etapa-6/pass/p47 etapa-6/pass/p48 etapa-6/pass/p50 etapa-6/pass/p67 etapa-5/pass/p26

r[drop.order]
The variables of a block end in the reverse order of their declarations, together with its `defer`. The `drop` of a struct runs before those of its fields, which go from the last to the first, and the elements of an array or of a collection go from the first to the last.
@ 24: etapa-6/pass/p47 etapa-6/pass/p48

r[drop.unnamed]
A resource with no name ends with the block in which it was made, after the variables.
@ 24: etapa-6/pass/p28 etapa-6/fail/f120

r[drop.pools]
The values in the pools of the modules end when `main` returns.
@ 24: etapa-6/pass/p54

r[drop.field]
A field is not moved out of a value with `Drop` (`E0503`).
@ 24: etapa-6/fail/f133

r[drop.reads]
What a value with `Drop` refers to is in use until the value ends (`E0501`, `E0504`).
@ 24: etapa-6/pass/p50 etapa-6/fail/f140 etapa-6/fail/f146

r[drop.defer]
What a `defer` reads is in use until it runs.
@ 12, 24: etapa-6/fail/f142 etapa-6/fail/f143

r[drop.trap]
A trap runs no `drop` and no `defer`, except in a [supervised group](supervised.md).
@ 24: etapa-6/trap/t16 etapa-3/trap/t02

r[drop.empty]
`take` of a resource leaves an empty place. An empty place has no `drop`, takes a value with `=`, and traps with `empty` when it is used in another way. The places of an array of resources made with `{}` are empty.
@ 24: etapa-6/pass/p49 etapa-6/trap/t14 etapa-6/trap/t15 etapa-6/fail/f144 etapa-6/fail/f145

## Values that are not forgotten

r[linear.declare]
A type that declares `Linear` has values that shall be consumed, that is, given to a function that takes the value. It does not declare `Drop` too (`E0704`).
@ 24: etapa-6/pass/p51 etapa-6/fail/f141

r[linear.every-path]
Each way out of the block that has the value shall consume it: its end, `return`, `break`, `continue` and a `try` that leaves (`E0510`). It is consumed once (`E0503`).
@ 24: etapa-6/pass/p51 etapa-6/fail/f147 etapa-6/fail/f148 etapa-6/fail/f149 etapa-6/fail/f150 etapa-6/fail/f151 etapa-6/fail/f156 etapa-6/fail/f166

r[linear.lost]
Replacing such a value, giving it to `_` or leaving a result that has it is `E0510`. Lending it does not consume it.
@ 24: etapa-6/fail/f152 etapa-6/fail/f153 etapa-6/fail/f154 etapa-6/fail/f155 etapa-6/fail/f164 etapa-6/fail/f165

r[linear.where]
It is kept only in a variable, a parameter, a result or a field of a type that declares `Linear`: not in an array, an optional, an enum, a pool (`E0510`) or the argument of a template (`E0702`). A field is not taken out of it (`E0510`).
@ 24: etapa-6/pass/p51 etapa-6/fail/f157 etapa-6/fail/f158 etapa-6/fail/f159 etapa-6/fail/f160 etapa-6/fail/f161 etapa-6/fail/f162 etapa-6/fail/f163 etapa-6/fail/f167 etapa-6/fail/f196
