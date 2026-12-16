# Contract: diagnostics

No new code. Codes are as in Appendix C; tests check the code and the line.

| Code | When | Line reported | Source |
| --- | --- | --- | --- |
| `E0504` | A reference into a variable of a block is used after the block ends (BUG-008) | The expression that made the reference (the slice, `&`, or the call that made the holder keep it); a note gives the line of the use after the block | Chapter 6, R1 |
| `E0501` | Unchanged; no longer given when a cautious call's result cannot point into the argument (BUG-009) | As today | Chapter 6, R2 |

The message of the new `E0504` names the variable and the block: `` `b` ends with the block on line 3, and `t` still points into it `` (`label`: `a slice of `b``, `note`: `` `t` is used here, after the block ``).
