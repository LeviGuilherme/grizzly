# Contract: diagnostics

The codes `E0306` to `E0309` (research R8) are reported like every other diagnostic: `error[CODE]`, the file (`grizzly.toml`, `grizzly.lock`, or a source file), the line and the column. Tests check the code and the line, never the text.
