# Manual Tests

Curated manual test suite: one section per feature, each test describing how the software behaves **today**. Tests are edited in place when behavior changes and removed when they no longer apply. Only what cannot be automated is tested here: the acceptance suite (`tests/README.md`) and CI already check the language on Linux, macOS and Windows.

The owner does not run these tests (ADR-0030). The session that prepares a release candidate runs each one, in its sandbox, on a hosted runner through a workflow started on demand or in a simulator, and a test it cannot run anywhere is `Blocked` with the reason. A test a program can decide moves to the acceptance suite or to a workflow and leaves this file.

How to record a run: in each test of the current run, mark exactly one box of the `Result` line with `x` and, for `Fail` or `Blocked`, describe what happened in `Notes`. For `Pass`, `Notes` holds the evidence: the command and what it printed, the workflow run or the screenshot.

## Installer

### MT-INST-001: Install on Windows with the wizard and run a program

- **Covers**: `installer/windows/grizzly.iss`, the release's `setup.exe`
- **Prerequisites**: Windows 10 or 11 x64 with Portuguese as the display language and internet access, with or without another C compiler on the `PATH`; the candidate's `grizzly-<tag>-x86_64-windows-setup.exe` downloaded from its release page.
- **Steps**:
  1. Run the `setup.exe`. If SmartScreen appears, choose **Mais informações**, then **Executar assim mesmo**.
  2. Choose to install only for you, accept the license, keep the folder and keep "Adicionar o Grizzly ao PATH" checked; finish.
  3. Open a new terminal and run `grizzly --version`.
  4. Write `hello.grz` from the README's Quick Start and run `grizzly run hello.grz`.
- **Expected**:
  - `setup.exe` shows the Grizzly icon in Explorer, and the wizard shows the Grizzly logo on the welcome and finish pages and the icon at the top of the other pages.
  - The license page shows the license as formatted text, with bold headings and no Markdown marks such as `#`.
  - The wizard is in Portuguese, asks for no administrator rights, has "Compilador C Clang" checked on the tasks page even when the machine has another compiler, shows the download progress and ends without errors; the finish page says to open a new terminal and does not mention a missing C compiler.
  - `grizzly --version` prints the candidate's version and, on a second line, `C compiler:` with `Programs\Grizzly\toolchain\bin\clang.exe` and a Clang version.
  - The program prints `Olá, mundo!`.
  - Grizzly appears in Settings > Apps > Installed apps with the candidate's version.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-INST-004: Install on Windows without a C compiler: Clang is downloaded

- **Covers**: the `setup.exe`'s Clang task, the driver's toolchain lookup
- **Prerequisites**: Windows 10 or 11 x64 with no `clang`, `gcc` or `cc` on the `PATH` and no `CC` (a new user account or a virtual machine), with internet access; the candidate's `setup.exe`.
- **Steps**:
  1. Run the `setup.exe`; on the tasks page check that "Compilador C Clang" is already checked and "Adicionar também o Clang ao PATH" is not. Click "Compilador C Clang" twice: it unchecks and checks again, on its own; finish.
  2. Open a new terminal and run `grizzly run hello.grz` with the README's Quick Start program.
  3. Run `clang --version`.
- **Expected**:
  - The wizard shows the download progress, and the finish page says the Clang C compiler was installed with Grizzly.
  - The program prints `Olá, mundo!`.
  - `clang` is not found, because the PATH option was not checked.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-INST-005: Install Clang from the finish page

- **Covers**: the `setup.exe`'s finish page when there is no C compiler
- **Prerequisites**: the same machine as MT-INST-004, with Grizzly uninstalled; internet access.
- **Steps**:
  1. Run the `setup.exe` and uncheck "Compilador C Clang" on the tasks page; finish the installation.
  2. On the last page, read the text and keep "Baixar e instalar o compilador C Clang agora (recomendado)" checked; click **Concluir**.
  3. Open a new terminal and run `grizzly run hello.grz`.
- **Expected**:
  - The last page says no C compiler was found, shows the checked box and, below the text, the `winget` command as an alternative.
  - After **Concluir**, the installer shows the download progress, unpacks Clang and says it was installed, without opening any other window or terminal.
  - The program prints `Olá, mundo!`.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-INST-002: Uninstall on Windows

