# Collections

The library has the collections `List`, `Text` and `Map`, and the allocators `mem.Arena` and `mem.heap`. What each function does is in Chapter 16 and in the documentation of the library. This page has the rules that the compiler keeps about them.

r[collection.value]
`List<T, N>`, `Text<N>` and `Map<K, V, N>` have their elements inside the value, and up to `N` of them. They are copied when their elements are, and moved otherwise.
@ 16: etapa-4/pass/p23 etapa-4/pass/p26 etapa-4/pass/p28 etapa-4/pass/p32 etapa-4/pass/p29

r[collection.allocator]
The same names without `N` are collections whose elements are in the memory of an allocator. Such a value refers to its allocator, and follows the rules of references.
@ 16: etapa-4/pass/p38 etapa-4/pass/p39 etapa-4/pass/p40 etapa-4/pass/p44 etapa-4/fail/f49 etapa-4/fail/f86

r[collection.full]
An operation that may have no room returns an error, which is not left unused (`E0210`), and one that may find nothing returns an optional.
@ 16: etapa-4/pass/p23 etapa-4/pass/p26 etapa-4/pass/p48 etapa-4/fail/f37 etapa-4/fail/f43 etapa-6/pass/p32 etapa-6/fail/f131 etapa-6/fail/f112 etapa-6/pass/p79

r[collection.position]
`xs[i]` and `xs[a..b]` on a list take the positions below its length, whatever its capacity. Another one traps with `bounds`, and so does `remove`.
@ 16: etapa-4/pass/p24 etapa-4/trap/t04 etapa-4/trap/t05 etapa-4/trap/t06 etapa-4/trap/t09 etapa-6/trap/t12

r[collection.slice]
A list is accepted where a slice of its elements is expected, and a `Text` where a `str` is, of whatever capacity.
@ 16: etapa-4/pass/p23 etapa-4/pass/p26 etapa-4/pass/p62

r[collection.in-use]
A slice of a collection, a reference to an element of it, and a `for` over it use the collection. While one of them is in use, the collection shall not be changed (`E0501`), moved (`E0501`) or ended (`E0504`).
@ 16: etapa-4/pass/p50 etapa-4/pass/p55 etapa-4/pass/p56 etapa-4/pass/p60 etapa-4/fail/f38 etapa-4/fail/f59 etapa-4/fail/f60 etapa-4/fail/f61 etapa-4/fail/f91 etapa-4/fail/f92 etapa-4/fail/f95 etapa-4/fail/f96 etapa-4/fail/f97 etapa-4/fail/f98 etapa-4/fail/f100 etapa-4/fail/f101 etapa-4/fail/f102 etapa-4/fail/f103 etapa-4/fail/f104 etapa-4/fail/f105 etapa-4/fail/f106 etapa-6/fail/f115 etapa-6/pass/p33 etapa-4/fail/f107 etapa-4/fail/f108 etapa-5/fail/f40 etapa-6/fail/f126 etapa-6/fail/f127

r[collection.map.in-use]
What `find` and `edit` of a map return is such a reference.
@ 16: etapa-5/pass/p22 etapa-5/fail/f44 etapa-5/fail/f45 etapa-5/fail/f46

r[collection.element]
What a collection gives by value no longer refers to the collection. What it refers to itself stays in use.
@ 16: etapa-4/pass/p50 etapa-4/pass/p57 etapa-4/fail/f79 etapa-4/fail/f83 etapa-4/fail/f91

r[collection.key]
The type of the key of a map shall meet `Eq` and `Hash`, and the type of the elements of a list that is sorted shall meet `Ord` (`E0702`).
@ 16, 18: etapa-4/pass/p25 etapa-4/pass/p28 etapa-4/pass/p32 etapa-4/fail/f39 etapa-4/fail/f40

