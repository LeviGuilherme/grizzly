# Appendix E: the grammar

This appendix is for anyone who is going to write a tool that reads Grizzly, or wants to answer a question about what is accepted. It describes the form of the code, not its meaning: a program can follow the grammar and be rejected by a rule of types or references.

The rules of the meaning are being written one by one in the [specification of the language](https://leviguilherme.github.io/grizzly/spec/index.html), each with the chapter it comes from and the tests that prove it. Where it and this book disagree, the book is right.

## Six reading rules

The grammar of Grizzly can be read without knowing which names are types. In C this is not possible: `a * b;` is a multiplication or the declaration of a pointer, depending on what `a` is. Six rules guarantee that each passage has a single reading.

1. **The words in Appendix A are never names.** An attribute is a single word, together with `@`, and therefore `@as` cannot be confused with `as`.
2. **A type followed by a name is a declaration.** No expression has two names in a row, and this is what separates `List<u32, 4> xs = {};` from a count.
3. **`const` and `ref` come in front and apply to the whole type.** `ref u8[8]` is a reference to an array, and never an array of references. The `?` right after `ref` makes the reference optional: `ref? Sensor` can be `none`, and `ref Sensor?` points to an optional.
4. **A closure and a value enclosed in braces are integer values.** They appear in a declaration, in a `return`, in an argument, or in a field, and never as part of an account. The body of a closure goes as far as it can: `b => b == 10` is a closure that compares, and not a closure compared with 10.
5. **Comparisons are not chained.** `a < b < c` is not an expression. With parentheses, `(a < b) == c` is.
6. **`nome<...>(` is a typed call.** When a name is followed by `<`, a list of types, `>` and `(` or `.`, the passage is read as `pick<u32>(...)`. Only one rare case comes up against this: two arguments in a row that are comparisons, the second with parentheses, as in `f(a < b, c > (d))`. It asks for parentheses around one of the comparisons.

The first five are in the grammar itself. The sixth is the only one that is outside of it.

## How to read the notation

| Notation | Meaning |
| --- | --- |
| `nome: ...` | A rule. What's on the right is the shape of what's on the left |
| `"texto"` | The text, written exactly like this |
| `NOME` | A symbol, defined at the end |
| `a b` | `a` followed by `b` |
| `a \| b` | `a` or `b` |
| `a?` or `[a]` | `a`, or nothing |
| `a*` | `a` none, once or several times |
| `/.../` | A regular expression |

## The grammar

```text
// ---- a file
module: item*
item: attr* PUB? (decl | var_decl) | assert_decl
decl: import_decl | struct_decl | enum_decl | interface_decl | extend_decl
    | type_decl | pool_decl | func_decl

attr: ATTR ("(" [value ("," value)*] ")")?

import_decl: "import" (NAME STRING "as" NAME | path ("as" NAME)?) (":" NAME ("," NAME)*)? ";"
assert_decl: "assert" "(" expr ")" ";"
type_decl: "type" NAME "=" type "in" range ";"
pool_decl: "pool" NAME ":" type_name "[" (expr "]" | "]" "in" NAME ("." NAME)*) ";"

struct_decl: REF? "struct" NAME generic_params? implements? where? "{" member* "}"
implements: ":" type_name ("," type_name)* ("if" constraint)?
member: attr* PUB? (var_decl | func_decl | pool_decl)

enum_decl: "enum" NAME generic_params? (":" type_name)? "{" (variant ",")* variant? enum_member* "}"
variant: NAME ("(" variant_field ("," variant_field)* ")")? ("=" expr)?
variant_field: type NAME?
enum_member: attr* PUB? func_decl

interface_decl: "interface" NAME generic_params? "{" (attr* signature ";" | attr* func_decl)* "}"
extend_decl: "extend" type ":" type_name ("," type_name)* "{" func_decl* "}"

func_decl: signature block
signature: UNSAFE? type NAME generic_params? "(" params? ")" from? where?

params: param ("," param)*
param: attr* type NAME
generic_params: "<" generic_param ("," generic_param)* ">"
generic_param: NAME (":" bounds)? | type NAME
from: "from" "(" from_item ("," from_item)* ")"
from_item: from_path (":" from_path)?
from_path: NAME ("." NAME)*
where: "where" constraint ("," constraint)*
constraint: NAME ":" bounds | expr
bounds: type ("+" type)*

// ---- types
// `const` and `ref` are written once, at the front, and apply to the whole type;
// `ref?` is a reference that may be missing (`const ref? T`).
type: CONST? (REF "?"? DYN?)? plain_type
plain_type: plain_type "[" expr? "]"
    | plain_type "?"
    | plain_type "!" type_name
    | plain_type "fn" "(" [type ("," type)*] ")"
    | type_name
type_name: path generic_args?
generic_args: "<" generic_arg ("," generic_arg)* ">"
generic_arg: type | NUMBER | AUTO

// ---- statements
block: "{" stmt* "}"
stmt: var_decl | simple_stmt
simple_stmt: assign | expr_stmt | if_stmt | while_stmt | for_stmt | switch_stmt
    | select_stmt | return_stmt | break_stmt | continue_stmt | defer_stmt | block

var_decl: (AUTO | type) NAME ("=" value or_else?)? ";"
    | (AUTO | type) NAME "=" value "else" block
assign: target ASSIGN_OP value or_else? ";"
    | target ASSIGN_OP value "else" block
target: postfix | "_"
expr_stmt: expr or_else? ";" | expr "else" block
or_else: "else" value

if_stmt: "if" "(" expr ")" block ("else" (if_stmt | block))?
while_stmt: "while" "(" expr ")" block
for_stmt: "for" "(" (NAME | "_") "in" REV? expr ("by" expr)? ")" block
switch_stmt: "switch" "(" expr ")" "{" switch_case* "}"
switch_case: ("case" pattern ("," pattern)* | "default") (":" stmt | block)
select_stmt: "select" "{" select_case* "}"
select_case: "case" expr block ("else" block)? | "default" block
return_stmt: "return" value? ";"
break_stmt: "break" ";"
continue_stmt: "continue" ";"
defer_stmt: "defer" stmt

// ---- patterns
pattern: "some" pattern? | "none" | "ok" pattern? | "err" pattern?
    | path ("(" pattern ("," pattern)* ")")?
    | NUMBER | STRING | CHAR | "_"

// ---- values
// A closure and a value in braces are whole values: they are never the
// operand of an operator. A closure's body goes as far to the right as it can.
value: expr | braces | closure
braces: "{" "}" | "{" field_init ("," field_init)* ","? "}" | "{" value ("," value)* ","? "}"
field_init: "." NAME "=" value
closure: capture? (NAME | "(" [NAME ("," NAME)*] ")") "=>" (expr | block)
capture: "[" NAME ("," NAME)* "]"

// ---- expressions, from the loosest to the tightest
expr: range
range: or_expr (".." or_expr)?
or_expr: and_expr ("||" and_expr)*
and_expr: compare ("&&" compare)*
// Comparisons do not chain: `a < b < c` is not an expression.
compare: bits (COMPARE_OP bits | "is" pattern | "in" range)?
    | path generic_args "is" pattern
bits: sum (BIT_OP sum)*
sum: product (SUM_OP product)*
product: unary (PRODUCT_OP unary)*
unary: UNARY_OP unary | "try" unary | UNSAFE unary | postfix
// After a dot, `from` is the conversion from a number: `Baud.from(9600)`.
postfix: primary
    | postfix "(" [argument ("," argument)*] ")"
    | postfix "[" expr "]"
    | postfix "." (NAME | "from")
    | postfix generic_args "(" [argument ("," argument)*] ")"
    | postfix generic_args "." (NAME | "from")
argument: "." NAME "=" value | value
primary: NUMBER | STRING | CHAR | TRUE | FALSE | NONE | NAME | SELF | "(" expr ")"
path: (NAME | SELF) ("." NAME)*

// ---- tokens
PUB: "pub"
REF: "ref"
DYN: "dyn"
REV: "rev"
AUTO: "auto"
CONST: "const"
UNSAFE: "unsafe"
TRUE: "true"
FALSE: "false"
NONE: "none"
SELF: "Self"
ATTR: /@[a-z_]+/
ASSIGN_OP: "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>="
COMPARE_OP: "==" | "!=" | "<=" | ">=" | "<" | ">"
BIT_OP: "<<" | ">>" | /&(?!&)/ | "^" | /\|(?!\|)/
SUM_OP: "+" | "-"
PRODUCT_OP: "*" | "/" | "%"
UNARY_OP: "-" | /!(?!=)/ | "~" | /&(?!&)/
NAME: /(?!(import|as|pub|const|struct|enum|type|interface|extend|pool|fn|ref|dyn|where|from|unsafe|if|else|while|for|in|by|rev|break|continue|return|switch|case|default|select|try|defer|true|false|none|some|ok|err|is|Self|void|auto|_)\b)[A-Za-z_][A-Za-z0-9_]*/
    | "void"
NUMBER: /0x[0-9A-Fa-f_]+|0b[01_]+|[0-9][0-9_]*(\.[0-9][0-9_]*)?/
STRING: /"(\\.|[^"\n])*"/
CHAR: /'(\\.|[^'\n])'/
COMMENT: /\/\/[^\n]*/ | /\/\*(.|\n)*?\*\//
%import common.WS
%ignore WS
%ignore COMMENT
```

In `import nome "arquivo.h" as ...`, the `nome` can only be `c`.

## How is it conferred

The grammar lives in the file `docs/grammar/grizzly.lark` of the repository, and the program `docs/tools/check_grammar.py` reads all the code blocks Grizzly in this book with it. It accuses a block that is not accepted and a block that can be read in two ways. Examples marked with **Does not compile** may not be accepted, and those that show generated C are left out.