- **Covers**: the `setup.exe` uninstaller
- **Prerequisites**: Grizzly installed with MT-INST-001.
- **Steps**:
  1. In Settings > Apps > Installed apps, uninstall Grizzly.
  2. Open a new terminal and run `grizzly --version`.
- **Expected**:
  - Before uninstalling, Installed apps shows Grizzly with its icon.
  - `%LOCALAPPDATA%\Programs\Grizzly` is gone and Grizzly is no longer listed.
  - The terminal does not find `grizzly`; the user's `Path` no longer has the Grizzly folder.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-INST-003: Install on macOS with the one-line command

- **Covers**: `install.sh` against the published release
- **Prerequisites**: a Mac with Apple silicon and the Xcode command line tools; the candidate published.
- **Steps**:
  1. Run `curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/download/<tag>/install.sh | sh -s -- --version <tag>`.
  2. Open a new terminal, run `grizzly --version`, then `grizzly run hello.grz` with the README's Quick Start program.
- **Expected**:
  - The installer prints `checksum verified`, `installed Clang <version> in` the `.grizzly/toolchain` folder, and the installed version.
  - `grizzly --version` prints, on its second line, `C compiler:` with `.grizzly/toolchain/bin/clang` and `clang version` followed by the version the installer named.
  - The program prints `Olá, mundo!`; macOS shows no warning about the program's origin, neither for the program nor for Clang.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:


### MT-INST-006: Install on a Mac without the command line tools

- **Covers**: `install.sh` installing Apple's command line tools from the terminal
- **Prerequisites**: a Mac with Apple silicon without the command line tools (`xcode-select -p` fails), an administrator account, internet access; the candidate published.
- **Steps**:
  1. Run `curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/download/<tag>/install.sh | sh -s -- --version <tag>`.
  2. Answer Enter (yes) to "Install Apple's command line tools now (recommended)?" and type your password for `sudo`.
  3. Open a new terminal and run `grizzly run hello.grz`.
- **Expected**:
  - The installer installs Grizzly's Clang and then "Command Line Tools for Xcode" in the same terminal, without Apple's window.
  - The program prints `Olá, mundo!`.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-INST-008: Install on a Linux without the C library's development files

- **Covers**: `install.sh` installing the release's Clang on Linux and offering the C library's development files (ADR-0021)
- **Prerequisites**: a fresh Ubuntu or Debian x86_64 (a virtual machine, or `docker run -it ubuntu`) with neither GCC nor `libc6-dev` (`ls /usr/include/stdio.h` fails), `curl` and `xz-utils`, a user with `sudo` or root, internet access; the candidate published.
- **Steps**:
  1. Run `curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/download/<tag>/install.sh | sh -s -- --version <tag>`.
  2. Answer Enter (yes) to "Install the C library's development files now (recommended)?" and type your password for `sudo` if asked.
  3. Open a new terminal, run `grizzly --version`, then `grizzly run hello.grz` with the README's Quick Start program.
  4. Run `CC=clang-none grizzly run hello.grz`.
- **Expected**:
  - The installer prints `installed Clang <version> in` the `.grizzly/toolchain` folder, then runs `apt-get install -y libc6-dev`.
  - `grizzly --version` prints, on its second line, `.grizzly/toolchain/bin/clang` and `clang version` followed by the version the installer named.
  - The program prints `Olá, mundo!`, with no GCC on the machine.
  - With `CC` set, Grizzly prints `warning: CC is set; only the C compiler of the installation is supported` and then fails to run `clang-none`.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-INST-007: Install in MSYS2 or Git Bash on Windows

- **Covers**: `install.sh` in the Unix shells of Windows (ADR 0010)
- **Prerequisites**: Windows 10 or 11 x64 with MSYS2 (UCRT64 shell) or Git Bash; the candidate published.
- **Steps**:
  1. In the shell, run `curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/download/<tag>/install.sh | sh -s -- --version <tag>`. If it offers to install Clang, answer Enter (yes).
  2. Open a new window of the same shell, write `hello.grz` from the README's Quick Start and run `grizzly run hello.grz`, then `grz --version`.
  3. Run `curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/download/<tag>/install.sh | sh -s -- --uninstall` and open a new window of the shell.
