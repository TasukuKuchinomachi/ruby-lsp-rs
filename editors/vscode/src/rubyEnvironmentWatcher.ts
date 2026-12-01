import * as path from "node:path";
import * as vscode from "vscode";
import { rubyVersionFileNames } from "./rubyCommand";

const watchedFileNames = [...rubyVersionFileNames, "Gemfile.lock"];

// Why not notify on each event: `bundle install` and version manager commands write several of these files in a row.
const settleMilliseconds = 1000;

export function watchRubyEnvironmentFiles(
  workspaceDirectory: string,
  onSettled: (changedFileNames: string[]) => void,
): vscode.Disposable {
  const watcher = vscode.workspace.createFileSystemWatcher(
    new vscode.RelativePattern(workspaceDirectory, `{${watchedFileNames.join(",")}}`),
  );
  const changedFileNames = new Set<string>();
  let settleTimer: NodeJS.Timeout | undefined;

  const recordChange = (uri: vscode.Uri) => {
    changedFileNames.add(path.basename(uri.fsPath));
    clearTimeout(settleTimer);
    settleTimer = setTimeout(() => {
      const settledFileNames = [...changedFileNames];
      changedFileNames.clear();
      onSettled(settledFileNames);
    }, settleMilliseconds);
  };

  return vscode.Disposable.from(
    watcher,
    watcher.onDidCreate(recordChange),
    watcher.onDidChange(recordChange),
    watcher.onDidDelete(recordChange),
    { dispose: () => clearTimeout(settleTimer) },
  );
}
