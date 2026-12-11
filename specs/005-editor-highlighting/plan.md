# Implementation Plan: Syntax highlighting in editors and in the book

**Branch**: `feat/005-editor-highlighting` | **Date**: 2026-12-10 | **Spec**: `specs/005-editor-highlighting/spec.md`

## Summary

One TextMate grammar colors Grizzly in VS Code and other TextMate editors; a VS Code extension packages it and every release attaches the `.vsix`. The book's Grizzly blocks are fenced as `grizzly`, and a small highlight.js definition colors them. A check keeps the keyword lists of the three in step with `docs/grammar/grizzly.lark`, and a snapshot test runs the grammar through the real TextMate engine.

## Technical Context

**Language/Version**: JSON (TextMate grammar, extension manifest), JavaScript (highlight.js definition, test runner on Node 20+), Python 3.12 (book tools)
**Primary Dependencies**: test and packaging only, never shipped in the compiler: `vscode-textmate` and `vscode-oniguruma` (test), `@vscode/vsce` (packaging), pinned in `editors/vscode/package-lock.json`
**Testing**: `node editors/test/run.mjs` (scope snapshots), `python docs/tools/check_highlighting.py` (keyword sync), `check_grammar.py` and `extract_cases.py` (book blocks unchanged)
**Target Platform**: VS Code 1.80+ and editors built on it; TextMate-compatible editors; the book in the browser
**Constraints**: the compiler crate gains no dependency; the book still builds offline from the same tools

## Constitution Check

| Principle | How the plan meets it |
| --- | --- |
| I. Design | Colors are data (a grammar), outside the compiler; the language's word list keeps one source, the `.lark` grammar, and a check compares the copies |
| II. Simplicity First | No language server and no extension code: the extension is a manifest; highlight.js gets one short definition |
| III. Architecture Style: pipeline | The compiler is untouched |
| IV. Development Cycle | Snapshot samples and the sync check are written before the grammar |
| Architecture decisions | No new ADR; ADR-0006 (one release per stage): the owner placed it in v0.1.0 |

## Project Structure

```text
editors/
├── README.md                     # how to use the grammar in each editor
├── grizzly.tmLanguage.json       # the grammar (source of truth for editors)
├── test/
│   ├── run.mjs                   # tokenizes samples, compares with snapshots
│   ├── samples/*.grz             # small programs covering every token class
│   └── snapshots/*.txt           # expected scopes, one token per line
└── vscode/
    ├── package.json              # extension manifest, version from Cargo.toml
    ├── package-lock.json
    ├── language-configuration.json
    ├── README.md, LICENSE, PUBLISHING.md
    └── syntaxes/                 # filled with the grammar at packaging time
docs/theme/grizzly-highlight.js   # highlight.js language `grizzly`
docs/tools/check_highlighting.py  # keyword sync check
```

## Design

- **Grammar scopes** follow TextMate conventions so every theme colors them: `comment.line.double-slash`, `comment.block`, `keyword.control`, `keyword.other`/`storage.modifier` for declarations, `storage.type` for `struct enum type interface extend pool fn`, `support.type.primitive` for basic types, `constant.language` for `true false none`, `support.function.builtin` for `assert panic wrap sat checked some ok err`, `entity.name.function`, `entity.name.type`, `entity.other.attribute-name` for `@name`, `constant.numeric.*`, `string.quoted.double` with `constant.character.escape` and `meta.interpolation` (inner tokens re-enter the expression rules), `string.quoted.single`, `keyword.operator.*`, `variable.language.self` for `Self`.
- **Members**: after `.`, a name is `variable.other.member` or `entity.name.function.member`, so `x.type` is never a keyword.
- **highlight.js**: `docs/theme/grizzly-highlight.js` calls `hljs.registerLanguage("grizzly", ...)` with keywords, types, literals and built-ins; a name followed by `(` is a function unless it is a word of the language.
- **Book blocks**: a one-off script retags the 462 Grizzly blocks as `c,grizzly`; the seven blocks of real C (Chapters 1, 8, 10, 22, 24, 29, Appendix F) stay `c`. The `c` part matters: `mdbook-xgettext` extracts comments and strings only from code in a language it knows, so a plain `grizzly` fence would turn 183 blocks into whole untranslated messages. `check_grammar.py` reads `c,grizzly` blocks and drops its C heuristic; `extract_cases.py` still counts `c` blocks so the case names do not change.
- **Book colors**: mdBook colors every block as C before the additional scripts run; `grizzly-highlight.js` then replaces the content of `code.grizzly` blocks with `hljs.highlight("grizzly", ...)` (highlight.js 10.1, bundled by mdBook 0.5).
- **Version**: `editors/vscode/package.json` carries the product version; the release workflow writes it from the tag before packaging, and `devops.version_files` gains the manifest so `bump` keeps both in step.

## Tests

- Snapshot test (FR-010) with samples for every edge case of the spec.
- `check_highlighting.py` (FR-009) in the book workflow, with the grammar check.
- The book's extracted cases must stay byte-identical (`extract_cases.py --check`).
- Manual test MT-EDIT-001: install the release `.vsix` in VS Code and open the book's hailstone.

## CI and release

- `ci.yml`: a job `editors` on Ubuntu: `npm ci` in `editors/vscode`, the snapshot test, `vsce package`.
- `book.yml`: runs `check_highlighting.py`.
- `release.yml`: a job packages the `.vsix` and adds it to the release and to `SHA256SUMS`.

## Rollback

Revert the pull request: the compiler is not touched, and the book falls back to C colors after the fences are reverted with it.