- **Expected**:
  - The installer prints `checksum verified`, the installed version, a note that the PATH change reaches this kind of shell only, and the C compiler it found or installed (in MSYS2 through `pacman`, in Git Bash through `winget`).
  - The program prints `Olá, mundo!`, and `grz --version` prints the candidate's version.
  - After the uninstall, `~/.grizzly` is gone and the shell does not find `grizzly`.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

## Release archives

### MT-REL-001: Unpack a release archive and run the compiler on your system

- **Covers**: `.github/workflows/release.yml`, the published archives
- **Prerequisites**: a computer with Linux, macOS (Apple silicon) or Windows
- **Steps**:
  1. Open the release page of the version under test and download the archive for your system (`x86_64-linux`, `aarch64-macos` or `x86_64-windows`) and `SHA256SUMS`.
  2. Check the archive: `sha256sum -c SHA256SUMS --ignore-missing` (macOS: `shasum -a 256 -c SHA256SUMS --ignore-missing`; Windows PowerShell: compare `Get-FileHash <archive>` with the line in `SHA256SUMS`).
  3. Unpack it and run `./grizzly --version` and `./grz --version` from the unpacked folder.
- **Expected**:
  - The checksum matches.
  - The folder holds `grizzly`, `grz`, `README.md`, `LICENSE`, `LICENSE-RUNTIME` and `NOTICE`.
  - Both commands print `grizzly` followed by the version under test, without the `-rc` suffix, on their first line.
  - The release page also lists `grizzly-toolchain-<llvm version>-x86_64-linux.tar.xz` and `grizzly-toolchain-<llvm version>-aarch64-macos.tar.xz`, each with its line in `SHA256SUMS`.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

## Compile and run

### MT-RUN-001: Run hello-world and hailstone as the book shows

- **Covers**: `grizzly run`, `grizzly build`, `std.io`
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001), with `grizzly` on the `PATH`
- **Steps**:
  1. Write `hello.grz` with the program of Chapter 1 of the book and run `grizzly run hello.grz`.
  2. Write `hailstone.grz` with the last program of Chapter 3, run `grizzly run hailstone.grz` and answer `6`.
  3. Run `grizzly build hailstone.grz` and then the executable it leaves next to the file (`./hailstone`, or `hailstone.exe` on Windows); answer `0`.
- **Expected**:
  - Step 1 prints `Olá, mundo!`, with the accent shown correctly.
  - Step 2 prints the sequence `3 10 5 16 8 4 2 1`, one number per line, then `Chegou a 1 em 8 passos.`
  - Step 3 prints `O zero não vale: a sequência nunca sairia dele.` and ends.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-002: An invalid program shows the error in the book's format, and a trap names the line

- **Covers**: diagnostics, traps
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001)
- **Steps**:
  1. Write `broken.grz` with the program of Chapter 1 that misses a `;` and run `grizzly run broken.grz`.
  2. Write `trap.grz` with `void main() { u8 a = 200; u8 b = 100; u8 c = a + b; }` split over lines as you like, and run `grizzly run trap.grz`.
- **Expected**:
  - Step 1 prints `error[E0002]`, the file, line and column, the source line and a `^` under the end of the statement, and no C compiler message.
  - Step 2 prints `trap: overflow at trap.grz:<line of the sum>`, and the exit code is 101 (`echo $?`, or `$LASTEXITCODE` in PowerShell).
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-003: The command probe of Chapter 5 reads what you type

- **Covers**: `io.read_line`, slices and `str`, `const` slices, single ownership (Chapters 5 and 6)
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001), with `grizzly` on the `PATH`
- **Steps**:
  1. Write `probe.grz` with the last program of Chapter 5 (section "Guardando uma cópia") and run `grizzly run probe.grz`.
  2. Type `read 4`, `write 5 1`, `!` and an empty line, pressing Enter after each one.
  3. Write the program of the section "Repetindo o último comando" of Chapter 5, the one the book refuses, and run it.
