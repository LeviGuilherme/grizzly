// Tokenizes every sample in samples/ with the TextMate grammar of Grizzly,
// using the same engine as VS Code, and compares the scopes with snapshots/.
//
// Usage (from editors/vscode, after `npm ci`):
//   npm test             compare with the snapshots
//   npm test -- --update rewrite the snapshots after a reviewed change
// GRIZZLY_GRAMMAR names another grammar file, such as the one inside a
// released .vsix (tests/candidate/vsix_checks.py).
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(join(here, "..", "vscode", "package.json"));
const vsctm = require("vscode-textmate");
const oniguruma = require("vscode-oniguruma");

const wasm = readFileSync(require.resolve("vscode-oniguruma/release/onig.wasm"));
await oniguruma.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));

const grammarPath = process.env.GRIZZLY_GRAMMAR || join(here, "..", "grizzly.tmLanguage.json");
const registry = new vsctm.Registry({
    onigLib: Promise.resolve({
        createOnigScanner: (patterns) => new oniguruma.OnigScanner(patterns),
        createOnigString: (text) => new oniguruma.OnigString(text),
    }),
    loadGrammar: async (scope) =>
        scope === "source.grizzly"
            ? vsctm.parseRawGrammar(readFileSync(grammarPath, "utf8"), grammarPath)
            : null,
});
const grammar = await registry.loadGrammar("source.grizzly");

function render(source) {
    const out = [];
    let stack = vsctm.INITIAL;
    for (const line of source.split("\n")) {
        const result = grammar.tokenizeLine(line, stack);
        for (const token of result.tokens) {
            const text = line.slice(token.startIndex, token.endIndex);
            if (text.trim() === "") continue;
            const scopes = token.scopes.slice(1).join(" ");
            out.push(`${text.trim()}\t${scopes || "-"}`);
        }
        stack = result.ruleStack;
    }
    return out.join("\n") + "\n";
}

const update = process.argv.includes("--update");
let failed = 0;
for (const name of readdirSync(join(here, "samples")).filter((f) => f.endsWith(".grz")).sort()) {
    const actual = render(readFileSync(join(here, "samples", name), "utf8"));
    const snapshot = join(here, "snapshots", name.replace(/\.grz$/, ".txt"));
    if (update) {
        writeFileSync(snapshot, actual);
        console.log(`updated ${name}`);
        continue;
    }
    let expected = "";
    try {
        expected = readFileSync(snapshot, "utf8");
    } catch {
        expected = "";
    }
    if (actual !== expected) {
        failed += 1;
        const a = actual.split("\n");
        const e = expected.split("\n");
        const at = a.findIndex((line, i) => line !== e[i]);
        console.log(`FAIL ${name}: first difference at token ${at + 1}`);
        console.log(`  expected: ${e[at] ?? "(end)"}`);
        console.log(`  actual:   ${a[at] ?? "(end)"}`);
    } else {
        console.log(`ok   ${name}`);
    }
}
process.exit(failed ? 1 : 0);
