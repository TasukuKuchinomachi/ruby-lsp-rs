# Ruby LSP RS for VS Code

`ruby-lsp-rs` を VS Code から使うための拡張です。

## インストール

[リリース](https://github.com/TasukuKuchinomachi/ruby-lsp-rs/releases)から使っている OS・CPU の vsix（`ruby-lsp-rs-<darwin-arm64|linux-x64|linux-arm64>-<バージョン>.vsix`）を落としてインストールします。vsix にはサーバーが同梱されています。

```sh
code --install-extension ruby-lsp-rs-darwin-arm64-0.2.1.vsix
```

### ソースからビルドする

```sh
cargo build --release      # リポジトリのルートで
cd editors/vscode
npm install
npm run package            # target/release/ruby-lsp-rs を同梱した vsix を作る
code --install-extension ruby-lsp-rs-*.vsix
```

同梱したサーバーはビルドしたマシンと同じ OS・CPU でだけ動きます。別のサーバーを使うときは `rubyLspRs.server.path` を指定してください。

steep-vscode や Shopify Ruby LSP と同時に有効にすると hover や診断が重複するので、ワークスペースで無効にしてください。

## 設定

| 設定 | 既定値 | 内容 |
| --- | --- | --- |
| `rubyLspRs.rubyCommand` | 自動検出 | Ruby の起動コマンド（例: `["mise", "exec", "--", "ruby"]`）。mise / rbenv / asdf は自動で検出します |
| `rubyLspRs.server.path` | 同梱のサーバー | サーバーのパス |
| `rubyLspRs.typeChecker.enable` | `true` | 型推論・型検査 |
| `rubyLspRs.typeChecker.diagnostics.enable` | `true` | 型エラーの診断 |
| `rubyLspRs.typeChecker.inferMoreThanSteep` | `false` | Steep より多く型を推論する。hover・inlay hint・補完などの型だけが変わり、診断は `steep check` と同じまま（規則はリポジトリの README を参照） |
| `rubyLspRs.definition.target` | `"implementation"` | 定義へ移動の飛び先。`"signature"` で RBS、`"both"` で両方 |
| `rubyLspRs.inlayHints.methodReturnTypes.enable` | `true` | `def` の戻り値の型 |
| `rubyLspRs.inlayHints.methodParameterTypes.enable` | `true` | `def` の引数の型 |
| `rubyLspRs.inlayHints.attributeTypes.enable` | `true` | `attr_*` の型 |
| `rubyLspRs.inlayHints.variableTypes.enable` | `true` | 変数の型 |
| `rubyLspRs.inlayHints.blockParameterTypes.enable` | `true` | ブロック引数の型 |
| `rubyLspRs.inlayHints.hideObviousTypes` | `true` | `Foo.new` やリテラルのように型が明らかなものは表示しない |
| `rubyLspRs.inlayHints.hideUntyped` | `true` | `untyped` は表示しない |
| `rubyLspRs.inlayHints.maxLength` | `30` | hint の最大長 |

`rubyLspRs.enabledFeatures`、`rubyLspRs.formatter`、`rubyLspRs.linters` は Shopify Ruby LSP の `rubyLsp.*` と同じです。

inlay hint は rust-analyzer と同じく、キーを押している間だけ表示を切り替えることもできます。

```jsonc
"[ruby]": {
  "editor.inlayHints.enabled": "offUnlessPressed"
}
```

## 定義へのジャンプ

| 操作 | 飛び先 |
| --- | --- |
| 定義へ移動（`F12` / `Cmd+クリック`） | Ruby の実装。Steep の型検査の結果から探します。実装が無ければ RBS |
| 宣言へ移動 | RBS のシグネチャ |
| 型定義へ移動 | 変数や式の型のクラス |
| 実装へ移動 | Ruby の実装 |

RBS ファイルの中での移動は Steep の language server と同じです。メソッド名・クラス名・定数名からは Ruby の実装へ、型名からは RBS の宣言へ飛びます。

## コマンド

| コマンド | 内容 |
| --- | --- |
| `Ruby LSP RS: Restart Server` | サーバーを再起動する |
| `Ruby LSP RS: Show Output` | サーバーのログを表示する |
| `Ruby LSP RS: Show Menu` | Show Output、Restart Server、Toggle Inlay Hints、Toggle Type Hint Kinds から選んで実行する。ステータスバーの `Ruby LSP RS` を押したときもこのメニューを出す |
| `Ruby LSP RS: Toggle Inlay Hints` | inlay hint 全体を切り替える |
| `Ruby LSP RS: Toggle Type Hint Kinds` | 表示する型 hint の種類を選ぶ |
| `Ruby LSP RS: Copy Qualified Name` | カーソルを囲む class、module、method の名前を `Hoge::Fuga#hello` の形でクリップボードにコピーする |

## Ruby の環境が変わったとき

ワークスペース直下の `.ruby-version`、`.tool-versions`、`mise.toml`、`.mise.toml`、`Gemfile.lock` が変わると、`Restart Server` ボタン付きの通知を出します。サーバーは Ruby の環境を起動したときに 1 回だけ調べるので、Ruby の version を上げたあとや `bundle install` で `Gemfile.lock` が変わったあとは、ボタンを押して再起動してください。続けて書き換えられたファイルは、1 秒待ってから 1 つの通知にまとめます。

`rbs collection install` で RBS を入れ直したときは、サーバーが自動で読み直すので再起動は要りません。

## 開発

`editors/vscode` を VS Code で開き、「Run Extension (debug server)」で起動すると `target/debug/ruby-lsp-rs` を使う Extension Development Host が立ち上がります。