- **Expected**:
  - Step 2 prints `Digite os comandos. Uma linha vazia termina.`, then `  verbo: read`, `  verbo: write` and `  verbo: write` as each line is typed, and finally `3 linhas, 8 palavras`, with the accents shown correctly.
  - Step 3 prints `error[E0501]: `buffer` is changed while a reference to it is still in use` with the two notes the book shows, and no C compiler message.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-004: The ring buffer of Chapter 7 runs as the book shows

- **Covers**: structs, methods, `ref` and `const ref`, results that must be used (Chapters 7 and 8)
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001)
- **Steps**:
  1. Write `ring.grz` with the last program of Chapter 7 (section "Quando a fila enche"), run `grizzly run ring.grz` and answer `8`.
  2. Write the program of the section "Colocando valores na fila" of Chapter 7, the one the book refuses, and run it.
- **Expected**:
  - Step 1 prints the eight rounds the book shows, from `[ 3 ] 1 de 8` to `[ 17 18 19 20 22 23 ] 6 de 8`, then `2 bytes perdidos`.
  - Step 2 prints two `error[E0210]: the result of `push` is not used`, one for each call, each with the help ``write `_ = push(...)` to discard it on purpose``.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-005: Moving a file is refused as the book shows

- **Covers**: `std.fs`, single ownership and moves (Chapter 6)
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001)
- **Steps**:
  1. Write `exemplo.grz` with the program of the section "Copiar e mover" of Chapter 6, the one the book refuses, add `void main() {}` at the end and run `grizzly run exemplo.grz`.
- **Expected**:
  - It prints `error[E0503]: `log` was moved and can no longer be used`, pointing at line 10 with the label `used here, after the move` and the note `` `log` was moved into `finish` on line 9 ``, and no C compiler message.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-006: The command-parser of Chapter 9 answers as the book shows

- **Covers**: enums with data, `switch` with patterns, optionals (Chapters 9 and 10)
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001)
- **Steps**:
  1. Write `command-parser.grz` with the last program of Chapter 9 (section "Um comando com um número dentro") and run `grizzly run command-parser.grz`.
  2. Type `on`, `level 40`, `status`, `level 400`, `level`, `level alto`, one per line, and end the input (Ctrl+D; on Windows Ctrl+Z and Enter).
- **Expected**:
  - `status` prints `ligada em 40%`, and each of the last three lines prints `não entendi:` followed by the line, as the book shows.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-007: The config-reader of Chapter 11 reports each bad line and keeps the settings

- **Covers**: error unions, `try`, `is err`, `switch` over an error enum (Chapters 11 and 12)
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001)
- **Steps**:
  1. Write `config-reader.grz` with the program of the section "O programa completo" of Chapter 11 and run `grizzly run config-reader.grz`.
  2. Type the six lines the book shows (`baud=115200` to `bits`), then end the input.
  3. Change one call of `parse_number` so its result is used without `try`, and run it again.
- **Expected**:
  - Step 2 prints the four `linha N:` messages of the book and ends with `baud=115200 bits=8 echo=true`.
  - Step 3 is refused with the error the section "E se eu esquecer o `try`?" shows, and no C compiler message.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-008: Tests of one file run, fail and stay out of the program

- **Covers**: `@test`, `@trap`, `assert`, `grizzly test`, `grizzly build` without the tests (Chapter 20)
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001)
- **Steps**:
  1. Write `stock.grz` with a function `u32 total(const u32[] xs)` that adds the elements, a `main` that prints `total` of `{ 1, 2, 3 }`, and three tests: `assert(total(xs) == 6)` for `{ 1, 2, 3 }`; `assert(total(xs) == 7, "total of {} items: {}", xs.len(), total(xs))` for the same array; and, above `@test`, `@trap(overflow)` on a test named `too_much` that adds `{ 4_000_000_000, 4_000_000_000 }`.
  2. Run `grizzly test stock.grz`, then `grizzly test stock.grz much`, then `grizzly test stock.grz --list`.
  3. Run `grizzly build stock.grz` and the executable it leaves.
  4. Move `@trap(overflow)` below `@test` and run `grizzly test stock.grz` again.
