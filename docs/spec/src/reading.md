# How to read this specification

This is the reference of the Grizzly language: its rules, one by one, ordered by subject. It is for who writes a tool, checks a doubt or argues about a line. To learn the language, read [the book](../en/index.html), which explains each rule and shows why it exists.

**The book defines the language.** Where this text and the book differ, the book is right and the difference is a defect of this text: please [report it](https://github.com/LeviGuilherme/grizzly/issues).

Every error code, every trap and every rule of the grammar is in a rule. What the modules of the library do is in [Chapter 33](../en/ch33-library.html) and in the documentation of each module: here is only what the compiler knows of them.

## The parts of a rule

Each rule has three parts:

- its **identifier**, such as `task.group.join`, which is also a link to it. An identifier is permanent: it is never given to another rule, and one that is withdrawn is never used again;
- the **paragraph** that says the rule. Text outside a rule only explains;
- the line under it, with the **chapter** of the book it comes from and the **cases** that prove it. A case is a program of the acceptance suite, which runs on Linux, macOS and Windows at every change of the compiler. A rule that no program can show says so, with the reason.

## The words

- **Shall** and **shall not** say what a program must do. A program that does not is refused by the compiler, with the error code in parentheses. [Appendix C](../en/appendix-c-errors.html) lists the codes.
- **Traps** says that the program stops at that point: it writes the kind of the trap, the file and the line, and ends with exit code 101. A task of a [supervised group](supervised.md) may end alone instead.
- **Is not specified** says that something may change from one run, system or version to another, and that a program shall not count on it. [What is not specified](unspecified.md) lists every case. No behaviour of a program without `unsafe` is undefined.
- **May** says what is allowed.
