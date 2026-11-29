# mruby コアテストの互換性改善（PR #142）

mruby/edge のネイティブ VM で、上流のコアテスト48ファイルのうち成功したものが **9本から48本**になった。改修前は、アサーションが失敗するほかに、コンパイル時や実行途中で止まり、後続のテストまで到達できないファイルが16本あった。改修後はストレステストを有効にして全ファイルが末尾まで到達し、963件のアサーションブロックが成功した。[PR #142](https://github.com/mrubyedge/mrubyedge/pull/142)

## 1. 改修前に何が通っていなかったか

以下は親コミット `7a5de2c` をデフォルト機能で実行した結果。ファイル名は `upstream/t/` 以下で、表では `.rb` を省略した。

| 改修前のファイル結果 | 本数 | ファイル |
| --- | ---: | --- |
| 成功 | 9 | bs_literal, iterations, lang, localjumperror, rangeerror, regexperror, runtimeerror, standarderror, typeerror |
| 末尾まで実行したが、期待値の不一致または例外あり | 23 | argumenterror, basicobject, class, comparable, ensure, enumerable, env, false, gc, indexerror, methods, module, nameerror, nil, nomethoderror, numeric, object, platform, range, superclass, sysfail, true, version |
| Rust の panic で中断 | 6 | array, bs_block, codegen, literals, proc, symbol |
| 子プロセスが異常終了 | 3 | exception, kernel, syntax |
| 未処理の実行時エラーで中断 | 4 | float, hash, integer, refinement |
| ドライバがコンパイル段階で停止と分類 | 3 | string, unicode, vformat |

一つの未実装メソッドが複数のファイルに影響していた。たとえば `const_defined?` がないと、整数や Range のテストは機能の有無を調べる段階で例外になる。一方、`ensure.rb` には、期待値が `[[1, nil, 2], 1, 2]` の式が `1` を返すという値の誤りもあった。`env.rb` の `__env_svar?` は上流テストドライバが提供する観測用メソッドで、こちらはテスト基盤に実装が必要だった。

## 2. どこをどう直したか

| 対象 | 改修方針と確認できる動作 |
| --- | --- |
| コンパイラとバイトコード | 上流のコード生成を検査するケースに合わせ、テストと同じリビジョンの `mrbc` で元のファイル名・行番号付きのバイトコードを生成し、Rust VM で実行する。VM は `EXT1/2/3` の拡張オペランドを復号し、255を超えるインデックスも保持する。大きな多重代入と `__FILE__` の両方を検査できる。[テストドライバ](mod.rs)・[命令デコーダ](../../src/rite/insn.rs) |
| メソッド呼び出しと制御フロー | Ruby と Rust の間で呼び出しが入れ子になっても、引数・ローカル変数・ブロックの保存先を区別する。クロージャは定義元の環境を保持し、外側のメソッドが戻った後でも `super` に引数を転送できる。`return` や `break` では、対応する `ensure` を実行してから本来の戻り先へ進む。[VM](../../src/yamrb/vm.rs)・[命令の実装](../../src/yamrb/optable.rs) |
| オブジェクトモデルと名前解決 | クラスの継承、モジュール、定数、可視性と、メソッドの別名・未定義化を扱う。`defined?` は上流コンパイラが生成する問い合わせに応じて、現在のスコープで名前が見えるかを判定する。たとえば、未設定のインスタンス変数と `nil` を代入済みの変数を区別する。[Module](../../src/yamrb/prelude/module.rs)・[defined?](../../src/yamrb/prelude/defined.rs) |
| 数値・文字列・コレクション | 通常のメソッド呼び出しと VM の高速経路で同じ Ruby の結果を返す。たとえば負数の剰余、NaN との比較、バイト列と文字列の操作、Hash キーの同値性、Enumerable に渡したブロックからの `break` を扱う。[数値演算](../../src/yamrb/prelude/numeric.rs)・[Hash](../../src/yamrb/prelude/hash.rs) |
| GC とテスト用の観測 | 参照カウントだけでは解放できない循環をたどり、到達可能なコンテナやクロージャを保持する。ストレスケースを標準で実行し、環境や GC の検査には Rust VM の実際の状態を渡す。C マクロの評価回数など、C 版に固有の検査は理由付きでスキップする。[GC](../../src/yamrb/prelude/gc.rs)・[観測用メソッド](fixtures.rs) |

## 3. 改修後に何が通ったか

実装コミット `1b0a317` と親コミットの両方で、上流リビジョン `891d1d9` の同じ48ファイルを使用した。上流のテスト本文は SHA-256 で照合できる。[各ファイルの検査内容・改修前の失敗・改修後の件数](FILE_SUMMARY.ja.md)

| ネイティブ実行の指標 | 改修前 | 改修後 |
| --- | ---: | ---: |
| 成功したファイル | 9 / 48 | 48 / 48 |
| 成功したアサーションブロック | 128 | 963 |
| 期待値不一致 / 例外で終了したブロック | 37 / 238 | 0 / 0 |
| 開始後に中断したブロック | 8 | 0 |
| 記録されたスキップ / ストレス無効で未実行 | 0 / 15 | 13 / 0 |
| 検査が一度も行われなかったため警告になったブロック | 1 | 0 |

件数は実際に到達した `assert` ブロック単位で、個々の `assert_equal` の数とは異なる。改修後の963件には、以前は中断で到達しなかった検査や、新たに有効化したストレスケースも含まれる。

具体的には、以前 panic で止まった `bs_block.rb` は46件、`codegen.rb` は22件が成功した。異常終了した `exception.rb` は39件、`syntax.rb` は120件が成功。コンパイル段階で止まった `string.rb` は102件が成功し、C の静的文字列バッファを調べる1件をスキップした。

**13件のスキップ**の内訳は、C 版固有の検査6件、多倍長整数を必要とする検査4件、Refinements が前提の検査1件、Float 無効構成用と SystemCallError 未定義構成用が各1件。`refinement.rb` は冒頭で1件のスキップを記録し、後続の条件付きテスト群には入らない。`vformat.rb` も C の可変長引数 API が対象で、1件のスキップで完了する。[個別のスキップ理由](README.md#native-test-fixtures-and-skips)

## 再現方法

リポジトリのルートで以下を実行すると、ファイル別・アサーション別の結果とスキップ理由が JSON に出力される。初回はテスト用の上流コンパイラをビルドする。[必要なツール](README.md)

```sh
python3 scripts/mruby_spec_report.py --format json
```

PR の GitHub Actions にも Markdown レポートと実行ログがある。WASI の要否はテスト本体とドライバに分けて別文書で扱っている。[CI の実行結果](https://github.com/mrubyedge/mrubyedge/actions/runs/46227271668)・[WASI 要件](WASI.md)
