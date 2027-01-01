# Vectors and compact numbers

A **lane** is one of the numbers of a vector. The modules `std.vector` and `std.quant` give the types of this page.

## Vectors

r[vector.type]
`Vector<T, N>` has `N` lanes of `T`, in the place and with the alignment of an array `T[N]`. `T` is an integer type with no range, `f32` or `f64`; another is `E0205`. `N` is 2, 4, 8, 16, 32 or 64; another is `E0703`.
@ 30: etapa-8/pass/p73 etapa-8/pass/p74 etapa-8/fail/f149

r[vector.make]
`Vector<T, N>.load(slice)` has the elements of a slice and `v.store(&slice)` writes them, and the slice shall have `N` elements: another length is the trap `contract`. `Vector<T, N>.of(x)` has `x` in every lane, `{}` has zeros, and `v[i]` is a lane.
@ 30: etapa-8/pass/p73 etapa-8/pass/p81 etapa-8/trap/t39

r[vector.operators]
`+`, `-` and `*`, and `+=`, `-=` and `*=`, are done lane by lane. Each lane is as the same operation with two numbers: one that does not fit is the trap `overflow`, and `wrap`, `sat` and `checked` around the operation are valid for every lane. With `checked` one lane that does not fit makes the whole value `none`.
@ 30: etapa-8/pass/p73 etapa-8/pass/p74 etapa-8/pass/p81 etapa-8/trap/t37

r[vector.compare]
`a == b` is whether every lane is equal. `a.min(b)` and `a.max(b)` have the smaller and the larger of each lane.
@ 30: etapa-8/pass/p73 etapa-8/pass/p74

r[vector.sum]
`v.sum()` adds the first half of the lanes to the second one, lane by lane, until one is left. The order is the same for every type and processor. An addition that does not fit is the trap `overflow`, and `wrap`, `sat` and `checked` are valid as in an operator. `a.dot(b)` is `(a * b).sum()`.
@ 30: etapa-8/pass/p73 etapa-8/pass/p74 etapa-8/trap/t38

r[vector.dot]
`vector.dot(a, b)` is the sum of the products of two slices of the same length; another length is the trap `contract`. For slices of `i8` and `i16` it is an `i64`, which always holds it. For slices of `f32` it is added in 8 lanes, which `sum` joins, and then the products that are left are added in order.
@ 30: etapa-8/pass/p73 etapa-8/pass/p77 etapa-8/pass/p80 etapa-8/pass/p83

## The same digits

r[float.once]
Each operation with an `f32` or an `f64` rounds once, to the nearest, a tie to the even one, and its result has the digits of its type. Two operations are never joined in one that rounds once, in any processor.
@ 30: etapa-8/pass/p73

r[float.mul-add]
`x.mul_add(factor, more)` of an `f32` or an `f64`, and of a vector of them, is `x * factor + more` with a single rounding, in every processor. Integers do not have it (`E0207`).
@ 30: etapa-8/pass/p73 etapa-8/fail/f149

## Compact numbers

r[quant.half]
`F16` and `Bf16` are numbers in two bytes, as IEEE 754 has binary16 and as the upper half of an `f32`. `of(x)` has the nearest one to an `f32`, a tie to the one whose last bit is zero, and what is not a number has one form. `f32()` is exact.
@ 30: etapa-8/pass/p75 etapa-8/pass/p76 etapa-8/pass/p82

r[quant.half.arithmetic]
`F16` and `Bf16` have `==` and no other operator, and are never converted without a call (`E0201`).
@ 30: etapa-8/pass/p75 etapa-8/fail/f150

r[quant.slices]
`quant.widen(from, &to)` and `quant.narrow(from, &to)` convert each number of a slice, as `f32()` and `of`. The slices shall have the same length, or it is the trap `contract`.
@ 30: etapa-8/pass/p75

r[quant.packed]
`Packed<T, N>` has `N` values of `T`, an integer type with a range that fits in 8 bits; another is `E0205`. Each value takes the fewest bits of 1, 2, 4 and 8 that hold the range, in two's complement when the range has negative numbers, and the first one is in the lowest bits of the first byte. `p.bytes` has the bytes.
@ 30: etapa-8/pass/p75 etapa-8/pass/p82 etapa-8/fail/f150

r[quant.packed.use]
`p.get(i)`, `p.set(i, value)` and `p.unpack(from, &to)` read and write the values. A position outside is the trap `contract`, and a byte with a value outside the range is the trap `convert` when the value is read.
@ 30: etapa-8/pass/p75 etapa-8/trap/t40 etapa-8/trap/t41

r[quant.scale]
`quant.scale(sum, multiplier, shift)` is `sum * multiplier` divided by 2 to the `shift`, rounded to the nearest with a half going up, and at most the limits of an `i8`. `shift` shall be less than 63.
@ 30: etapa-8/pass/p75 etapa-8/pass/p83 etapa-8/fail/f150

## The processor

r[cpu.name]
`--cpu name` compiles for a processor by the name that the C compiler gives it, and `native` is the one of the computer. The result of the program is the same. The command refuses a name that the C compiler does not have, and the target of a chip.
@ 30, 34: none, it is an option of the command: `tests/cpu.rs` holds it

r[cpu.start]
A program compiled with `--cpu` checks the processor before `main`. On one that does not have an instruction that the program may use, it writes which to the error output and ends with the code 1.
@ 30, 34: none, it depends on the processor: `tests/cpu.rs` holds it
