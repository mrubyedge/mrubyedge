# mruby コアテストのファイル別結果

上流リビジョン `891d1d9` の同じ48ファイルを、変更前の master（`7a5de2c`）と修正後のネイティブ VM で実行した。成功ファイルは9から48に、成功した `assert` ブロックは128から963になった。修正後はストレステストが有効。途中で中断したファイルの変更前の件数は、終了までに実行できた分だけを数えている。

修正コミットの本文は対象の `.rb` 名で始まる。たとえば `git log --reverse --grep='^hash\.rb ' 7a5de2c..HEAD` で Hash の個別の不具合と修正を読める。共通実装の変更で通ったテストもある。`true.rb` は `false.rb` と同じクラスメソッド探索を使い、`refinement.rb` の構成判定には `module.rb` の定数探索を使う。

| ファイル | 主な検査 | 変更前 | 成功ブロック（前 → 後） | スキップ（後） |
| --- | --- | --- | ---: | ---: |
| [argumenterror.rb](upstream/t/argumenterror.rb) | 引数の過不足で発生する `ArgumentError` の型とメッセージ | 期待値不一致・例外 | 1 → 9 | 0 |
| [array.rb](upstream/t/array.rb) | 添字での読み書き、ソート、再帰する配列の比較 | Rust panic | 3 → 62 | 2 |
| [basicobject.rb](upstream/t/basicobject.rb) | `BasicObject` の継承関係、クラスの再オープン、再定義した `==` | 期待値不一致・例外 | 0 → 5 | 0 |
| [bs_block.rb](upstream/t/bs_block.rb) | ブロックの引数分解、`yield`、外側のローカル変数 | Rust panic | 32 → 46 | 0 |
| [bs_literal.rb](upstream/t/bs_literal.rb) | `true`、`false`、`nil`、シンボル、整数の基本的な値とクラス | 成功 | 9 → 9 | 0 |
| [class.rb](upstream/t/class.rb) | 無名クラスの生成、初期化と複製、継承フック、可視性 | 期待値不一致・例外 | 16 → 49 | 0 |
| [codegen.rb](upstream/t/codegen.rb) | 127引数の呼び出し、代入先が255個を超える多重代入、レジスタ上の値の保持 | Rust panic | 0 → 22 | 0 |
| [comparable.rb](upstream/t/comparable.rb) | `<=>` を使う比較演算と `between?`、比較できない値の扱い | 期待値不一致・例外 | 0 → 7 | 0 |
| [ensure.rb](upstream/t/ensure.rb) | `yield`、`break`、`return`、複合代入と組み合わせた `ensure` の戻り値 | 期待値不一致・例外 | 4 → 6 | 0 |
| [enumerable.rb](upstream/t/enumerable.rb) | `all?`・`any?`、要素の検索、抽出、ソート | 期待値不一致・例外 | 6 → 23 | 0 |
| [env.rb](upstream/t/env.rb) | クロージャが捕捉した環境の特殊変数領域と、同じスコープの Proc 間での共有 | 期待値不一致・例外 | 0 → 6 | 2 |
| [exception.rb](upstream/t/exception.rb) | 例外の生成、メッセージ、`rescue` 中の GC、引数なしの `raise` による再送出 | 子プロセス異常終了 | 1 → 39 | 0 |
| [false.rb](upstream/t/false.rb) | `false` のクラス、論理演算、文字列化 | 期待値不一致・例外 | 5 → 6 | 0 |
| [float.rb](upstream/t/float.rb) | 浮動小数点演算、NaN の同一性と比較、丸め | 実行時エラー | 0 → 31 | 0 |
| [gc.rb](upstream/t/gc.rb) | GC の有効化としきい値、VM 命令の一時値が回収されること、使用中のブロックが生存すること | 期待値不一致・例外 | 0 → 25 | 2 |
| [hash.rb](upstream/t/hash.rb) | キーの同値性、`eql?` の途中で要素が消えたときの検索、再帰する値の比較 | 実行時エラー | 0 → 49 | 0 |
| [indexerror.rb](upstream/t/indexerror.rb) | `IndexError` がクラスとして定義されていること | 期待値不一致・例外 | 0 → 1 | 0 |
| [integer.rb](upstream/t/integer.rb) | 整数演算、丸め、整数の上限・下限での Float との比較 | 実行時エラー | 1 → 44 | 1 |
| [iterations.rb](upstream/t/iterations.rb) | `while` と `until` の戻り値、値を伴う `break`、`next` で飛ばす反復 | 成功 | 4 → 4 | 0 |
| [kernel.rb](upstream/t/kernel.rb) | `raise`、`__send__`、オブジェクトの同一性、凍結 | 子プロセス異常終了 | 6 → 43 | 0 |
| [lang.rb](upstream/t/lang.rb) | 比較式を `and`、`or` でつないだときの条件分岐 | 成功 | 2 → 2 | 0 |
| [literals.rb](upstream/t/literals.rb) | 各基数の数値、ヒアドキュメント、配列・シンボルのリテラル | Rust panic | 1 → 10 | 2 |
| [localjumperror.rb](upstream/t/localjumperror.rb) | `LocalJumpError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [methods.rb](upstream/t/methods.rb) | メソッドの `alias` と `undef`、`method_added`、レシーバー付きメソッド内の定義 | 期待値不一致・例外 | 4 → 12 | 0 |
| [module.rb](upstream/t/module.rb) | `alias_method`、`include`・`prepend` の探索順、ブロック内の定数探索 | 期待値不一致・例外 | 6 → 65 | 0 |
| [nameerror.rb](upstream/t/nameerror.rb) | 未定義の名前を `alias` したときの `NameError#name`、明示的に渡した名前とメッセージ | 期待値不一致・例外 | 1 → 3 | 0 |
| [nil.rb](upstream/t/nil.rb) | `nil?`、論理演算、文字列化、`&.` による呼び出し | 期待値不一致・例外 | 4 → 9 | 0 |
| [nomethoderror.rb](upstream/t/nomethoderror.rb) | 未定義メソッドの呼び出しで発生する例外と、渡した引数を返す `NoMethodError#args` | 期待値不一致・例外 | 1 → 2 | 0 |
| [numeric.rb](upstream/t/numeric.rb) | 単項演算、絶対値、除算、`step` の刻み幅と戻り値 | 期待値不一致・例外 | 1 → 58 | 0 |
| [object.rb](upstream/t/object.rb) | `Object.class` と `Object.superclass` | 期待値不一致・例外 | 1 → 2 | 0 |
| [platform.rb](upstream/t/platform.rb) | `MRUBY_PLATFORM` が凍結済みの `cpu-os` 形式の文字列であること | 期待値不一致・例外 | 0 → 2 | 0 |
| [proc.rb](upstream/t/proc.rb) | `Proc.new`、引数の個数と分配、`to_proc`、捕捉した変数の寿命 | Rust panic | 1 → 15 | 0 |
| [range.rb](upstream/t/range.rb) | 端点と終端の除外、包含判定、列挙、NaN を含む比較 | 期待値不一致・例外 | 1 → 22 | 0 |
| [rangeerror.rb](upstream/t/rangeerror.rb) | `RangeError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [refinement.rb](upstream/t/refinement.rb) | Refinements 有効時の `using` のスコープとメソッド探索 | 実行時エラー | 0 → 0 | 1 |
| [regexperror.rb](upstream/t/regexperror.rb) | 上流で唯一の `assert` がコメントアウトされている。親クラスは `superclass.rb` で検査 | 成功 | 0 → 0 | 0 |
| [runtimeerror.rb](upstream/t/runtimeerror.rb) | `RuntimeError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [standarderror.rb](upstream/t/standarderror.rb) | `StandardError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [string.rb](upstream/t/string.rb) | UTF-8 の文字位置とバイト位置、無効なバイト列、部分文字列の置換・検索 | コンパイル段階で停止 | 0 → 102 | 1 |
| [superclass.rb](upstream/t/superclass.rb) | コアクラス・例外クラス28種の直接の親クラス | 期待値不一致・例外 | 0 → 28 | 0 |
| [symbol.rb](upstream/t/symbol.rb) | 式展開を含むシンボル、`==` の再定義、GC 後の名前の保持 | Rust panic | 0 → 10 | 0 |
| [syntax.rb](upstream/t/syntax.rb) | `__FILE__`・`__LINE__`、`super` の転送、多重代入、パターンマッチ、`defined?` | 子プロセス異常終了 | 7 → 120 | 0 |
| [sysfail.rb](upstream/t/sysfail.rb) | `SystemCallError` 未定義時に `mrb_sys_fail` が送出する `RuntimeError` のメッセージ | 期待値不一致・例外 | 0 → 0 | 1 |
| [true.rb](upstream/t/true.rb) | `true` のクラス、論理演算、文字列化 | 期待値不一致・例外 | 5 → 6 | 0 |
| [typeerror.rb](upstream/t/typeerror.rb) | `TypeError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [unicode.rb](upstream/t/unicode.rb) | `\uXXXX`、`\u{...}`、複数のコードポイントから生成する UTF-8 バイト列 | コンパイル段階で停止 | 0 → 3 | 0 |
| [version.rb](upstream/t/version.rb) | `MRUBY_REVISION` が凍結済みで、このビルドでは40桁の16進数であること | 期待値不一致・例外 | 0 → 1 | 0 |
| [vformat.rb](upstream/t/vformat.rb) | C の可変長引数を受け取る `mrb_vformat` の書式変換 | コンパイル段階で停止 | 0 → 0 | 1 |

[実行方法](README.md) · [スキップ13件の内訳](UNIMPLEMENTED.ja.md) · [Wasm と WASI](WASI.ja.md)
