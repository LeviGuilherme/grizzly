# The command

Chapter 34 has the subcommands, their options and the files of a package. This page has what a program or a script may count on.

r[command.exit]
`grizzly` ends with 0 when it did what it was asked and with another number otherwise. An error in the program is such a case, and so is a test that fails.
@ 34: etapa-1/pass/p01 etapa-1/fail/f01 etapa-3/test/t01 etapa-3/test/t02

r[command.trap]
A program that traps writes the kind of the trap, the file and the line to its error output, and ends with 101.
@ 12, 34: etapa-3/trap/t01 etapa-1/trap/t01

r[fix.what]
`grizzly fix` changes only what has one right form and does not change what the program does: `E0002` of a missing `;`, `E0205` of a misspelt name of a parameter, `E0210`, `E0302` of a function of the package, `E0505` of a `const ref` parameter and `E0603`.
@ 34: etapa-5/fix/x01 etapa-5/fix/x02 etapa-5/fix/x03 etapa-5/fix/x04 etapa-5/fix/x05 etapa-5/fix/x06

r[fix.leave]
It leaves every other error, and does not apply a correction that would leave the file in a form that is not read.
@ 34: etapa-5/fix/x07
