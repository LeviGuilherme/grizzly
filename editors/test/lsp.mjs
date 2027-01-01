// Starts `grizzly lsp` the way the extension does, through the protocol
// library the extension uses, and checks that it answers: its capabilities,
// the diagnostics of a file with an error, which formatting leaves alone, and
// the formatting of a file without one, which is what the editor runs on save.
//
// GRIZZLY_BIN names the compiler; otherwise `grizzly` from the PATH. Without
// one, the test is skipped, except in CI, where it fails.
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, writeFileSync, rmSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(join(here, "..", "vscode", "package.json"));
const rpc = require("vscode-jsonrpc/node");

const bin = process.env.GRIZZLY_BIN || "grizzly";
if (spawnSync(bin, ["--version"]).error) {
    if (process.env.CI) {
        console.error(`lsp: cannot run ${bin}`);
        process.exit(1);
    }
    console.log(`lsp: skipped, no ${bin}`);
    process.exit(0);
}

const dir = realpathSync(mkdtempSync(join(tmpdir(), "grizzly-ext-")));
const file = join(dir, "main.grz");
const text = "void main() {\n    u32 x = 1\n}\n";
writeFileSync(file, text);
const uri = pathToFileURL(file).href;

const server = spawn(bin, ["lsp"]);
const conn = rpc.createMessageConnection(
    new rpc.StreamMessageReader(server.stdout),
    new rpc.StreamMessageWriter(server.stdin)
);
const diagnostics = new Promise((resolve) => {
    conn.onNotification("textDocument/publishDiagnostics", (p) => {
        if (p.uri === uri) resolve(p.diagnostics);
    });
});
conn.listen();

const timeout = setTimeout(() => {
    console.error("lsp: no answer in 30 s");
    process.exit(1);
}, 30000);

const init = await conn.sendRequest("initialize", {
    processId: null,
    rootUri: null,
    capabilities: { textDocument: { completion: { completionItem: { snippetSupport: true } } } },
});
const caps = init.capabilities;
let failed = 0;
for (const c of ["completionProvider", "definitionProvider", "hoverProvider", "renameProvider", "codeActionProvider", "documentFormattingProvider"]) {
    if (!caps[c]) {
        console.error(`lsp: no ${c}`);
        failed++;
    }
}
await conn.sendNotification("initialized", {});
await conn.sendNotification("textDocument/didOpen", {
    textDocument: { uri, languageId: "grizzly", version: 1, text },
});
const got = await diagnostics;
if (got.length !== 1 || got[0].code !== "E0002" || got[0].range.start.line !== 1) {
    console.error("lsp: expected E0002 on line 2, got", JSON.stringify(got));
    failed++;
}
const format = () =>
    conn.sendRequest("textDocument/formatting", {
        textDocument: { uri },
        options: { tabSize: 4, insertSpaces: true },
    });
const broken = await format();
if (!Array.isArray(broken) || broken.length !== 0) {
    console.error("lsp: a file with a syntax error was formatted:", JSON.stringify(broken));
    failed++;
}
await conn.sendNotification("textDocument/didChange", {
    textDocument: { uri, version: 2 },
    contentChanges: [{ text: "void main(){\nu32 x=1;}\n" }],
});
const edits = await format();
if (edits?.length !== 1 || edits[0].newText !== "void main() {\n    u32 x = 1;\n}\n") {
    console.error("lsp: expected the formatted text, got", JSON.stringify(edits));
    failed++;
}
await conn.sendNotification("textDocument/didChange", {
    textDocument: { uri, version: 3 },
    contentChanges: [{ text: "void main() {\n    if\n}\n" }],
});
const offered = await conn.sendRequest("textDocument/completion", {
    textDocument: { uri },
    position: { line: 1, character: 6 },
});
const structure = offered?.find((i) => i.label === "if");
if (structure?.insertTextFormat !== 2 || structure.insertText !== "if (${1:condition}) {\n\t$0\n}") {
    console.error("lsp: expected the structure of `if`, got", JSON.stringify(structure));
    failed++;
}
await conn.sendRequest("shutdown");
await conn.sendNotification("exit");
clearTimeout(timeout);
conn.dispose();
rmSync(dir, { recursive: true, force: true });
if (failed) process.exit(1);
console.log("lsp: the server answers");
