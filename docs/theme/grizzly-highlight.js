// Colors the book's Grizzly code blocks with the highlight.js that mdBook
// bundles. The blocks are fenced as `c,grizzly`: the translation tools extract
// their comments and strings as C, and mdBook gives them the class `grizzly`.
// mdBook has already colored them as C when this script runs, so they are
// colored again here, as Grizzly.
// The word lists must match docs/grammar/grizzly.lark and
// editors/grizzly.tmLanguage.json: docs/tools/check_highlighting.py checks them.
(function () {
    "use strict";

    var KEYWORDS = {
        keyword: "import as pub const struct enum type interface extend pool fn ref dyn where from unsafe " +
            "if else while for in by rev break continue return switch case default select try defer " +
            "some ok err is Self auto",
        literal: "true false none",
        type: "void bool i8 i16 i32 i64 u8 u16 u32 u64 usize f32 f64 str",
        built_in: "assert panic wrap sat checked"
    };

    // A name followed by `(` is a function, unless it is a word of the language.
    var WORDS = [KEYWORDS.keyword, KEYWORDS.literal, KEYWORDS.type, KEYWORDS.built_in].join(" ").split(" ");
    var FUNCTION = new RegExp("\\b(?!(?:" + WORDS.join("|") + ")\\b)[a-z_][A-Za-z0-9_]*(?=\\s*\\()");

    function grizzly(hljs) {
        var ESCAPE = { className: "symbol", begin: /\\[ntr0\\'"]/ };
        var INTERPOLATION = {
            className: "subst",
            begin: /\{(?=[^"{}]*\})/,
            end: /\}/,
            keywords: KEYWORDS,
            contains: [
                { className: "symbol", begin: /:[^}"]*(?=\})/ },
                { className: "number", begin: /\b[0-9][0-9_]*\b/ }
            ]
        };
        return {
            name: "Grizzly",
            aliases: ["grz"],
            keywords: KEYWORDS,
            contains: [
                hljs.C_LINE_COMMENT_MODE,
                hljs.C_BLOCK_COMMENT_MODE,
                { className: "meta", begin: /@[a-z_][A-Za-z0-9_]*/ },
                {
                    className: "string",
                    begin: /"/,
                    end: /"/,
                    illegal: /\n/,
                    contains: [ESCAPE, { className: "subst", begin: /\{(?::[^}"]*)?\}/ }, INTERPOLATION]
                },
                { className: "string", begin: /'(?:\\.|[^'\\])'/ },
                {
                    className: "number",
                    variants: [
                        { begin: /\b0x[0-9A-Fa-f_]+\b/ },
                        { begin: /\b0b[01_]+\b/ },
                        { begin: /\b[0-9][0-9_]*\.[0-9][0-9_]*\b/ },
                        { begin: /\b[0-9][0-9_]*\b/ }
                    ]
                },
                // A member is never a keyword: `x.type`, `T.min`.
                { begin: /\.\s*[A-Za-z_][A-Za-z0-9_]*/, relevance: 0 },
                { className: "title", begin: FUNCTION },
                { className: "type", begin: /\b[A-Z][a-z][A-Za-z0-9_]*\b/ }
            ]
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
