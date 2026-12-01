import * as vscode from "vscode";
import { readRubyInlayHintsEnabled } from "./inlayHints";

interface StatusMenuItem extends vscode.QuickPickItem {
  command: string;
}

export async function showStatusMenu(): Promise<void> {
  const items: StatusMenuItem[] = [
    { label: "$(output) Show Output", command: "rubyLspRs.showOutput" },
    { label: "$(debug-restart) Restart Server", command: "rubyLspRs.restartServer" },
    {
      label: "$(eye) Toggle Inlay Hints",
      description: `Inlay hints for Ruby: ${readRubyInlayHintsEnabled()}`,
      command: "rubyLspRs.toggleInlayHints",
    },
    { label: "$(list-selection) Type Hint Kinds", command: "rubyLspRs.toggleTypeHintKind" },
  ];
  const selectedItem = await vscode.window.showQuickPick(items, { title: "Ruby LSP RS" });
  if (selectedItem === undefined) {
    return;
  }
  await vscode.commands.executeCommand(selectedItem.command);
}
