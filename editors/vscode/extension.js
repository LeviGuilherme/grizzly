// Starts `grizzly lsp`, the language server of the compiler (Chapter 2 of
// the book), for the `.grz` files. The colors come from the TextMate grammar
// and stay when the server cannot start.
const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

function serverCommand() {
    const path = vscode.workspace.getConfiguration("grizzly").get("path");
    return path && path.trim() !== "" ? path : "grizzly";
}

async function activate(context) {
    const command = serverCommand();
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
