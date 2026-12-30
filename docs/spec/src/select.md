# `select`

{{grammar select_stmt select_case}}

r[select.one]
A `select` waits until one of its cases can happen, runs the block of that case and no other, and ends.
@ 25, 26: etapa-7/pass/p17

r[select.choice]
When more than one case can happen, which of them runs is not specified.
@ 26: none, a program cannot show that a choice has no order

r[select.default]
With a `default`, the `select` does not wait: the `default` runs when no other case can happen now.
@ 26: etapa-7/pass/p17

r[select.cases]
A case shall be one of the waits of this table (`E0201`):

| Case | Happens when |
| --- | --- |
| `case rx.receive() is some value` | a value arrived, or the channel is over |
| `case tx.send(value)` | the value was sent, or nobody will receive any more |
| `case timer.done()` | the time of a `time.Timer` has passed |
| `case ticker.tick()` | the time of a `time.Ticker` has passed again |
| `case task.stopped()` | the group of the task was asked to stop |
| `case workers.failed() is some info` | a task of a [supervised group](supervised.md) failed |
@ 26: etapa-7/fail/f18 etapa-7/pass/p17 etapa-7/pass/p18 etapa-7/pass/p33

r[select.else]
A case that waits for a channel shall have an `else` (`E0213`), which runs when the channel is over. The other cases have one result and shall not have an `else` (`E0201`).
@ 25, 26: etapa-7/fail/f17 etapa-7/fail/f18 etapa-7/pass/p17

r[select.named]
A case that gives a value shall give it a name, with `is some` (`E0201`).
@ 26: etapa-7/fail/f18 etapa-7/fail/f48

r[select.send-kept]
The value of a `send` that was not the case chosen is not spent: it stays in its variable.
@ 26: etapa-7/pass/p17

r[select.leave]
`break` and `continue` inside a case are of the loop around the `select`.
@ 25, 26: etapa-7/pass/p17

r[select.timer]
A `time.Timer` made by `time.timer(duration)` passes once, and stays passed. A `time.Ticker` made by `time.ticker(duration)` passes again and again; the times that passed while nobody waited count as one.
@ 26: etapa-7/pass/p07 etapa-7/pass/p47
