---
title: Editor Support
summary: The TextMate and Tree-sitter grammars, the VS Code extension with its language client, the book's highlighter and the skill for writing Grizzly.
code: [editors, docs/theme/grizzly-highlight.js, docs/tools/check_highlighting.py, docs/tools/check_tree_sitter.py, docs/tools/skill.py]
---

# Editor Support

The TextMate and Tree-sitter grammars, the VS Code extension with its language client, the book's highlighter and the skill for writing Grizzly.

## Responsibilities

Coloring Grizzly the same way wherever people read or write it, in editors and in the book; connecting VS Code to `grizzly lsp` and the debuggers ([tools](tools.md)); and describing the language, from the book, in a skill. The language server itself is the compiler ([ADR-0034](../adr/0034-the-language-server-is-the-compiler-and-the-debuggers-show-g.md)).

## Structure

| Path | What lives there |
| --- | --- |
| `editors/grizzly.tmLanguage.json` | The TextMate grammar (scope `source.grizzly`): the single source of the editor colors |
| `editors/vscode/` | The VS Code extension: manifest, language configuration, icon; it copies the grammar at packaging time; `extension.js` starts `grizzly lsp` through `vscode-languageclient` (setting `grizzly.path`) and adds the debugger scripts to the CodeLLDB and C/C++ debug configurations; the manifest's `configurationDefaults` make the extension the formatter of `.grz` files and format them on save, format the new line on Enter (`editor.formatOnType`), and turn off the suggestions VS Code takes from the words of the file: where the server offers nothing, as at the name of a declaration, they would take the Tab that goes to the next part of a structure |
| `editors/tree-sitter/` | The Tree-sitter grammar, written from `docs/grammar/grizzly.lark`, its highlight queries, tests and the generated parser, committed |
| `editors/skill/grizzly/` | The skill for writing Grizzly (`SKILL.md` and `references/`), written by `docs/tools/skill.py` from the book in English |
| `editors/test/` | Samples and the scope snapshots they must produce; `lsp.mjs` drives the server with the extension's client library |
| `docs/theme/grizzly-highlight.js` | The book's highlight.js definition, a smaller copy of the same word lists |
| `docs/theme/grizzly-code.css` | The book's code colors, matching the extension in VS Code's Light+ and Dark+ themes |
| `docs/tools/check_highlighting.py` | Checks that the highlighters (TextMate, Tree-sitter, the book) know exactly the words of the language (tests in `test_check_highlighting.py`) |
| `docs/tools/check_tree_sitter.py` | Parses every code block of the book with the Tree-sitter grammar |

## Behavior

- The words of the language come from `docs/grammar/grizzly.lark` (keywords) and Appendix A (basic types, built-in functions); `check_highlighting.py` fails when a highlighter misses one or has one more. It finds the two sections of Appendix A by their headings, with or without a fixed id, and says which one is missing; `docs/tools/test_check_highlighting.py` tests what it reads.
- A variant has one color, that of an enum member, with or without data, where it is declared and where it is used (`Command.On`, `Command.Level(50)`): writing `Level(50)` builds a value and runs nothing, so it is not colored as a function. The color of a function is for functions: inside a `struct`, `enum`, `interface` or `extend`, a name before `(` that is not a variant is a method whatever its first letter, with or without generic parameters. To tell them apart the TextMate grammar follows the body of each declaration, and the book's highlighter the body of an `enum`.
- `is` is a word, so it has the color of `some` and of C#'s `is`: its scope is `keyword.operator.expression.is`, because themes color the rest of `keyword.operator` as symbols.
- An attribute has one color, `@` included (`@test`, `@export`): the scope `entity.name.type.attribute` covers the whole of it, because the default themes of VS Code give no color to the punctuation of an attribute. The book and the Tree-sitter grammar read the `@` and the name as one piece.
- Without the types of the program, a name with a capital after a dot is read by the convention of the book: after a type it is a variant, after `self` and before `(` a method, and after anything else the type of a module (`gauge.Level(20)`). A type name before `(` is a conversion and keeps the color of a type in the editor; the book colors it as a function.
- The Tree-sitter grammar reads the book's pieces as well as whole files: a file is a list of items, statements and `case` arms. CI (job `tree-sitter`) installs the pinned `tree-sitter-cli`, generates the parser again and fails on a difference with `src/`, runs `tree-sitter test` and parses every code block of the book; a tree with an `ERROR` or `MISSING` node fails, except in a block the book marks as not compiling.
- `docs/tools/skill.py` writes `SKILL.md` (the loop of `check --format json`, `help`, `fix` and `test`, and the subcommands of Chapter 34) and `references/` (the summary of each chapter, Chapter 34 and the appendices), all from the English catalog `docs/po/en.po`. It takes the chapters from the table of contents, where each is listed under its part with its number before its title, and the summary from the heading `## Resumo`, with or without a fixed id; a table of contents with no chapter, and a text with no English, stop it with a message. `docs/tools/test_skill.py` tests what it reads; `--check` runs in CI, and `package.yml` zips the folder as `grizzly-skill-<tag>.zip` for the release.
- `npm test` in `editors/vscode` tokenizes the samples with `vscode-textmate` and Oniguruma, the engine of VS Code, and compares every token's scopes with `editors/test/snapshots/`; then `editors/test/lsp.mjs` starts the compiler named by `GRIZZLY_BIN` as the server and checks its answers.
- The extension's version is the product version: `editors/vscode/package.json` is in `devops.version_files`, and the release refuses a tag that does not match it.
- CI (`ci.yml`, job `editors`) runs both checks and packages the extension; `release.yml` attaches `grizzly-<tag>.vsix` to every release. Publishing to the extension stores is manual (`editors/vscode/PUBLISHING.md`).

## Interfaces

The grammar's scope names follow TextMate conventions so every color theme colors them; the book uses the class names of the highlight.js that mdBook bundles.

## Decisions

- The highlighting: no ADR; the plan is `docs/plans/editor-highlighting.md`, with the decisions in `specs/005-editor-highlighting/spec.md`.
- [ADR-0034](../adr/0034-the-language-server-is-the-compiler-and-the-debuggers-show-g.md): the extension's client starts the language server, which is the compiler.
- The Tree-sitter grammar and the skill: R7 and R8 of `specs/020-diagnostics-and-tools/research.md`.
- [ADR-0039](../adr/0039-a-function-as-a-value-is-two-addresses-and-a-closure-is-a-st.md) and [ADR-0041](../adr/0041-a-letter-is-a-rune-a-basic-type-that-is-always-a-valid-code.md): functions, closures and letters in the debuggers and in completion.
