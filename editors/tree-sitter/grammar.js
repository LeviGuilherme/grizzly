/**
 * The Tree-sitter grammar of Grizzly, written from Appendix E of the book
 * (docs/grammar/grizzly.lark). A file is a list of items; statements and
 * `case` arms are also taken at the top, so the pieces of code the book
 * shows parse too.
 */

const PREC = {
  closure: -1,
  range: 1,
  or: 2,
  and: 3,
  compare: 4,
  bits: 5,
  sum: 6,
  product: 7,
  unary: 8,
  postfix: 9,
};

const commaSep1 = (rule) => seq(rule, repeat(seq(",", rule)));
const commaSep = (rule) => optional(commaSep1(rule));

module.exports = grammar({
  name: "grizzly",

  extras: ($) => [/\s/, $.comment],

  word: ($) => $.identifier,

  conflicts: ($) => [
    [$._unary, $.postfix_expression],
    [$.pattern],
    [$.variant, $.path],
    [$.primary_path, $.path],
    [$.block, $.braces],
    [$._statement, $._item],
  ],

  rules: {
    source_file: ($) => repeat(choice($._item, $._statement, $.switch_case)),

    comment: (_) =>
      token(choice(seq("//", /[^\n]*/), seq("/*", /[^*]*\*+([^/*][^*]*\*+)*/, "/"))),

    // ---- items
    _item: ($) =>
      seq(
        repeat($.attribute),
        optional($.visibility),
        choice(
          $.import_declaration,
          $.struct_declaration,
          $.enum_declaration,
          $.interface_declaration,
          $.extend_declaration,
          $.type_declaration,
          $.pool_declaration,
          $.function_declaration,
          $.var_declaration
        )
      ),

    visibility: (_) => "pub",

    attribute: ($) =>
      seq(field("name", $.attribute_name), optional(seq("(", commaSep($._value), ")"))),
    attribute_name: (_) => /@[a-z_]+/,

    import_declaration: ($) =>
      seq(
        "import",
        choice(seq($.identifier, $.string, "as", $.identifier), seq($.path, optional(seq("as", $.identifier)))),
        optional(seq(":", commaSep1($.identifier))),
        ";"
      ),

    type_declaration: ($) => seq("type", field("name", $.identifier), "=", $.type, "in", $._range, ";"),

    pool_declaration: ($) =>
      seq("pool", field("name", $.identifier), ":", $.type_name, "[", optional($._expression), "]",
        optional(seq("in", $._expression)), ";"),

    struct_declaration: ($) =>
      seq(optional("ref"), "struct", field("name", $.type_identifier_def), optional($.generic_params),
        optional($.implements), optional($.where_clause), "{", repeat($.member), "}"),

    implements: ($) => seq(":", commaSep1($.type_name), optional(seq("if", $.constraint))),

    member: ($) =>
      seq(repeat($.attribute), optional($.visibility),
        choice($.var_declaration, $.function_declaration, $.pool_declaration)),

    enum_declaration: ($) =>
      seq("enum", field("name", $.type_identifier_def), optional($.generic_params),
        optional(seq(":", $.type_name)), "{",
        repeat(seq($.variant, ",")), optional($.variant),
        repeat(seq(repeat($.attribute), optional($.visibility), $.function_declaration)), "}"),

    variant: ($) =>
      seq(field("name", $.identifier),
        optional(seq("(", commaSep1(seq($.type, optional($.identifier))), ")")),
        optional(seq("=", $._expression))),

    interface_declaration: ($) =>
      seq("interface", field("name", $.type_identifier_def), optional($.generic_params), "{",
        repeat(seq(repeat($.attribute), choice(seq($.signature, ";"), $.function_declaration))), "}"),

    extend_declaration: ($) =>
      seq("extend", $.type, ":", commaSep1($.type_name), "{", repeat($.function_declaration), "}"),

    function_declaration: ($) => seq($.signature, field("body", $.block)),

    signature: ($) =>
      seq(optional("unsafe"), field("return_type", $.type), field("name", $.identifier),
        optional($.generic_params), $.parameters, optional($.from_clause), optional($.where_clause)),

    parameters: ($) => seq("(", commaSep($.parameter), ")"),
    parameter: ($) => seq(repeat($.attribute), field("type", $.type), field("name", $.identifier)),

    generic_params: ($) => seq("<", commaSep1($.generic_param), ">"),
    generic_param: ($) =>
      choice(seq($.identifier, optional(seq(":", $.bounds))), seq($.type, $.identifier)),

    from_clause: ($) => seq("from", "(", commaSep1(seq($.from_path, optional(seq(":", $.from_path)))), ")"),
    from_path: ($) => seq($.identifier, repeat(seq(".", $.identifier))),

    where_clause: ($) => prec.right(seq("where", commaSep1($.constraint))),
    constraint: ($) => choice(seq($.identifier, ":", $.bounds), $._expression),
    bounds: ($) => prec.right(seq($.type, repeat(seq("+", $.type)))),

    // A name declared as a type: a struct, an enum or an interface.
    type_identifier_def: ($) => alias($.identifier, $.type_identifier),

    // ---- types
    type: ($) => seq(optional("const"), optional(seq("ref", optional("?"), optional("dyn"))), $.plain_type),
    plain_type: ($) =>
      choice(
        prec(PREC.postfix, seq($.plain_type, "[", optional($._expression), "]")),
        prec(PREC.postfix, seq($.plain_type, "?")),
        prec(PREC.postfix, seq($.plain_type, "!", $.type_name)),
        prec(PREC.postfix, seq($.plain_type, "fn", "(", commaSep($.type), ")")),
        $.type_name
      ),
    type_name: ($) => seq($.path, optional($.generic_args)),
    generic_args: ($) => seq("<", commaSep1(choice($.type, $._signed_number, $.parenthesized_expression, "auto")), ">"),

    // ---- statements
    block: ($) => seq("{", repeat($._statement), "}"),
    _statement: ($) =>
      choice(
        $.var_declaration,
        $.assignment,
        $.expression_statement,
        $.if_statement,
        $.while_statement,
        $.for_statement,
        $.switch_statement,
        $.select_statement,
        $.return_statement,
        $.break_statement,
        $.continue_statement,
        $.defer_statement,
        $.block
      ),

    var_declaration: ($) =>
      prec.dynamic(1, choice(
        seq(choice("auto", $.type), field("name", $.identifier),
          optional(seq("=", $._value, optional($.or_else))), ";"),
        seq(choice("auto", $.type), field("name", $.identifier), "=", $._value, "else", $.block)
      )),
    or_else: ($) => seq("else", $._value),

    assignment: ($) =>
      choice(
        seq($.target, $.assignment_operator, $._value, optional($.or_else), ";"),
        seq($.target, $.assignment_operator, $._value, "else", $.block)
      ),
    assignment_operator: (_) => choice("=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>="),
    target: ($) => choice($._postfix, "_"),

    expression_statement: ($) =>
      choice(seq($._expression, optional($.or_else), ";"), seq($._expression, "else", $.block)),

    if_statement: ($) =>
      prec.right(seq("if", "(", field("condition", $._expression), ")", $.block,
        optional(seq("else", choice($.if_statement, $.block))))),
    while_statement: ($) => seq("while", "(", $._expression, ")", $.block),
    for_statement: ($) =>
      seq("for", "(", choice($.identifier, "_"), "in", optional("rev"), $._expression,
        optional(seq("by", $._expression)), ")", $.block),
    switch_statement: ($) => seq("switch", "(", $._expression, ")", "{", repeat($.switch_case), "}"),
    switch_case: ($) =>
      seq(choice(seq("case", commaSep1($.pattern)), "default"), choice(seq(":", $._statement), $.block)),
    select_statement: ($) =>
      seq("select", "{", repeat(seq("case", $._expression, $.block, optional(seq("else", $.block)))), "}"),
    return_statement: ($) => seq("return", optional($._value), ";"),
    break_statement: (_) => seq("break", ";"),
    continue_statement: (_) => seq("continue", ";"),
    defer_statement: ($) => seq("defer", $._statement),

    // ---- patterns
    pattern: ($) =>
      choice(
        seq("some", optional($.pattern)),
        "none",
        seq("ok", optional($.pattern)),
        seq("err", optional($.pattern)),
        seq($.path, optional(seq("(", commaSep1($.pattern), ")"))),
        $._signed_number,
        $.string,
        $.char,
        "_"
      ),
    _signed_number: ($) => choice($.number, alias(seq("-", $.number), $.negative_number)),

    // ---- values
    _value: ($) => choice($._expression, $.braces, $.closure),
    braces: ($) =>
      choice(
        seq("{", "}"),
        seq("{", commaSep1($.field_init), optional(","), "}"),
        seq("{", commaSep1($._value), optional(","), "}")
      ),
    field_init: ($) => seq(".", field("field", $.identifier), "=", $._value),
    closure: ($) =>
      prec.right(PREC.closure,
        seq(optional($.capture), choice($.identifier, $.closure_params), "=>", choice($._expression, $.block))),
    closure_params: ($) => seq("(", commaSep($.identifier), ")"),
    capture: ($) => seq("[", commaSep1($.identifier), "]"),

    // ---- expressions
    _expression: ($) => $._range,
    _range: ($) => choice($.range_expression, $._operand),
    range_expression: ($) => prec.left(PREC.range, seq($._operand, "..", $._operand)),
    _operand: ($) => choice($.binary_expression, $.is_expression, $.in_expression, $._unary),

    binary_expression: ($) => {
      const table = [
        [PREC.or, "||"],
        [PREC.and, "&&"],
        [PREC.compare, choice("==", "!=", "<=", ">=", "<", ">")],
        [PREC.bits, choice("<<", ">>", "&", "^", "|")],
        [PREC.sum, choice("+", "-")],
        [PREC.product, choice("*", "/", "%")],
      ];
      return choice(
        ...table.map(([p, op]) =>
          prec.left(p, seq(field("left", $._operand), field("operator", op), field("right", $._operand)))
        )
      );
    },
    is_expression: ($) => prec.left(PREC.compare, seq($._operand, "is", $.pattern)),
    in_expression: ($) => prec.left(PREC.compare, seq($._operand, "in", $._operand, "..", $._operand)),

    _unary: ($) => choice($.unary_expression, $._postfix),
    unary_expression: ($) =>
      prec(PREC.unary, seq(choice("-", "!", "~", "&", "try", "unsafe"), $._unary)),

    _postfix: ($) => choice($.postfix_expression, $._primary),
    postfix_expression: ($) =>
      choice(
        prec(PREC.postfix, seq($._postfix, $.arguments)),
        prec(PREC.postfix, seq($._postfix, "[", $._expression, "]")),
        seq($._postfix, ".", field("member", $.identifier)),
        seq($._postfix, $.generic_args, $.arguments),
        seq($._postfix, $.generic_args, ".", field("member", $.identifier))
      ),
    arguments: ($) => seq("(", commaSep($.argument), ")"),
    argument: ($) => choice(seq(".", field("name", $.identifier), "=", $._value), $._value),

    _primary: ($) =>
      choice($.number, $.string, $.char, $.boolean, "none", $.primary_path, $.parenthesized_expression),
    primary_path: ($) => prec.left(choice($.identifier, "void")),
    parenthesized_expression: ($) => seq("(", $._expression, ")"),

    path: ($) => choice($.identifier, "Self", "void", seq($.path, ".", $.identifier)),

    // ---- tokens
    identifier: (_) => /[A-Za-z_][A-Za-z0-9_]*/,
    number: (_) => /0x[0-9A-Fa-f_]+|0b[01_]+|[0-9][0-9_]*(\.[0-9][0-9_]*)?/,
    string: (_) => /"(\\.|[^"\\\n])*"/,
    char: (_) => /'(\\.|[^'\\\n])'/,
    boolean: (_) => choice("true", "false"),
  },
});
