// Colors the book's Grizzly code blocks with the highlight.js that mdBook
// bundles. The blocks are fenced as `c,grizzly`: the translation tools extract
// their comments and strings as C, and mdBook gives them the class `grizzly`.
// mdBook has already colored them as C when this script runs, so they are
// colored again here, as Grizzly.
// The word lists must match docs/grammar/grizzly.lark and
// editors/grizzly.tmLanguage.json: docs/tools/check_highlighting.py checks them.
(function () {
    "use strict";

    // The word groups follow the editor colors (editors/grizzly.tmLanguage.json):
    // `control` is pink like control flow, `keyword` blue, `type` blue.
    var KEYWORDS = {
        keyword: "pub const struct enum type interface extend pool fn ref dyn where from unsafe " +
            "some ok err is Self auto",
        control: "import as if else while for in by rev break continue return switch case default select try defer",
        literal: "true false none",
        type: "void bool i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 rune str",
        built_in: "assert panic wrap sat checked"
    };

    // A name that is not a word of the language: a function before `(`,
    // with or without generic parameters between, otherwise a variable.
    var WORDS = [KEYWORDS.keyword, KEYWORDS.control, KEYWORDS.literal, KEYWORDS.type, KEYWORDS.built_in]
        .join(" ").split(" ");
    var NOT_A_WORD = "\\b(?!(?:" + WORDS.join("|") + ")\\b)";
    var GENERICS = "<(?:[\\w\\s,:+.?*\\[\\]]|<[\\w\\s,:+.?*\\[\\]]*>)*>";
    var FUNCTION = new RegExp(NOT_A_WORD + "[A-Za-z_][A-Za-z0-9_]*(?=\\s*(?:" + GENERICS + "\\s*)?\\()");
    var TYPE = new RegExp(NOT_A_WORD + "(?:[A-Z][A-Za-z0-9_]*[a-z][A-Za-z0-9_]*|[A-Z])\\b");
    var VARIABLE = new RegExp(NOT_A_WORD + "[A-Za-z_][A-Za-z0-9_]*\\b");

    function grizzly(hljs) {
        var NAMES = [
            // A member is never a word of the language: `x.type`, `T.min`.
            // After a type it is a variant, with or without data, and a type
            // after anything else but `self`: `Command.On`, `gauge.Level`.
            { className: "variant", begin: /(?<=(?:\b[A-Z][A-Za-z0-9_]*|>)\s*\.\s*)[A-Z][A-Za-z0-9_]*/, relevance: 0 },
            { className: "typename", begin: /(?<=(?<!\bself\s*)\.\s*)(?:[A-Z][A-Za-z0-9_]*[a-z][A-Za-z0-9_]*|[A-Z])\b/, relevance: 0 },
            { className: "title", begin: /(?<=\.\s*)[A-Za-z_][A-Za-z0-9_]*(?=\s*\()/, relevance: 0 },
            { className: "variable", begin: /(?<=\.\s*)[A-Za-z_][A-Za-z0-9_]*/, relevance: 0 },
            { className: "title", begin: FUNCTION, relevance: 0 },
            { className: "typename", begin: TYPE, relevance: 0 },
            { className: "variable", begin: VARIABLE, relevance: 0 }
        ];
        var NUMBER = {
            className: "number",
            variants: [
                { begin: /\b0x[0-9A-Fa-f_]+\b/ },
                { begin: /\b0b[01_]+\b/ },
                { begin: /\b[0-9][0-9_]*\.[0-9][0-9_]*\b/ },
                { begin: /\b[0-9][0-9_]*\b/ }
            ]
        };
        var INTERPOLATION = {
            begin: /\{(?=[^"{}]*\})/,
            end: /\}/,
            keywords: KEYWORDS,
            contains: [{ className: "subst", begin: /:[^}"]*(?=\})/ }, NUMBER].concat(NAMES)
        };
        var ATTRIBUTE = { className: "meta", begin: /@[a-z_][A-Za-z0-9_]*/ };
        var STRING = {
            className: "string",
            begin: /"/,
            end: /"/,
            illegal: /\n/,
            contains: [
                { className: "escape", begin: /\\[ntr0\\'"]/ },
                { className: "subst", begin: /\{(?::[^}"]*)?\}/ },
                INTERPOLATION
            ]
        };
        var CHARACTER = { className: "string", begin: /'(?:\\.|[^'\\])'/ };
        var COMMENTS = [hljs.C_LINE_COMMENT_MODE, hljs.C_BLOCK_COMMENT_MODE];
        // The body of an enum: a name at the start of a line, or after `{` or
        // `,`, is a variant. What is inside parentheses, generic arguments and
        // the body of a method is colored as anywhere else.
        function group(begin, end) {
            var mode = { begin: begin, end: end, keywords: KEYWORDS, relevance: 0 };
            mode.contains = COMMENTS.concat([STRING, CHARACTER, ATTRIBUTE, NUMBER, "self"], NAMES);
            return mode;
        }
        var ENUM = {
            begin: /\benum\b(?=[^;{}]*\{)/,
            end: /\{/,
            returnBegin: true,
            keywords: KEYWORDS,
            relevance: 0,
            contains: COMMENTS.concat(NAMES),
            starts: {
                end: /\}/,
                keywords: KEYWORDS,
                relevance: 0,
                contains: COMMENTS.concat([
                    {
                        className: "variant",
                        begin: /(?<=[{,]\s*|^[ \t]*)[A-Za-z_][A-Za-z0-9_]*(?=\s*(?:[(,=}]|$|\/[\/*]))/,
                        relevance: 0
                    },
                    group(/\(/, /\)/), group(/\{/, /\}/), group(/</, />/),
                    STRING, CHARACTER, ATTRIBUTE, NUMBER
                ], NAMES)
            }
        };
        return {
            name: "Grizzly",
            aliases: ["grz"],
            keywords: KEYWORDS,
            contains: [
                hljs.C_LINE_COMMENT_MODE,
                hljs.C_BLOCK_COMMENT_MODE,
                // The module of an import is green, like a namespace.
                { className: "namespace", begin: /(?<=\bimport\s+)[A-Za-z_][A-Za-z0-9_.]*/ },
                ENUM, ATTRIBUTE, STRING, CHARACTER,
                NUMBER
            ].concat(NAMES)
        };
    }

    function highlight() {
        if (typeof hljs === "undefined") { return; }
        if (!hljs.getLanguage("grizzly")) { hljs.registerLanguage("grizzly", grizzly); }
        var blocks = document.querySelectorAll("code.grizzly");
        Array.prototype.forEach.call(blocks, function (block) {
            block.innerHTML = hljs.highlight("grizzly", block.textContent, true).value;
            block.classList.add("hljs");
        });
    }

    highlight();
})();
