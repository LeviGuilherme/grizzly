# Apêndice E: a gramática

Este apêndice é para quem vai escrever uma ferramenta que lê Grizzly, ou quer tirar uma dúvida sobre o que é aceito. Ele descreve a forma do código, e não o seu significado: um programa pode seguir a gramática e ser recusado por uma regra de tipos ou de referências.

As regras do significado estão sendo escritas uma a uma na [especificação da linguagem](../spec/index.html), em inglês, cada uma com o capítulo de onde vem e os testes que a provam. Onde ela e este livro discordarem, vale o livro.

## Seis regras de leitura

A gramática de Grizzly pode ser lida sem saber quais nomes são tipos. Em C isso não é possível: `a * b;` é uma multiplicação ou a declaração de um ponteiro, conforme o que `a` for. Seis regras garantem que cada trecho tem uma única leitura.

1. **As palavras do Apêndice A nunca são nomes.** Um atributo é uma palavra só, junto com o `@`, e por isso `@as` não se confunde com `as`.
2. **Um tipo seguido de um nome é uma declaração.** Nenhuma expressão tem dois nomes seguidos, e é isso que separa `List<u32, 4> xs = {};` de uma conta.
3. **`const` e `ref` vêm na frente e valem para o tipo inteiro.** `ref u8[8]` é uma referência para um array, e nunca um array de referências. O `?` logo depois de `ref` torna a referência opcional: `ref? Sensor` pode ser `none`, e `ref Sensor?` aponta para um opcional.
4. **Uma closure e um valor entre chaves são valores inteiros.** Eles aparecem numa declaração, num `return`, num argumento ou num campo, e nunca como parte de uma conta. O corpo de uma closure vai até onde puder: `b => b == 10` é uma closure que compara, e não uma closure comparada com 10.
5. **As comparações não se encadeiam.** `a < b < c` não é uma expressão. Com parênteses, `(a < b) == c` é.
6. **`nome<...>(` é uma chamada com tipos.** Quando um nome é seguido de `<`, de uma lista de tipos, de `>` e de `(` ou `.`, o trecho é lido como `pick<u32>(...)`. Só um caso raro esbarra nisso: dois argumentos seguidos que são comparações, a segunda com parênteses, como em `f(a < b, c > (d))`. Ele pede parênteses em volta de uma das comparações.

As cinco primeiras estão na própria gramática. A sexta é a única que fica fora dela.

## Como ler a notação

| Notação | Significado |
| --- | --- |
| `nome: ...` | Uma regra. O que está à direita é a forma do que está à esquerda |
| `"texto"` | O texto, escrito exatamente assim |
| `NOME` | Um símbolo, definido no fim |
| `a b` | `a` seguido de `b` |
| `a \| b` | `a` ou `b` |
| `a?` ou `[a]` | `a`, ou nada |
| `a*` | `a` nenhuma, uma ou várias vezes |
| `/.../` | Uma expressão regular |

## A gramática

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

Em `import nome "arquivo.h" as ...`, o `nome` só pode ser `c`.

## Como ela é conferida

A gramática mora no arquivo `docs/grammar/grizzly.lark` do repositório, e o programa `docs/tools/check_grammar.py` lê com ela todos os blocos de código Grizzly deste livro. Ele acusa um bloco que não é aceito e um bloco que pode ser lido de duas formas. Os exemplos marcados com **Não compila** podem não ser aceitos, e os que mostram o C gerado ficam de fora.
