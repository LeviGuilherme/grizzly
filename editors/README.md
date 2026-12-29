# Editor support

`grizzly.tmLanguage.json` is the TextMate grammar of Grizzly (scope `source.grizzly`, files `.grz`), the source of the colors in the editors that read TextMate grammars. `tree-sitter/` is the Tree-sitter grammar, for the editors that parse with Tree-sitter. Both cover the whole language of the book. `skill/grizzly/` is the skill for writing Grizzly, in the open `SKILL.md` format, generated from the book by `docs/tools/skill.py` (never edited by hand; `--check` runs in CI) and attached to each release as `grizzly-skill-<version>.zip`.

| Editor | How |
| --- | --- |
| VS Code, VSCodium, Cursor | Install the extension: `grizzly-<version>.vsix` from a release (see `vscode/README.md`) |
| Sublime Text | Copy `grizzly.tmLanguage.json` into `Packages/User/` (**Preferences > Browse Packages**) |
| JetBrains IDEs | **Settings > Editor > TextMate Bundles > +**, and choose a folder that holds `grizzly.tmLanguage.json` |
| Neovim, Helix, Zed and other Tree-sitter editors | Point the editor to `editors/tree-sitter` (see `tree-sitter/README.md`) |

## Changing the grammar

1. Edit `grizzly.tmLanguage.json`. A new keyword goes in `docs/grammar/grizzly.lark` first, then here, in `tree-sitter/queries/highlights.scm` and in `docs/theme/grizzly-highlight.js` (the book): `python docs/tools/check_highlighting.py` fails until the four agree. A change to the syntax also goes in `tree-sitter/grammar.js` (see `tree-sitter/README.md`).
2. Run the scope snapshots: `cd editors/vscode && npm ci && npm test`. When a difference is intended, review it and run `npm test -- --update`.
3. Add a line to `test/samples/` for any new kind of token.

## Colors

The grammar uses the scope names that make a theme color Grizzly like C# in VS Code: keywords and basic types blue (`storage.type`, `storage.modifier`), control flow and `import` pink (`keyword.control`), variables light blue (`variable.other.readwrite`), functions yellow, the variants of an enum bright blue (`variable.other.enummember`), type names, modules and attributes green (`entity.name.type`, `entity.name.namespace`), numbers light green and strings orange. To see the scope of a token, run **Developer: Inspect Editor Tokens and Scopes** in VS Code. To change a color only on your machine, use `editor.tokenColorCustomizations` in your settings:

```json
"editor.tokenColorCustomizations": {
  "textMateRules": [
    { "scope": "storage.type.built-in.primitive.grizzly", "settings": { "foreground": "#4EC9B0" } }
  ]
}
```
