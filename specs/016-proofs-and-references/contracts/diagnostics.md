# Contract: diagnostics

No new code. Codes are as in Appendix C; tests check the code and the line.

| Code | When | Line reported | Source |
| --- | --- | --- | --- |
| `E0504` | A reference into a variable of a block is used after the block ends (BUG-008) | The expression that made the reference (the slice, `&`, or the call that made the holder keep it); a note gives the line of the use after the block | Chapter 6, R1 |
| `E0501` | Unchanged; no longer given when a cautious call's result cannot point into the argument (BUG-009) | As today | Chapter 6, R2 |

The message of the new `E0504` names the variable and the line where its block ends: `` `b` ends with its block after line 9, and `t` still refers to it `` (label: `` `t` takes a reference to `b` here ``; note: `` `t` is used on line 11, after `b` no longer exists ``). A reference that reaches the inner variable through another one (a list on an arena over an array of the block, or an element of an outer array that holds a slice of the block) names the variable at the bottom of the chain, and the label names the one in between. A store into one element of an array does not end what the array's other elements refer to: the array stands for all its elements, so an array element that took a reference into the block and was assigned again is still refused when the array is used after the block.
