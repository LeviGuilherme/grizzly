# Contract: diagnostics and traps as JSON (version 1)

`--format json` on `check`, `build`, `run` and `test` writes, on standard error, one JSON object per line. Standard output stays the program's or the command's.

```json
{"kind":"start","version":1}
{"kind":"diagnostic","severity":"error","code":"E0210","file":"src/main.grz","line":7,"column":5,"end_line":7,"end_column":14,"message":"the result of `push` is not used","label":null,"notes":[],"helps":["write `_ = push(...)` to discard it on purpose"],"fixes":[{"file":"src/main.grz","line":7,"column":5,"end_line":7,"end_column":5,"text":"_ = "}]}
{"kind":"trap","trap":"bounds","file":"src/main.grz","line":12}
{"kind":"trap_site","trap":"overflow","file":"config.grz","line":31,"text":"value = value * 10 + digit;"}
{"kind":"sites","sites":3,"proven":41}
{"kind":"end","errors":1,"warnings":0}
```

- `severity` is `error` or `warning`. Lines and columns start at 1; columns count Unicode scalar values; `end_*` is exclusive.
- `fixes` is empty when the compiler knows no single fix. Applying every edit of one diagnostic, from the last to the first, gives the fixed text.
- `trap_site` lines come from `check --traps`, one per file, line and kind, with the text of that line; `sites` follows them with the count and the checks proven.
- `message` is an error or a warning (`severity`) that is not about the program: a file that cannot be read, the C compiler, or a C compiler chosen through `CC`.
- A new field may be added in version 1; removing or changing one is version 2, with an ADR.