- **Expected**:
  - Step 2 first prints `running 3 tests`, one line per test with `ok` or `FAILED`, under the failed one `assert failed at stock.grz:<line>: total(xs) == 7` and, indented, `total of 3 items: 6`, then `2 passed, 1 failed`, and exits with 1 (`echo $?`); the filter runs only `stock.too_much`, which passes; `--list` prints the three full names, `stock.` followed by the function's name.
  - Step 3 prints `6`; the tests are not in the executable.
  - Step 4 is refused with `E0217` on the line of `@trap`.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-009: fmt turns the messy program of Chapter 2 into the book's

- **Covers**: `grizzly fmt`, `--check` (Chapters 2 and 34)
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001)
- **Steps**:
  1. Write `hello-world.grz` with the messy program of the section "`grizzly fmt`" of Chapter 2 and run `grizzly fmt --check hello-world.grz`.
  2. Run `grizzly fmt hello-world.grz`, open the file, then run `grizzly fmt --check hello-world.grz` again.
  3. Add a comment at the end of the `io.println` line and a line `if (true) return;` inside `main`, and run `grizzly fmt hello-world.grz`.
- **Expected**:
  - Step 1 prints the file's name and exits with 1, and the file is unchanged.
  - Step 2 leaves the file exactly as the program at the start of Chapter 2, and the second check prints nothing and exits with 0.
  - Step 3 prints the error `E0003` of a body without braces and leaves the file as it was, comment included.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-RUN-010: The queue of Chapter 17 runs and gives one C function per use

- **Covers**: generic structs and functions, value parameters, instances per use, `grizzly emit-c` of a folder (Chapters 17 and 18)
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001)
- **Steps**:
  1. Create the folder `wire` with `main.grz` and `queue.grz` from the section "O programa completo" of Chapter 17, and run `grizzly run wire`.
  2. Run `grizzly emit-c wire > wire.c` and search it for `_push(`.
  3. In `wire.c`, read the bodies of `queue_Queue_u8_4_push` and `queue_Queue_u8_4_pop`.
  4. In `queue.grz`, add to `Queue<T, N>` a method without `where T: Eq` that compares two elements with `==`, and run `grizzly run wire` again.
- **Expected**:
  - Step 1 prints the nine lines the book shows, from `fila cheia, 5 ficou de fora` to `tem a segunda? false`.
  - Step 2 finds two `push` functions, one for the queue of bytes with 4 places (`queue_Queue_u8_4_push`) and one for the queue of readings with 8 (`queue_Queue_main_Reading_8_push`), each with its type and capacity written in.
  - Step 3 finds no `grz_index_` and no `grz_add_usize` in either body: the ranges of `head` and `count` are proven, so `data[tail]`, `data[head]`, `count += 1` and `head + 1` carry no check (IMP-005, IMP-013). The one `grz_sub_usize` left, `count -= 1` in `pop`, is kept on purpose (see the performance notes of `specs/016-proofs-and-references`). The `grz_rem_usize` calls of `% N` stay in both bodies too; they are not a failure.
  - Step 4 is refused with `E0701` on the line of `==` in `queue.grz`, and no C compiler message.
- **Result** (v0.4.0-rc.1): [ ] Pass [ ] Fail [ ] Blocked
- **Notes**:

## Debugging

### MT-DBG-001: Stop on a Grizzly line in the debugger of your system

- **Covers**: `#line` directives and debug information
- **Prerequisites**: Grizzly installed on this machine (MT-INST-001, MT-INST-003 or MT-REL-001); `gdb` (Linux, Windows with GCC), `lldb` (macOS) or Visual Studio (Windows with Clang)
- **Steps**:
  1. Build the hailstone of MT-RUN-001 with `grizzly build hailstone.grz`.
  2. Open the executable in the debugger, set a breakpoint on the line of `return n / 2;` in `hailstone.grz`, run and answer `6`.
- **Expected**:
  - The program stops on that line of `hailstone.grz`, and the debugger shows `n` with the value `6`.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

## Editors

### MT-EDIT-001: Grizzly code is colored in VS Code

- **Covers**: `editors/vscode/`, the release's `grizzly-<tag>.vsix`
- **Prerequisites**: VS Code 1.80 or later; the candidate's `.vsix` downloaded from its release page; `hailstone.grz` from MT-RUN-001
- **Steps**:
  1. Run `code --install-extension grizzly-<tag>.vsix`, or use **Extensions > ... > Install from VSIX**.
  2. Open `hailstone.grz` with the default dark theme, then with a light theme.
  3. On a line of code, press `Ctrl+/` (macOS: `Cmd+/`), and press it again.
  4. Type `io.println("{n}` at the end of the file.
- **Expected**:
  - The status bar shows the language Grizzly, the extension list shows the Grizzly icon, and `hailstone.grz` shows it in the explorer and in its tab.
  - Keywords (`import`, `if`, `while`, `return`), types (`u32`, `void`), numbers, strings, the `{}` in strings and comments have distinct colors in both themes.
  - `Ctrl+/` adds `// ` at the start of the line and removes it the second time.
  - The quote and the parenthesis close on their own, and `{n}` inside the string is colored apart from the text.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

## Performance

### MT-PERF-001: Measure a release candidate against C, Rust and Go

- **Covers**: `bench/`, `grizzly build --release`
- **Prerequisites**: Linux with Clang, `rustc` and Go installed; a clone at the candidate's tag, built with `cargo build --release`; no other heavy work running on the machine
- **Steps**:
  1. Run `python3 bench/run.py --compare bench/results/<previous release>.json`.
  2. Run it a second time.
- **Expected**:
  - Every program prints a row for `c`, `grizzly`, `cpp`, `rust`, `rust-checked` and `go`, and no `error:` line appears.
  - The two runs give Grizzly to C ratios within 5% of each other.
  - No `grizzly` row is marked `slower`, or each one marked is explained in the release notes.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-PERF-002: Evaluate a stage

- **Covers**: `bench/evaluate.py`, `bench/safety.py`, `bench/run.py`
- **Prerequisites**: Linux with Clang, a C++ compiler, `rustc` and Go installed; the stage's last milestone merged into `dev` and built with `cargo build --release`; no other heavy work running on the machine
- **Steps**:
  1. Run `python3 bench/evaluate.py --save <version>`.
  2. Open `bench/results/<version>-evaluation.md`.
  3. Run `python3 bench/safety.py` a second time.
- **Expected**:
  - The evaluation finishes in under 20 minutes with exit code 0 and writes the `.md` and the `.json`.
  - The report has the sections Speed, Memory and size, Start-up, Safety, Diagnostics, Cost of the checks, Compile time, Predictability, Code size, Not measured yet and Weak points, with a column for `c`, `grizzly`, `cpp`, `rust`, `rust-checked` and `go`.
  - The `grizzly` column of the safety table has no `silent`.
  - The second safety run gives the same table as the report.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:

## Repository

### MT-GOV-001: dev and main accept changes only through an approved pull request

- **Covers**: `.github/rulesets/`, `.github/CODEOWNERS`, the `Contribution` workflow
- **Prerequisites**: Both rulesets imported in the repository settings (CONTRIBUTING.md, "For maintainers"); a clone with write access
- **Steps**:
  1. On a branch made from `dev`, commit a change to `README.md` and run `git push origin HEAD:dev`.
  2. Run `git push --force origin HEAD~1:dev`.
  3. Open a pull request into `dev` without the `Path:` line, then add `Path: short` and a backlog id to its description.
  4. With CI green, look at the merge box of the pull request from an account that is not a code owner, then as the owner.
- **Expected**:
  - Steps 1 and 2 are refused by GitHub with a message about the repository rules.
  - In step 3 the `conformance` check fails with the missing path, then passes after the edit.
  - In step 4 the merge is blocked until a code owner approves; the owner can merge only through the pull request.
- **Result** (v0.3.0-rc.1): [x] Pass [ ] Fail [ ] Blocked
- **Notes**:
