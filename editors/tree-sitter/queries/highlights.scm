; Highlighting for Grizzly, in the capture names editors share.

(comment) @comment
(string) @string
(char) @character
(number) @number
(negative_number) @number
(boolean) @boolean
"none" @constant.builtin

(attribute_name) @attribute
(visibility) @keyword.modifier

; Each node gets one capture, whichever pattern an editor prefers when two
; match: the general patterns leave out the names the special ones take.
((type_name (path (identifier) @type.builtin))
  (#any-of? @type.builtin
    "bool" "f32" "f64" "i8" "i16" "i32" "i64" "rune" "str" "u8" "u16" "u32" "u64" "usize"))
(type_identifier) @type
((type_name (path (identifier) @type .))
  (#not-any-of? @type
    "bool" "f32" "f64" "i8" "i16" "i32" "i64" "rune" "str" "u8" "u16" "u32" "u64" "usize"))
(generic_param (identifier) @type)

(function_declaration (signature name: (identifier) @function))
(signature name: (identifier) @function)
(postfix_expression
  (postfix_expression member: (identifier) @function.method)
  (arguments))
((postfix_expression (primary_path (identifier) @function.builtin) (arguments))
  (#any-of? @function.builtin "assert" "checked" "panic" "sat" "wrap"))
((postfix_expression (primary_path (identifier) @function.call) (arguments))
  (#not-any-of? @function.call "assert" "checked" "panic" "sat" "wrap"))

(parameter name: (identifier) @variable.parameter)
(var_declaration name: (identifier) @variable)
(field_init field: (identifier) @property)
(postfix_expression member: (identifier) @property)
; A variant with data is colored as a function, one without as a constant.
(variant name: (identifier) @function . "(")
(variant name: (identifier) @constant .)
(variant name: (identifier) @constant . "=")

[
  "import" "as" "struct" "enum" "type" "interface" "extend" "pool" "fn"
  "where" "from" "in" "by" "rev" "is" "defer"
] @keyword

[ "if" "else" "switch" "case" "default" "select" ] @keyword.conditional
[ "while" "for" "break" "continue" ] @keyword.repeat
[ "return" "try" ] @keyword.return
[ "const" "ref" "dyn" "unsafe" "auto" ] @keyword.modifier
[ "some" "ok" "err" ] @constructor
[ "void" "Self" ] @type.builtin

[
  "=" "+=" "-=" "*=" "/=" "%=" "&=" "|=" "^=" "<<=" ">>="
  "==" "!=" "<" ">" "<=" ">=" "||" "&&" "!" "~" "&" "|" "^" "<<" ">>"
  "+" "-" "*" "/" "%" ".." "=>" "?"
] @operator

[ "(" ")" "[" "]" "{" "}" ] @punctuation.bracket
[ "," ";" ":" "." ] @punctuation.delimiter