r[collection.order]
The pairs of a map are walked in the order in which they were stored. A new value for a key that is there keeps its place. The order is the same in every run.
@ 16: etapa-4/pass/p28 etapa-6/pass/p31 etapa-6/pass/p78 etapa-6/pass/p36

r[collection.literal]
Where a list is expected, `{ a, b }` is a list with these elements, no more than its capacity (`E0201`), and a text literal gives the value of a `Text`, which shall have room for its bytes (`E0211`). A map is not written this way (`E0002`).
@ 16: etapa-4/pass/p23 etapa-4/pass/p26 etapa-4/fail/f35 etapa-4/fail/f41 etapa-4/fail/f42

r[collection.auto]
`auto` in place of the capacity is the size of the value the variable begins with. It shall not be used without one, in a field, in a parameter or in a `pub` item (`E0216`).
@ 16: etapa-4/pass/p27 etapa-4/fail/f36 etapa-4/fail/f45 etapa-4/fail/f46

r[collection.text]
The bytes of a `Text` are always valid UTF-8, and are changed only by its functions (`E0505`).
@ 16: etapa-4/pass/p26 etapa-6/pass/p04 etapa-6/pass/p05 etapa-6/pass/p42 etapa-4/fail/f44

r[collection.text.compare]
Two texts, each a `str` or a `Text`, are equal when their bytes are. They are ordered by their bytes, and a text comes before the ones that begin with it.
@ 16: etapa-6/pass/p39 etapa-6/pass/p45

r[collection.format]
`format` takes its values before it changes the text, so that they may be parts of it. A part of the text that is used later is `E0501`.
@ 16: etapa-4/pass/p31 etapa-6/pass/p27 etapa-6/pass/p29 etapa-6/pass/p77 etapa-6/fail/f123 etapa-6/fail/f223

## Numbers from text

r[parse.number]
Each number type, `bool` and each type with a range have `parse`, which takes a whole text and returns the value or an error of `text.ParseError`. What is not such a value is `Invalid`, no text is `Empty`, and a number that the type does not hold is `Range`.
@ 16: etapa-4/pass/p33 etapa-4/pass/p34 etapa-4/pass/p35 etapa-4/pass/p36 etapa-4/pass/p37 etapa-4/fail/f48

r[parse.base]
`parse_base` is of the integers (`E0101`) and takes a base from 2 to 36. Another one traps with `panic`.
@ 16: etapa-4/pass/p33 etapa-4/pass/p34 etapa-4/fail/f47 etapa-4/trap/t07 etapa-4/trap/t08

## Allocators

r[allocator.lent]
Asking an allocator for memory reads it: it takes no `&`, and several collections may use one allocator at the same time.
@ 16: etapa-4/pass/p38 etapa-4/pass/p43

r[allocator.reset]
`reset` of an arena changes it. While what came from the arena is in use, it is `E0501`.
@ 16: etapa-4/pass/p43 etapa-4/fail/f50 etapa-4/fail/f54 etapa-4/fail/f64 etapa-4/fail/f67 etapa-4/fail/f71 etapa-5/fail/f43

r[allocator.end]
A collection on the heap gives its memory back when it ends. The heap lasts the whole program.
@ 16: etapa-4/pass/p39 etapa-4/pass/p41 etapa-6/pass/p72

r[allocator.any]
A type of the program is an allocator when it meets `mem.Allocator`. Its functions are called by the library only (`E0302`), and a block smaller than the one asked for traps with `panic`.
@ 16, 18: etapa-4/pass/p40 etapa-4/pass/p45 etapa-4/fail/f65 etapa-4/fail/f66 etapa-4/trap/t10 etapa-4/trap/t11

r[allocator.private]
The fields of a collection and of an arena are of the library: the program neither changes one that it may read (`E0505`) nor makes one (`E0304`), nor calls the functions that give raw memory (`E0101`).
@ 16: etapa-4/fail/f51 etapa-4/fail/f53 etapa-4/fail/f58
