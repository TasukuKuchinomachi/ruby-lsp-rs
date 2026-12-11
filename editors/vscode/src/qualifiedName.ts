import * as vscode from "vscode";
import { LanguageClient } from "vscode-languageclient/node";

interface QualifiedNameResponse {
  name: string;
}

export async function copyQualifiedName(languageClient: LanguageClient | undefined): Promise<void> {
  const activeEditor = vscode.window.activeTextEditor;
  const rubyEditor = activeEditor?.document.languageId === "ruby" ? activeEditor : undefined;
  if (rubyEditor === undefined) {
    void vscode.window.showWarningMessage("Ruby LSP RS: open a Ruby file to copy a qualified name.");
    return;
  }
  const runningClient = languageClient?.isRunning() ? languageClient : undefined;
  if (runningClient === undefined) {
    void vscode.window.showWarningMessage("Ruby LSP RS: the server is not running.");
    return;
  }

  const response = await runningClient.sendRequest<QualifiedNameResponse | null>(
    "rubyLspRs/textDocument/qualifiedName",
    {
      textDocument: { uri: rubyEditor.document.uri.toString() },
      position: runningClient.code2ProtocolConverter.asPosition(rubyEditor.selection.active),
    },
  );
  if (response === null) {
    void vscode.window.showInformationMessage("Ruby LSP RS: the cursor is not inside a class, module or method.");
    return;
  }

  await vscode.env.clipboard.writeText(response.name);
  vscode.window.setStatusBarMessage(`Copied ${response.name}`, 3000);
}
