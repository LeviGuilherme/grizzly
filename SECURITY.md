# Security

## What gets fixes

The last release of Grizzly. A fix comes in a new release, and the notes of that release say what it corrects.

## How to report a vulnerability

Report it in private, never in a public issue: open the [report form](https://github.com/LeviGuilherme/grizzly/security/advisories/new), or the **Security** tab of the repository and **Report a vulnerability**. Only the maintainer sees it.

Say what an attacker can do, the version (`grizzly --version`), the system, and the smallest program, package or command that shows it.

You get a first answer within 7 days. The report stays private until the release with the fix is out, and then it is published with your name, if you want it there.

## What is a vulnerability

- A program that the compiler accepts, without `unsafe`, and that breaks a guarantee of the language: memory, bounds or data races.
- A package, a `grizzly.toml`, a `grizzly.lock` or a source file that makes the compiler, the language server or the editor extension run code, or write outside the folders it should.
- A dependency whose content changes with its lock still valid.
- A flaw in the installers, in the release files or in how they are built.

A compiler that stops with an error of its own or a wrong message, with nothing of the above, is a defect: open an issue, as [CONTRIBUTING.md](CONTRIBUTING.md) says. If you are not sure, report it in private.
