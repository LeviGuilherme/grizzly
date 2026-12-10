# Manual Tests

Curated manual test suite: one section per feature, each test describing how the software behaves **today**. Tests are edited in place when behavior changes and removed when they no longer apply. Only what cannot be automated is tested here.

How to record a run: in each test of the current run, mark exactly one box of the `Result` line with `x` and, for `Fail` or `Blocked`, describe what happened in `Notes`.

## Installer

### MT-INST-001: Install on Windows with the wizard and run a program

- **Covers**: `installer/windows/grizzly.iss`, the release's `setup.exe`
- **Prerequisites**: Windows 10 or 11 x64 with Portuguese as the display language; GCC or Clang on the `PATH`; the candidate's `grizzly-<tag>-x86_64-windows-setup.exe` downloaded from its release page.
- **Steps**:
  1. Run the `setup.exe`. If SmartScreen appears, choose **Mais informações**, then **Executar assim mesmo**.
  2. Choose to install only for you, accept the license, keep the folder and keep "Adicionar o Grizzly ao PATH" checked; finish.
  3. Open a new terminal and run `grizzly --version`.
  4. Write `hello.grz` from the README's Quick Start and run `grizzly run hello.grz`.
- **Expected**:
  - The wizard is in Portuguese, asks for no administrator rights and ends without errors; the finish page says to open a new terminal and does not mention a missing C compiler.
  - `grizzly --version` prints the candidate's version.
  - The program prints `Olá, mundo!`.
  - Grizzly appears in Settings > Apps > Installed apps with the candidate's version.
- **Result**: [ ] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-INST-002: Uninstall on Windows

- **Covers**: the `setup.exe` uninstaller
- **Prerequisites**: Grizzly installed with MT-INST-001.
- **Steps**:
  1. In Settings > Apps > Installed apps, uninstall Grizzly.
  2. Open a new terminal and run `grizzly --version`.
- **Expected**:
  - `%LOCALAPPDATA%\Programs\Grizzly` is gone and Grizzly is no longer listed.
  - The terminal does not find `grizzly`; the user's `Path` no longer has the Grizzly folder.
- **Result**: [ ] Pass [ ] Fail [ ] Blocked
- **Notes**:

### MT-INST-003: Install on macOS with the one-line command

- **Covers**: `install.sh` against the published release
- **Prerequisites**: a Mac with Apple silicon and the Xcode command line tools; the candidate published.
- **Steps**:
  1. Run `curl -fsSL https://github.com/LeviGuilherme/grizzly/releases/download/<tag>/install.sh | sh -s -- --version <tag>`.
  2. Open a new terminal and run `grizzly run hello.grz` with the README's Quick Start program.
- **Expected**:
  - The installer prints `checksum verified`, the installed version and the C compiler it found.
  - The program prints `Olá, mundo!`; macOS shows no warning about the program's origin.
- **Result**: [ ] Pass [ ] Fail [ ] Blocked
- **Notes**:
