# Grizzly for Visual Studio Code

Highlighting and the language server for [Grizzly](https://github.com/LeviGuilherme/grizzly), a systems programming language with the syntax of C and safety checked at compile time.

- Starts `grizzly lsp`, the compiler's own language server: errors as you type, with the messages of the build; completion of names and of the members after `.`; the structure of `if`, `while`, `for`, `switch`, `struct` and the others, written with Tab, with the cursor on the first part to fill and Tab going to the next; in a `switch` over an enum, a `case` for each variant left; the cursor, after Enter, in the column where `grizzly fmt` has the line; go to definition; the type of a name on hover, with its `///` documentation; rename; the fixes of `grizzly fix` as quick fixes; and formatting with `grizzly fmt`. The setting `grizzly.path` names the `grizzly` command; empty, it is found on the `PATH`. When the server cannot start, a warning says so and the colors still work.
- Formats a `.grz` file with `grizzly fmt` every time you save it; a file with a syntax error is saved as it is. To turn it off, put this in your `settings.json` (the general `editor.formatOnSave` does not reach `.grz` files, because the extension sets it for the language):

  ```json
  "[grizzly]": {
    "editor.formatOnSave": false
  }
  ```

- Colors keywords, types, numbers, strings with `{...}` interpolation, characters, comments and attributes such as `@test` in `.grz` files.
- `.grz` files show the Grizzly icon in the explorer and in the tabs, with any file icon theme that does not define its own.
- `Ctrl+/` comments a line with `//`; brackets and quotes close on their own.
- Breakpoints can be set in `.grz` files. The compiler writes debug information that points at the Grizzly lines, so a C/C++ debugger stops on them: with [CodeLLDB](https://marketplace.visualstudio.com/items?itemName=vadimcn.vscode-lldb), a launch configuration of type `lldb` with `"program"` set to the built executable is enough.

Works in VS Code and in editors built on it, such as VSCodium and Cursor.

The book, *The Grizzly Language*, is at <https://leviguilherme.github.io/grizzly/>.

## Install from a release

Every Grizzly release attaches `grizzly-<version>.vsix`. Download it, then run `code --install-extension grizzly-<version>.vsix`, or use **Extensions > ... > Install from VSIX**.
