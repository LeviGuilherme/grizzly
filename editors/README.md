# Editor support

`grizzly.tmLanguage.json` is the TextMate grammar of Grizzly (scope `source.grizzly`, files `.grz`). It is the single source of the editor colors and covers the whole language of the book.

| Editor | How |
| --- | --- |
| VS Code, VSCodium, Cursor | Install the extension: `grizzly-<version>.vsix` from a release (see `vscode/README.md`) |
| Sublime Text | Copy `grizzly.tmLanguage.json` into `Packages/User/` (**Preferences > Browse Packages**) |
| JetBrains IDEs | **Settings > Editor > TextMate Bundles > +**, and choose a folder that holds `grizzly.tmLanguage.json` |

Neovim, Zed and Helix need a Tree-sitter grammar, which is planned separately.

## Changing the grammar

1. Edit `grizzly.tmLanguage.json`. A new keyword goes in `docs/grammar/grizzly.lark` first, then here and in `docs/theme/grizzly-highlight.js` (the book): `python docs/tools/check_highlighting.py` fails until the three agree.
2. Run the scope snapshots: `cd editors/vscode && npm ci && npm test`. When a difference is intended, review it and run `npm test -- --update`.
3. Add a line to `test/samples/` for any new kind of token.
