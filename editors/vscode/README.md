# Grizzly for Visual Studio Code

Syntax highlighting for [Grizzly](https://github.com/LeviGuilherme/grizzly), a systems programming language with the syntax of C and safety checked at compile time.

- Colors keywords, types, numbers, strings with `{...}` interpolation, characters, comments and attributes such as `@test` in `.grz` files.
- `.grz` files show the Grizzly icon in the explorer and in the tabs, with any file icon theme that does not define its own.
- `Ctrl+/` comments a line with `//`; brackets and quotes close on their own.
- Breakpoints can be set in `.grz` files. The compiler writes debug information that points at the Grizzly lines, so a C/C++ debugger stops on them: with [CodeLLDB](https://marketplace.visualstudio.com/items?itemName=vadimcn.vscode-lldb), a launch configuration of type `lldb` with `"program"` set to the built executable is enough.

Works in VS Code and in editors built on it, such as VSCodium and Cursor.

The book, *The Grizzly Language*, is at <https://leviguilherme.github.io/grizzly/>.

## Install from a release

Every Grizzly release attaches `grizzly-<version>.vsix`. Download it, then run `code --install-extension grizzly-<version>.vsix`, or use **Extensions > ... > Install from VSIX**.
