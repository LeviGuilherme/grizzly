# Memory lent to the hardware

r[hardware.wait]
`hardware.wait_until(condition, limit)` calls `condition` until it gives `true` or the time `limit` passes, and gives whether it became true. The other tasks run in the meantime.
@ 30: etapa-8/pass/p51

r[hardware.loan]
A `hardware.Loan` keeps a buffer that the hardware reads or writes. While it exists the buffer shall not be used (`E0501`), and it shall reach `wait` or `cancel` (`E0510`).
@ 30: etapa-8/fail/f91 etapa-8/pass/p51

r[hardware.loan.wait]
`wait(limit)` waits for the end of the transfer and gives how many bytes came, or `hardware.Error.Timeout` when the limit passes first. `cancel()` ends the loan at once. When either returns, the hardware has stopped.
@ 30: etapa-8/pass/p51 etapa-8/pass/p52

r[hardware.loan.lend]
`hardware.lend(&buffer, &transfer)` makes a loan, and is `unsafe` (`E0801`). The type of `transfer` declares `hardware.Transfer`: `done` says whether the transfer ended, `count` how many bytes came, and `stop` returns when the hardware has stopped. `transfer` is of the loan too, until it ends (`E0501`).
@ 30: etapa-8/fail/f91 etapa-8/fail/f93 etapa-8/pass/p51

r[hardware.dma]
`copy(from, &to)` of the `Dma` of `esp32s3` copies bytes with no help of the processor, and gives a loan of `to`. It traps with `contract` when `from` is empty, has more than 85,995 bytes or does not fit in `to`, and when either is not in the working memory, as a constant is not.
@ 30: etapa-8/pass/p52 etapa-8/trap/t13 etapa-8/trap/t14
