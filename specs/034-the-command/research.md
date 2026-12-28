# Research: The command

**R1. The path from the system.** Linux gives the link `/proc/self/exe`, with ` (deleted)` at the end when the file is gone. A file may have that name by itself: a program called `a (deleted)` gives `a (deleted) (deleted)` after it is removed (tried on 2026-12-27). So the text is not cut: the path is accepted when it names the same file (device and number) as `/proc/self/exe`, and is `NotFound` otherwise. macOS gives `_NSGetExecutablePath`, which may hold links, followed by `realpath`. Windows gives `GetModuleFileNameW`, then `GetFinalPathNameByHandleW` for the links, and UTF-16 with a half pair is `NotText`.

**R2. Where the text lives.** A fixed place of the program, filled once. Several tasks may ask at the same time, so the first one that finishes publishes the answer and the others read it. Asking again at each call would write over a text that another task still reads.

**R3. Which error a wrong version is.** `E0306` is a field or a value that is not valid; here both are, and only the command is the wrong one. A code of its own, `E0310`, lets the editor and `grizzly help E0310` say what to do. The field is read before the other ones, straight from the tables, so a newer project file does not show errors of fields.

**R4. Where the hash comes from.** On Linux and macOS the archive is made by the release, which publishes `SHA256SUMS`: `install.sh` reads it from the release, and `grizzly toolchain` does the same with the release of its own version. Written in the compiler, the hash would force the archive to be ready before the compiler is built. On Windows the archive is LLVM-MinGW, pinned in `installer/windows/grizzly.iss`; the compiler has the same name and hash, and a test compares the two files.

**R5. Tools for the download.** ADR-0002 leaves no HTTP client nor `xz` in the crate. `curl` comes with Windows and macOS, and Linux has `curl` or `wget`, which `install.sh` already asks for. `tar` reads `.tar.xz` on Linux with `xz`, on macOS alone, and the one of Windows reads `.zip`. They are called with lists of arguments, never by a shell, and on Windows by their full path in the system's folder. The SHA-256 is the one the crate has (`src/sha256.rs`).

**R6. Sizes on v0.6.0.** 105 MB on Linux, 68 MB on macOS and 182 MB on Windows, which `grizzly` says before it asks.

**R7. GCC.** The job `test-gcc` of the CI runs the whole suite with GCC on Linux with `CC=gcc`. On macOS `gcc` and `cc` are Apple's Clang, found before as `clang`. On Windows the GCC of MinGW may work and is not tested. The stacks of the tasks come from `-fstack-usage`, which GCC has.
