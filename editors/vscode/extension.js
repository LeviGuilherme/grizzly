// Starts `grizzly lsp`, the language server of the compiler (Chapter 2 of
// the book), for the `.grz` files. The colors come from the TextMate grammar
// and stay when the server cannot start.
const fs = require("fs");
const path = require("path");
const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

// The folder of the debugger's scripts: `share/grizzly/debug` of the
// installation that holds the `grizzly` command.
function debugScripts(command) {
    const dirs = path.isAbsolute(command)
        ? [path.dirname(command)]
        : (process.env.PATH || "").split(path.delimiter);
    for (const dir of dirs) {
        for (const name of [command, command + ".exe"]) {
            const exe = path.isAbsolute(name) ? name : path.join(dir, name);
            if (fs.existsSync(exe)) {
                const share = path.join(path.dirname(fs.realpathSync(exe)), "..", "share", "grizzly", "debug");
                if (fs.existsSync(share)) return share;
            }
        }
    }
    return undefined;
}

// Debug configurations of CodeLLDB (`lldb`) and of the C/C++ extension
// (`cppdbg`) load the scripts that show Grizzly's values.
function scriptsProvider(command) {
    return {
        resolveDebugConfiguration(_folder, config) {
            const dir = debugScripts(command);
            if (!dir) return config;
            if (config.type === "lldb") {
                const line = `command script import "${path.join(dir, "grizzly_lldb.py")}"`;
                config.initCommands = [...(config.initCommands || [])];
                if (!config.initCommands.includes(line)) config.initCommands.push(line);
            } else if (config.type === "cppdbg") {
                const text = `source ${path.join(dir, "grizzly_gdb.py")}`;
                config.setupCommands = [...(config.setupCommands || [])];
                if (!config.setupCommands.some((c) => c.text === text)) {
                    config.setupCommands.push({ text, ignoreFailures: true });
                }
            }
            return config;
        },
    };
}

function serverCommand() {
    const path = vscode.workspace.getConfiguration("grizzly").get("path");
    return path && path.trim() !== "" ? path : "grizzly";
}

async function activate(context) {
    const command = serverCommand();
    for (const type of ["lldb", "cppdbg"]) {
        context.subscriptions.push(
            vscode.debug.registerDebugConfigurationProvider(type, scriptsProvider(command))
        );
    }
    client = new LanguageClient(
        "grizzly",
        "Grizzly",
        { command, args: ["lsp"] },
        { documentSelector: [{ scheme: "file", language: "grizzly" }] }
    );
    try {
        await client.start();
    } catch (err) {
        client = undefined;
        vscode.window.showWarningMessage(
            `Grizzly: the language server did not start (${command} lsp). ` +
                "Install Grizzly or set grizzly.path; the colors still work."
        );
    }
    context.subscriptions.push(
        vscode.workspace.onDidChangeConfiguration((e) => {
            if (e.affectsConfiguration("grizzly.path")) {
                vscode.commands.executeCommand("workbench.action.reloadWindow");
            }
        })
    );
}

function deactivate() {
    return client ? client.stop() : undefined;
}

module.exports = { activate, deactivate };
