# Contract: commands

| Command | Effect | Exit code |
| --- | --- | --- |
| `grizzly new <name> [--lib] [--container]` | creates `<name>/` with the layout of Chapter 14; `git init` unless inside a repository | 0, or 1 when the folder exists and is not empty |
| `grizzly add <name> --path <p>` | adds or replaces `<name> = { path = "<p>" }`, updates the lock | 0, or 1 with `E0307` |
| `grizzly add <name> --git <url> [--version <v>]` | adds the entry; without `--version`, the newest tag's `X.Y`; locks it | 0, or 1 with `E0307`/`E0308` |
| `grizzly remove <name>` | removes the entry and its lock entry | 0, or 1 when absent |
| `grizzly update [<name>]` | chooses versions again within the requirements, rewrites the lock | 0, or 1 |
| `grizzly vendor` | copies every locked dependency into `vendor/<name>/` | 0, or 1 |
| `grizzly build` / `run` / `check` / `test` in a package | read the project file and the lock, write into `build/` | as today |

Without a project file, every command behaves as today. A package is found by looking for `grizzly.toml` in the folder given, or in the current folder and its parents when none is given.
