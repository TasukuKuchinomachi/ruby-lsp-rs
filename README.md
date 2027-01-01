# ruby-lsp-rs

Rust で書いた Ruby の language server です。[Shopify Ruby LSP](https://github.com/Shopify/ruby-lsp) の移植に、[Steep](https://github.com/soutaro/steep) を Rust に移した型検査を組み込んでいます。型検査の結果は Steep と同じになるように作っており、Steep の language server が持つ機能はその形のまま返します。

- 型エラーの診断（`.rb`、inline RBS、`.rbs`。`.rbs` の構文エラーは保存前のテキストから出します）
- hover での型とメソッドの表示
- レシーバーの型からのメソッドの補完（書きかけのコードを含む）と、RBS ファイルでの型名の補完
- signature help
- 定義・宣言・型定義・実装へのジャンプ（RBS ファイルの中も）
- 型の inlay hint（メソッドの引数と戻り値、`attr_*`、変数、ブロック引数）
- `ruby-type-check` によるプロジェクト全体の型検査（`steep check` と同じ診断を出します）

## 必要なもの

- Rust（stable）
- rbs 4.1.x から 4.4.x までの gem。core と stdlib の RBS はこの gem から読み込みます。`RBS_GEM_DIRECTORY` で指定したディレクトリがあればそれを使い、無ければ対象プロジェクトの `Gemfile.lock` にあるバージョンを、それも無ければ対応しているうちで最も新しいバージョンを、対象プロジェクトの Ruby の gem のディレクトリから探します
- `Steepfile`（無いときは `check "."` と `signature "sig"` の 1 つの target として扱います）、`sig/`、`rbs_collection.lock.yaml`（あれば読み込みます）

## 対応している Steep・rbs

| Steep | rbs |
| --- | --- |
| 2.0.0 | 4.1.x から 4.4.x |
| 2.1.0 | 4.2.x から 4.4.x |
| 2.2.0、2.2.1 | 4.3.x、4.4.x |

どの Steep に合わせるかは、対象プロジェクトの `Gemfile.lock` にある steep のバージョンで決まります。`Gemfile.lock` に steep が無いときは、gem のディレクトリにある最も新しい steep に、それも無いときは Steep 2.2.1 に合わせます。対応していないバージョンのときは警告を出して Steep 2.2.1 に合わせます。

rbs は上の「必要なもの」の順で決めた gem に合わせます。rbs の結果はバージョンによって次のように異なり、それぞれの rbs gem と同じ結果を出します。

- rbs 4.2 から、型引数の名前を変えてクラスやモジュールを開き直したときに、superclass の型引数、module の self type、型引数の上限も新しい名前に合わせます
- rbs 4.3 から、module の self type に `singleton(C)` を書けます。self type から受け継いだメソッドの `instance` と `class` は、self type のクラスに置き換えます
- rbs 4.4 から、解決できない型名を、同じ名前のトップレベルの型があっても報告します

rbs 4.3 からの構文のうち、次の 2 つは実物と違います。

- `ruby-rbs` 0.3.0 が rbs 4.0 の parser なので、書きかけの `singleton(…)` などの構文エラーは、位置やメッセージがずれます。`"\xAB"` のような大文字の 16 進のエスケープは読めません
- Steep 2.0 と 2.1 は、self type に `singleton(C)` を書いた module の検査中に内部エラーを起こします。`ruby-type-check` は、Steep 2.2 と同じ方法で検査を続けます

Steep 2.1.0 は rbs 4.2 以上を、Steep 2.2.x は rbs 4.3 以上を必要とするので、それより古い rbs との組み合わせはエラーにします。CI では、次の組み合わせで同じ結果になることを確かめています。診断は、実物の Steep で保存した期待値と比べ、それ以外は実物の gem の出力と比べます。

- Steep 2.2.1 と rbs 4.4.1
- Steep 2.2.1 と rbs 4.3.0
- Steep 2.2.0 と rbs 4.3.0
- Steep 2.1.0 と rbs 4.2.0
- Steep 2.0.0 と rbs 4.2.0
- Steep 2.0.0 と rbs 4.1.3

Steep 2.1.0 と rbs 4.3.0、4.4.1 の組み合わせは、RBS の読み込み、メソッドの一覧、部分型の判定だけを比べています。

Steep 2.2 では診断が次のように変わります。

- `break` の値が、ブロックを受け取るメソッド呼び出しとループの型に入ります。`Ruby::ImplicitBreakValueMismatch` は無くなりました。`Steepfile` に残っていると Steep は警告を出しますが、`ruby-type-check` は警告を出さずに無視します
- `next` の値が、ブロックの型に入ります
- キーの値を調べると、record の union を絞り込みます
- `class << self` と `def object.method` の中の `instance` と `class` を、そのクラスの型として扱います
- 解決できない型名と、重複したメソッド定義を、書かれているすべての場所で報告します

`Steepfile` は Ruby を実行せずに読みます。決まった書き方（`target`、`check`、`signature`、`ignore`、`library`、`repo_path`、`collection_config`、`configure_code_diagnostics`、`group` など）以外の `Steepfile` は読めず、読み込みのエラーとしてログに出します。

### 型の読み直しと通知

次のファイルが変わると、サーバーを再起動しなくても RBS を読み直します。

- `Steepfile`
- `rbs_collection.lock.yaml`
- `.rbs_meta.yaml`。`rbs collection install` が gem ごとに書くファイルなので、collection を入れ直すと読み直します

RBS を読み込めなかったときは、ログに加えて `window/showMessage` で通知します。`rbs collection install` の途中では gem ごとに読み込みが失敗するので、通知は読み込みに成功するまで 1 回だけ出します。

対象プロジェクトの Ruby を起動できなかったときや `Bundler.setup` に失敗したときも通知します。Ruby の version が `Gemfile` と合わないときや、gem が入っていないときがこれにあたります。Ruby の環境は起動したときに 1 回だけ調べるので、直したあとはサーバーの再起動が要ります。

## インストール

```sh
cargo install --locked --git https://github.com/TasukuKuchinomachi/ruby-lsp-rs --tag v0.4.0 ruby-lsp-rs steep
```

`ruby-lsp-rs`（language server）と `ruby-type-check`（CLI）が入ります。リリースの tag は `v<バージョン>` です。

## ビルド

```sh
cargo build --release
```

`target/release/ruby-lsp-rs` と `target/release/ruby-type-check` ができます。

## VS Code

[`editors/vscode`](editors/vscode/README.md) を参照してください。

## 設定

`initializationOptions` と `workspace/didChangeConfiguration` の `typeChecker` で設定します。

| 設定 | 既定値 | 内容 |
| --- | --- | --- |
| `enabled` | `true` | 型検査を使う機能すべて |
| `diagnostics.enabled` | `true` | 型エラーの診断 |
| `inferMoreThanSteep` | `false` | Steep より多く型を推論する（下記） |
| `definition.target` | `"implementation"` | 定義へ移動の飛び先。`"signature"` で RBS、`"both"` で両方 |
| `inlayHints.methodReturnTypes` など | `true` | 種類ごとの型の inlay hint |
| `inlayHints.hideObviousTypes` | `true` | `Foo.new` やリテラルのように型が明らかなものは表示しない |
| `inlayHints.hideUntyped` | `true` | `untyped` は表示しない |
| `inlayHints.maxLength` | `30` | hint の最大長（`null` で無制限） |

### `inferMoreThanSteep`

有効にすると、hover・inlay hint・補完の receiver・signature help・型定義へ移動で使う型を、Steep の推論に次の規則を足して求めます。診断は常に `steep check` と同じで、この設定では変わりません。

| 規則 | Steep | この設定 |
| --- | --- | --- |
| `self` を返すメソッド（`freeze` など）を受けた配列・hash のリテラル | 呼び出しの hint を受けない（`{ key:, label: }.freeze` は `Hash[Symbol, ...]`） | 呼び出しの hint で型を付ける（record を返すメソッドなら record、tuple なら tuple） |
| `proc { ... }` | `Proc` | block の引数と戻り値の型を持つ proc 型（`^(untyped) -> Integer` など） |
| `$1` などの番号付きの参照 | `String?` | `String` |
| 引数の無い block の中の `it` | Steep 2.0 ではメソッド呼び出し | Steep 2.0 でも block の引数（Steep 2.1 は元から block の引数） |
| RBS に宣言の無い instance 変数 | `untyped` | 同じファイルの同じクラスで代入された値の型の union（`nil` だけのときは `untyped`） |

## CLI

```sh
cd /path/to/project
ruby-type-check
```

`steep check` と同じ診断を出します。オプションは `ruby-type-check --help` を参照してください。

## リポジトリの構成

| パス | 内容 |
| --- | --- |
| `src/` | language server（[ARCHITECTURE.md](ARCHITECTURE.md)） |
| `crates/rbs-definition` | rbs gem の `Environment`・`AncestorBuilder`・`DefinitionBuilder` と、RBS・inline RBS・rbs collection の読み込み |
| `crates/steep-interface` | Steep の型、`Interface::Builder` の shape、`Subtyping::Check` |
| `crates/steep` | `Steepfile`、parser gem の形の AST、`TypeConstruction`、診断、Steep の services（`TypeCheckService`、`HoverProvider`、`CompletionProvider`、`SignatureHelpProvider`、`GotoService`）、`ruby-type-check` |
| `crates/smoke-test-runner` | Steep の smoke test と `e2e/cases` を `ruby-type-check` で走らせて集計する |
| `crates/prism-child-nodes` | Prism のノードを走査するための生成コード |
| `crates/ruby-environment` | Bundler と RubyGems から Ruby 環境を調べる |
| `crates/ruby-file-glob` | Ruby の `File.fnmatch` と `Dir.glob` 相当 |
| `e2e/` | `steep check` の期待値を持つ end-to-end のケース |
| `fixtures/` | rbs gem・Steep と層ごとに比べるための入力 |
| `tools/run_smoke_tests.sh` | Steep の smoke test と `e2e/cases` を走らせる（`--steep-version=2.2.1` や `--rbs-version=4.4.1` で比べるバージョンを選ぶ） |
| `tools/compare_with_rbs_and_steep.sh` | environment・ancestors・definitions・shapes・subtyping・parser・hover・completion・signature help・goto を rbs gem と Steep の出力と比べる（`--steep-version`、`--rbs-version` は `run_smoke_tests.sh` と同じ） |
| `editors/vscode` | VS Code 拡張 |
