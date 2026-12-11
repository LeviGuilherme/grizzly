# Feature Specification: Syntax highlighting in editors and in the book

**Feature Branch**: `feat/005-editor-highlighting`

**Created**: 2026-12-10

**Status**: Implemented

**Input**: The owner asks how to color the language in editors. Backlog item FEAT-056, release v0.1.0 (moved from v0.2.0 by the owner on 2026-12-10, to ship in the same candidate as the installer changes). A Tree-sitter grammar is FEAT-057 (v0.5.0) and semantic colors come with `grizzly lsp` (FEAT-028); both are out of scope here.

## Clarifications

### Session 2026-12-10

Defaults proposed to the owner; confirmed or changed at plan approval:

- Q1. One TextMate grammar, `editors/grizzly.tmLanguage.json`, is the single source of the editor colors. It covers the whole language of the book (all chapters and appendices), not only what the compiler accepts today, so the colors do not change at every stage. → FR-001, FR-002
- Q2. A VS Code extension in `editors/vscode/` uses that grammar and adds the language configuration (comments, brackets, auto-closing pairs, indentation). It works in VS Code and in editors built on it (Cursor, VSCodium). → FR-004
- Q3. Every release attaches the extension as `grizzly-<version>.vsix`. Publishing to the Visual Studio Marketplace and Open VSX needs a publisher account and a token owned by the owner, so it is a manual step first, documented in `editors/vscode/PUBLISHING.md`, and automated later only if the owner adds the tokens as secrets. → FR-005, FR-006
- Q4. The book's Grizzly code blocks are fenced as `c,grizzly` instead of `c`; blocks of real C stay `c`. The `c` part keeps the translation tools extracting comments and strings from the code, as today (a plain `grizzly` fence would turn every block into one untranslated message); mdBook gives the blocks the class `grizzly`, and a highlight.js definition loaded by the book colors them in every language of the book. → FR-007, FR-008
- Q5. One check keeps the three lists in step: the keywords of `docs/grammar/grizzly.lark`, the TextMate grammar and the highlight.js definition. It runs in CI with the book. → FR-009
- Q6. Inside a string, `{expr}` (interpolation in `io.println`) and escapes are colored apart from the text. → FR-003

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Grizzly code is colored in VS Code (Priority: P1)

**Why this priority**: It is where most people will write Grizzly first, and the extension also serves Cursor and VSCodium.

**Independent Test**: Install the `.vsix` from a release, open `hailstone.grz`: keywords, types, numbers, strings, comments and attributes have distinct colors; `Ctrl+/` comments a line with `//`.

**Acceptance Scenarios**:

1. **Given** the extension installed, **When** a `.grz` file is opened, **Then** VS Code selects the language Grizzly and colors it.
2. **Given** a line `u16 sum = 0x1F_FF; // total`, **Then** `u16` is a type, `0x1F_FF` a number and `// total` a comment.
3. **Given** `io.println("{reading.place}: {reading.value}");`, **Then** the two `{...}` parts are colored as embedded expressions, not as plain text.
4. **Given** `@bits(0, 4) u8 mode;`, **Then** `@bits` is colored as an attribute.

### User Story 2 - The book's code is colored (Priority: P1)

**Independent Test**: Open any chapter of the published book in any of its four languages: Grizzly blocks are colored with Grizzly's keywords, and C blocks still as C.

**Acceptance Scenarios**:

1. **Given** a chapter with Grizzly code, **When** it is shown, **Then** `pub`, `ref`, `none`, `try` and `@test` are colored as keywords or attributes, which the C highlighter does not do today.
2. **Given** Appendix F, which shows C and Grizzly side by side, **Then** the C block is colored as C and the Grizzly one as Grizzly.

### User Story 3 - Other TextMate editors use the same grammar (Priority: P3)

**Acceptance Scenarios**:

1. **Given** Sublime Text or a JetBrains IDE with TextMate bundles, **When** the person adds `editors/grizzly.tmLanguage.json` as described in `editors/README.md`, **Then** `.grz` files are colored.

### Edge Cases

- `rev`, `by` and `in` are keywords only as words: `reverse`, `bytes` and `index` are plain names.
- `0..10` is a range, not a float; `1.5` is a float; `40_000` keeps its separators inside one number.
- `/* ... */` comments may span lines; a `//` inside a string is not a comment.
- `'\n'` and `'{'` are character literals; `{` inside a character literal is not interpolation.
- `T.min`, `.bit()` and other members are colored as members, not as keywords, even when named like one (`x.type`).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: `editors/grizzly.tmLanguage.json` (scope `source.grizzly`, file type `grz`) colors comments, keywords (declarations, control, values), the basic types, `Self`, attributes, numbers (decimal, hex, binary, with `_`, floats), strings, characters, escapes, operators, function names at calls and declarations, and type names (capitalized).
- **FR-002**: The keyword and type lists are those of Appendix A and of `docs/grammar/grizzly.lark`; attributes are `@` followed by a name (Appendix D).
- **FR-003**: Inside strings, escapes and `{...}` interpolations get their own scopes; `{}` alone (a positional slot) is colored as a placeholder.
- **FR-004**: `editors/vscode/` is a VS Code extension (no code, only contributions): language `grizzly`, extension `.grz`, the grammar, a language configuration, the Grizzly icon (`docs/brand/grizzly-icon.svg` rendered at 128 px) and a README in English. Its version is the product version from `Cargo.toml`.
- **FR-005**: `release.yml` packages the extension with `@vscode/vsce` and attaches `grizzly-<version>.vsix` to the release, listed in `SHA256SUMS`.
- **FR-006**: `editors/vscode/PUBLISHING.md` explains the one-time publisher setup and the publishing command for the Marketplace and Open VSX.
- **FR-007**: Grizzly blocks in `docs/src/` are fenced as `c,grizzly`; real C stays `c`. `check_grammar.py` and `extract_cases.py` read `c,grizzly` blocks; the extracted tests and the translation catalogs do not change.
- **FR-008**: `docs/theme/grizzly-highlight.js` registers `grizzly` in the book's highlight.js and colors the blocks with the class `grizzly`; it is listed in `book.toml`. The book's favicon is the Grizzly icon.
- **FR-009**: `docs/tools/check_highlighting.py` fails when a keyword of `grizzly.lark` is missing from the TextMate grammar or from the highlight.js definition, or when either has a keyword the grammar does not; it runs in the book workflow.
- **FR-010**: A test tokenizes the samples in `editors/test/` with the real TextMate engine (`vscode-textmate` with Oniguruma) and compares the scopes with expected snapshots, in CI.

### Key Entities

- **TextMate grammar**: the single source of editor colors.
- **highlight.js definition**: the book's colors; a smaller copy of the same lists.

## Success Criteria *(mandatory)*

- **SC-001**: Every Grizzly block in the book is colored as Grizzly in the four languages of the book.
- **SC-002**: The `.vsix` of a release installs in VS Code and colors the hello-world and hailstone of the book without errors.
- **SC-003**: Adding a keyword to `grizzly.lark` without updating the highlighters fails CI.

## Assumptions

- The owner creates the Marketplace publisher and the Open VSX namespace; until then, the `.vsix` from the release is installed with "Install from VSIX".
- The feature ships in v0.1.0-rc.3, tested with MT-EDIT-001.
