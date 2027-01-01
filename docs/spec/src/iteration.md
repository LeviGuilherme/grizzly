# Iteration and letters

## Iterators

r[iterator.interface]
A type that meets `Iterator<T>`, with `T? next(ref Self it)`, is an iterator of `T`. `for (x in it)` calls `next` before each turn and ends when it gives `none`. What is neither a range, a sequence nor an iterator is `E0201`.
@ 22: etapa-6/pass/p20 etapa-6/fail/f85

r[iterator.for-owns]
The `for` has the iterator: one in a variable is copied, or moved when it is not copied (`E0503`).
@ 22: etapa-6/pass/p20 etapa-6/fail/f90

r[iterator.item]
An item that is a reference comes from the iterator, and is not used after the next one (`E0501`) nor after the iterator ends (`E0504`), unless `next` says with `from(it.field)` that it comes from what that field refers to.
@ 22: etapa-6/pass/p21 etapa-6/fail/f77 etapa-6/fail/f78 etapa-6/fail/f79 etapa-6/fail/f80 etapa-6/fail/f81 etapa-6/fail/f82 etapa-6/fail/f83

r[iterator.source]
What an iterator walks is in use while the iterator is.
@ 22: etapa-6/fail/f87 etapa-6/fail/f88 etapa-6/fail/f102 etapa-6/fail/f130

r[iterator.given]
`Iterator` gives `count`, `any`, `all`, `find`, `filter`, `map`, `limit` and `skip`. `any`, `all` and `find` stop at the first item that decides.
@ 22: etapa-6/pass/p20 etapa-6/pass/p35 etapa-6/fail/f89

r[iterator.lazy]
`filter`, `map`, `limit` and `skip` compute nothing by themselves. Each item goes through the whole chain before the next one is asked for.
@ 22: etapa-6/pass/p35 etapa-6/pass/p37 etapa-6/pass/p38 etapa-6/pass/p65

r[iterator.iter]
`iter()` of an array, a slice or a list is an iterator with a copy of each element, which shall be `Copy` (`E0701`).
@ 22: etapa-6/pass/p20 etapa-6/pass/p35 etapa-6/fail/f86

r[iterator.rev]
`rev` applies only to a range (`E0201`).
@ 22: etapa-6/fail/f84

## Letters

r[rune.type]
A `rune` is one code point of Unicode. Every value of the type is one that may be in a text.
@ 22: etapa-6/pass/p22 etapa-6/pass/p23 etapa-6/pass/p44 etapa-6/fail/f94

r[rune.literal]
A letter of one byte in single quotes is a `rune` where one is expected, and a `u8` otherwise. Two code points in the quotes are `E0001`.
@ 22: etapa-6/pass/p22 etapa-6/fail/f93 etapa-6/fail/f96 etapa-6/fail/f129

r[rune.compare]
Letters are compared and ordered by their number, with letters only, and may be the cases of a `switch`, which then needs an `else` (`E0601`). They have no arithmetic (`E0201`).
@ 22: etapa-6/pass/p22 etapa-6/fail/f91 etapa-6/fail/f95 etapa-6/fail/f97 etapa-6/fail/f98

r[rune.number]
`u32(r)` is the number of a letter, and `rune.from(n)` a `rune?`, the letter of a number or `none`. No other conversion makes one (`E0202`).
@ 22: etapa-6/pass/p22 etapa-6/pass/p23 etapa-6/fail/f92 etapa-6/fail/f99

r[rune.text]
`s.runes()` walks the letters of a text, in order, without copying it, and `r.len()` is how many bytes a letter has.
@ 22: etapa-6/pass/p22 etapa-6/fail/f100 etapa-6/fail/f102

r[rune.show]
A `rune` is written as the letter, and is not a text (`E0205`).
@ 22: etapa-6/pass/p22 etapa-6/pass/p24 etapa-6/fail/f101
