---
title: Editor Support
summary: The TextMate grammar, the VS Code extension and the book's highlighter that color Grizzly code.
code: [editors, docs/theme/grizzly-highlight.js, docs/tools/check_highlighting.py]
---

# Editor Support

The TextMate grammar, the VS Code extension and the book's highlighter that color Grizzly code.

## Responsibilities

Coloring Grizzly the same way wherever people read or write it: in editors and in the book. Semantic colors (whether a name is a variable or a type) are not here: they will come from `grizzly lsp`.

## Structure

| Path | What lives there |
| --- | --- |
| `editors/grizzly.tmLanguage.json` | The TextMate grammar (scope `source.grizzly`): the single source of the editor colors |
| `editors/vscode/` | The VS Code extension: manifest, language configuration, icon; it copies the grammar at packaging time |
| `editors/test/` | Samples and the scope snapshots they must produce |
| `docs/theme/grizzly-highlight.js` | The book's highlight.js definition, a smaller copy of the same word lists |
| `docs/theme/grizzly-code.css` | The book's code colors, matching the extension in VS Code's Light+ and Dark+ themes |
| `docs/tools/check_highlighting.py` | Checks that both highlighters know exactly the words of the language |

## Behavior

- The words of the language come from `docs/grammar/grizzly.lark` (keywords) and Appendix A (basic types, built-in functions); `check_highlighting.py` fails when a highlighter misses one or has one more.
- `npm test` in `editors/vscode` tokenizes the samples with `vscode-textmate` and Oniguruma, the engine of VS Code, and compares every token's scopes with `editors/test/snapshots/`.
- The extension's version is the product version: `editors/vscode/package.json` is in `devops.version_files`, and the release refuses a tag that does not match it.
- CI (`ci.yml`, job `editors`) runs both checks and packages the extension; `release.yml` attaches `grizzly-<tag>.vsix` to every release. Publishing to the extension stores is manual (`editors/vscode/PUBLISHING.md`).

## Interfaces

The grammar's scope names follow TextMate conventions so every color theme colors them; the book uses the class names of the highlight.js that mdBook bundles.

## Decisions

No ADR: the plan is `docs/plans/editor-highlighting.md`, with the decisions in `specs/005-editor-highlighting/spec.md`.
