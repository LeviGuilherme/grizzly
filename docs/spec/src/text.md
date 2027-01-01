# The text of a program

{{grammar module item decl attr import_decl}}

r[text.module]
A source file ends in `.grz` and is a module. The name of the module is the name of the file, with `_` where the file has a hyphen.
@ 2: etapa-1/pass/p01 etapa-1/pass/p08 etapa-1/pass/p10

r[text.main]
A program has one function `main` (`E0101`), which takes no parameter or one `const str[]`, and returns `void` or `void!E`. Another form of it is refused (`E0205`).
@ 2, 12: etapa-1/pass/p01 etapa-1/fail/f39 etapa-3/pass/p08 etapa-6/pass/p10 etapa-6/pass/p11 etapa-6/fail/f17 etapa-6/fail/f18 etapa-6/fail/f19 etapa-6/fail/f20 etapa-6/fail/f21 etapa-6/fail/f22 etapa-6/fail/f23

r[text.main.end]
The program starts in `main` and ends when `main` returns, with exit code 0.
@ 2: etapa-1/pass/p01

r[text.order]
The items of a module may be in any order: a function, a type or a constant may be used before the line that declares it.
@ 2: etapa-1/pass/p04 etapa-1/pass/p20

r[text.item]
Outside a function there are only items: imports, types, functions, constants, global variables, pools and compile-time `assert`. An item is known only in its module, unless it is `pub`.
@ 2, 13: etapa-1/pass/p08 etapa-1/fail/f13

r[text.import]
`import std.io;` brings a module, whose items are then written after its name, as in `io.println`. A module that does not exist is `E0301`.
@ 2, 13: etapa-1/pass/p08 etapa-1/fail/f16

r[text.twice]
A name shall be declared once in the same place: two items of a module, two variables of a block, or a parameter and a variable of the body shall not have the same name (`E0102`).
@ 4: etapa-1/fail/f15 etapa-2/fail/f12

r[text.undeclared]
A name shall be declared where it is used (`E0101`).
@ 4: etapa-1/fail/f01

r[text.error]
A program with an error is not built. Each error names its code, the file, the line and the column.
@ 1: etapa-1/fail/f01 etapa-1/fail/f02

## The smallest parts

r[text.encoding]
A source file is text in UTF-8. Names have the letters `A` to `Z` and `a` to `z`, digits and `_`, and do not start with a digit. Any letter may be in a text, in a character and in a comment; another character outside them is `E0001`.
@ 2, 4: etapa-1/pass/p01 etapa-1/pass/p15

r[text.space]
Spaces and line breaks separate the parts of a program and have no other meaning.
@ 2: etapa-1/pass/p01

r[text.comment]
`//` starts a comment that goes to the end of the line, and `/*` one that goes to the next `*/`. Comments do not nest. One that is not closed is `E0001`.
@ 4: etapa-1/pass/p20 etapa-1/fail/f35

r[text.keyword]
The words of [Appendix A](../en/appendix-a-keywords.html) shall not name anything (`E0002`). `len`, `step` and the other names of the library are not among them.
@ A: etapa-1/pass/p15 etapa-1/fail/f33

r[text.c-name]
A name that means something in C means nothing in Grizzly, and may be used.
@ A: etapa-1/pass/p15

r[text.number]
An integer is written in decimal, in hexadecimal after `0x` or in binary after `0b`. A number with a fraction has a point and a digit on each side of it. `_` may separate digits. A number in another form is `E0001`.
@ 4: etapa-1/pass/p02 etapa-1/pass/p17 etapa-1/fail/f34

r[text.character]
A letter in single quotes is a `u8` with its code when it has one byte, and a `rune` when it has more. Quotes with more than one letter are `E0001`.
@ 4, 22: etapa-1/pass/p19 etapa-6/pass/p22 etapa-1/fail/f34 etapa-6/fail/f96

r[text.escape]
In quotes, `\n`, `\t`, `\r`, `\0`, `\\`, `\'` and `\"` stand for one byte each. Another letter after `\` is `E0001`.
@ 4: etapa-1/pass/p19 etapa-1/fail/f34

r[text.literal]
A text in double quotes is a `str` that ends in the same line (`E0001`). Its bytes are in the program and last as long as it.
@ 4, 6: etapa-1/pass/p01 etapa-2/pass/p01 etapa-1/fail/f34

r[text.form]
A program that the grammar does not accept is `E0002`: a statement without its `;`, an assignment where a value goes, the declaration `u8 a[4]` of C.
@ 1, 4: etapa-1/fail/f14 etapa-1/fail/f27 etapa-1/fail/f17
