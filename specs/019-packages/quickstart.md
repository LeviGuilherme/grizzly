# Quickstart: Packages

```sh
grizzly new ansi --lib
grizzly new probe
cd probe
grizzly add ansi --path ../ansi
# src/main.grz: import ansi.color; ... color.red("atenção")
grizzly run
grizzly build          # build/probe
grizzly build          # nothing checked, nothing compiled
grizzly vendor         # vendor/ansi/
```
