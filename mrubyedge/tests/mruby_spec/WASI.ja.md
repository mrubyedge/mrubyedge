# Wasm 実行時の WASI 依存

対象は上流 `891d1d9` の48ファイル。Ruby のバイトコードとテスト用 fixture をホストから渡せば、期待値の検証自体に WASI が必須のファイルは見つからなかった。native の `no-wasi` 構成でも、ストレステストを含めて48ファイルが完走し、963件成功・13件スキップだった。

## ホスト機能に関係する名前が出てくるテスト

| ファイル | 実際に検証している動作 |
| --- | --- |
| `syntax.rb` | “External command execution.” はバッククォート演算子を Ruby で再定義し、受け取った文字列を配列で検査する。`__FILE__` と `__LINE__` はコンパイル時に記録した値を読む。`defined?` で言及する `puts` は呼び出されない。 |
| `codegen.rb` | “register window of calls” はバッククォートが `NotImplementedError` を送出することを確認する。外部コマンドの起動は要求されない。 |
| `exception.rb` | “Exception 7” は `return` と `ensure` の順序を調べる。末尾の表示文に到達する前にメソッドが戻る。 |
| `env.rb` | クロージャのレキシカル環境と特殊変数を扱う。格納先は VM のメモリである。 |
| `platform.rb`、`version.rb` | ビルドが埋め込んだ対象 CPU・OS・リビジョンを調べる。ファイルや時計を実行時に読む必要はない。 |
| `sysfail.rb` | fixture に errno を明示的に渡す。`SystemCallError` が存在する通常構成は上流の条件でスキップされる。OS 上で失敗する操作を実行する検査ではない。 |

## ネイティブドライバを Wasm に移す場合

| 現在ホストで行っていること | Wasm で実行する場合に必要なもの |
| --- | --- |
| `mrbc` の取得とビルド、Ruby ソースのコンパイル、ファイルごとの子プロセス起動 | 現在はホストの Git・Ruby・Rake・C コンパイラ・プロセス起動を使う。Wasm にはコンパイル済みバイトコードを渡し、各ファイル用に新しい VM を生成できる。 |
| ソース・一時バイトコード・ログ・JSONL イベントの読み書き | 同じファイル I/O をゲストで行う構成は WASI のディレクトリとファイル権限を使う。ホストがバイト列を渡し、イベントを回収する構成も可能。 |
| `t_print` と診断出力 | ゲストから標準出力・標準エラーへ書く場合は WASI の出力先が必要。ホストコールバックでも出力を回収できる。 |
| 設定用の環境変数とファイル単位のタイムアウト | 設定値と単調時計をドライバが使う。設定の注入と時間制限の監視はホスト側でも実行できる。 |

検証コマンドを以下に示す。1つ目はネイティブ実行、2つ目は Wasm ライブラリのコンパイル確認である。Wasm 上での48ファイルの実行は今回の検証範囲外である。

```sh
python3 scripts/mruby_spec_report.py --no-default-features --features no-wasi
cargo check -p mrubyedge --target wasm32-unknown-unknown --no-default-features --features no-wasi
```

[ファイルの分離・コンパイル・fixture の実装](mod.rs) · [テストイベントの入出力](events.rs) · [ホスト側のレポーター](../../../scripts/mruby_spec_report.py)
