# mruby コアテストのファイル別結果（PR #142）

上流 mruby `891d1d9` の同じ48ファイルを、mruby/edge の親コミット `7a5de2c` と改修後の `1b0a317` で実行した。ネイティブ VM のデフォルト構成で、ファイル単位の成功は **9 / 48 → 48 / 48**、成功した `assert` ブロックは **128 → 963**。ストレステストは改修前が無効、改修後が有効。改修後のスキップは13ブロックだった。[改修方針と全体の集計](COMPATIBILITY.ja.md)

「成功数」は、各実行で到達して成功した `assert` ブロックの件数（入れ子を含む）。改修前に途中で止まったファイルでは、停止後のブロックは集計されない。「失敗」は末尾まで実行して不一致や例外が残ったものを指す。旧レポートが `compile_error` と分類した3本は、いずれも実行ログでは RITE バイトコードの読み込み時に止まっていた。ファイル名のリンクから上流のテスト本文を読める。

## 構文・コード生成・ブロック

| ファイル | 主な検査 | 改修前の結果と代表例 | 成功数（前 → 後） | 改修後のスキップ |
| --- | --- | --- | ---: | --- |
| [bs_block.rb](upstream/t/bs_block.rb) | ブロックの引数分解、`yield`、外側のローカル変数 | 引数なしの `yield` を入れ子のブロック引数で受けると VM が panic | 32 → 46 | 0 |
| [bs_literal.rb](upstream/t/bs_literal.rb) | `true`、`false`、`nil`、シンボル、整数の基本的な値とクラス | 成功 | 9 → 9 | 0 |
| [codegen.rb](upstream/t/codegen.rb) | 127引数の呼び出し、代入先が255個を超える多重代入、レジスタ上の値の保持 | ブロック開始前の命令デコードで `InvalidOpCode` のため panic | 0 → 22 | 0 |
| [ensure.rb](upstream/t/ensure.rb) | `yield`、`break`、`return`、複合代入と組み合わせた `ensure` の戻り値 | 失敗。空の `ensure` を含む式で期待値 `[[1, nil, 2], 1, 2]` に対して `1` が返った | 4 → 6 | 0 |
| [iterations.rb](upstream/t/iterations.rb) | `while` と `until` の戻り値、値を伴う `break`、`next` で飛ばす反復 | 成功 | 4 → 4 | 0 |
| [lang.rb](upstream/t/lang.rb) | 比較式を `and`、`or` でつないだときの条件分岐 | 成功 | 2 → 2 | 0 |
| [literals.rb](upstream/t/literals.rb) | 各基数の数値、ヒアドキュメント、配列・シンボルのリテラル | `mrb_int` より大きい数を扱う検査中に減算がオーバーフローして panic | 1 → 10 | 2（Float 無効時のリテラル、多倍長整数が必要な値） |
| [proc.rb](upstream/t/proc.rb) | `Proc.new`、引数の個数と分配、`to_proc`、捕捉した変数の寿命 | ブロックなしの `Proc.new` で範囲外アクセスにより panic | 1 → 15 | 0 |
| [syntax.rb](upstream/t/syntax.rb) | `__FILE__`・`__LINE__`、`super` の転送、多重代入、パターンマッチ、`defined?` | `__FILE__` が `nil` を返し、後の `redo` の検査でスタックオーバーフローにより異常終了 | 7 → 120 | 0 |

## クラス・メソッド・組み込みオブジェクト

| ファイル | 主な検査 | 改修前の結果と代表例 | 成功数（前 → 後） | 改修後のスキップ |
| --- | --- | --- | ---: | --- |
| [basicobject.rb](upstream/t/basicobject.rb) | `BasicObject` の継承関係、クラスの再オープン、再定義した `==` | 失敗。`BasicObject` 定数を解決できなかった | 0 → 5 | 0 |
| [class.rb](upstream/t/class.rb) | 無名クラスの生成、初期化と複製、継承フック、可視性 | 失敗。ブロック付きの `Class.new { … }.new` でエラーになった | 16 → 49 | 0 |
| [false.rb](upstream/t/false.rb) | `false` のクラス、論理演算、文字列化 | 失敗。`FalseClass.method_defined?(:new)` を呼べなかった | 5 → 6 | 0 |
| [kernel.rb](upstream/t/kernel.rb) | `raise`、`__send__`、オブジェクトの同一性、凍結 | `Kernel` 定数が見つからず、後の `Kernel#raise` の検査でスタックオーバーフローにより異常終了 | 6 → 43 | 0 |
| [methods.rb](upstream/t/methods.rb) | メソッドの `alias` と `undef`、`method_added`、レシーバー付きメソッド内の定義 | 失敗。`undef` したメソッドの呼び出しで期待した例外が出なかった | 4 → 12 | 0 |
| [module.rb](upstream/t/module.rb) | `alias_method`、`include`・`prepend` の探索順、ブロック内の定数探索 | 失敗。`alias_method` や `class_eval` が未定義だった | 6 → 65 | 0 |
| [nil.rb](upstream/t/nil.rb) | `nil?`、論理演算、文字列化、`&.` による呼び出し | 失敗。`nil` の `&` や `^` が未定義だった | 4 → 9 | 0 |
| [object.rb](upstream/t/object.rb) | `Object.class` と `Object.superclass` | 失敗。親クラスとして期待する `BasicObject` 定数が未定義だった | 1 → 2 | 0 |
| [refinement.rb](upstream/t/refinement.rb) | Refinements 有効時の `using` のスコープとメソッド探索 | 機能の有無を調べる `const_defined?` が未定義で実行中断 | 0 → 0 | 1（Refinements 無効。冒頭で記録し、後続の条件付きテスト群には入らない） |
| [superclass.rb](upstream/t/superclass.rb) | コアクラス・例外クラス28種の直接の親クラス | 失敗。各クラスの存在を調べる `const_defined?` を呼べなかった | 0 → 28 | 0 |
| [true.rb](upstream/t/true.rb) | `true` のクラス、論理演算、文字列化 | 失敗。`TrueClass.method_defined?(:new)` を呼べなかった | 5 → 6 | 0 |

## 数値・文字列・コレクション

| ファイル | 主な検査 | 改修前の結果と代表例 | 成功数（前 → 後） | 改修後のスキップ |
| --- | --- | --- | ---: | --- |
| [array.rb](upstream/t/array.rb) | 添字での読み書き、ソート、再帰する配列の比較 | `Array#[]=` の検査で範囲外アクセスにより panic | 3 → 62 | 2（多倍長整数を返すソート比較、C 配列の共有バッファのポインタ） |
| [comparable.rb](upstream/t/comparable.rb) | `<=>` を使う比較演算と `between?`、比較できない値の扱い | 失敗。`Comparable` 定数が未定義だった | 0 → 7 | 0 |
| [enumerable.rb](upstream/t/enumerable.rb) | `all?`・`any?`、要素の検索、抽出、ソート | 失敗。ブロックを省略した `all?` と `any?` が例外になった | 6 → 23 | 0 |
| [float.rb](upstream/t/float.rb) | 浮動小数点演算、NaN の同一性と比較、丸め | ファイル冒頭の `Object.const_defined?(:Float)` で例外になり実行中断 | 0 → 31 | 0 |
| [hash.rb](upstream/t/hash.rb) | キーの同値性、`eql?` の途中で要素が消えたときの検索、再帰する値の比較 | テスト用クラスの定義で `alias_method` を呼べず、最初の検査の前に実行中断 | 0 → 49 | 0 |
| [integer.rb](upstream/t/integer.rb) | 整数演算、丸め、整数の上限・下限での Float との比較 | 除算で期待値 `-1` に対して `0` が返り、後に `const_defined?` が未定義で実行中断 | 1 → 44 | 1（`mrb_int` より大きい整数と NaN の比較） |
| [numeric.rb](upstream/t/numeric.rb) | 単項演算、絶対値、除算、`step` の刻み幅と戻り値 | 失敗。`Numeric` 定数が未定義で、これを継承するクラスも作れなかった | 1 → 58 | 0 |
| [range.rb](upstream/t/range.rb) | 端点と終端の除外、包含判定、列挙、NaN を含む比較 | 失敗。`begin`・`end`・`exclude_end?` が未定義で、包含判定にも不一致があった | 1 → 22 | 0 |
| [string.rb](upstream/t/string.rb) | UTF-8 の文字位置とバイト位置、無効なバイト列、部分文字列の置換・検索 | 実行前に RITE バイトコードの読み込みが `InvalidFormat` で停止 | 0 → 102 | 1（NUL 終端のない C の静的文字列バッファの所有権） |
| [symbol.rb](upstream/t/symbol.rb) | 式展開を含むシンボル、`==` の再定義、GC 後の名前の保持 | 式展開した文字列からシンボルを作る `INTERN` 命令が未実装で panic | 0 → 10 | 0 |
| [unicode.rb](upstream/t/unicode.rb) | `\uXXXX`、`\u{...}`、複数のコードポイントから生成する UTF-8 バイト列 | 実行前に RITE バイトコードの読み込みが `InvalidFormat` で停止 | 0 → 3 | 0 |

## 例外

| ファイル | 主な検査 | 改修前の結果と代表例 | 成功数（前 → 後） | 改修後のスキップ |
| --- | --- | --- | ---: | --- |
| [argumenterror.rb](upstream/t/argumenterror.rb) | 引数の過不足で発生する `ArgumentError` の型とメッセージ | 失敗。引数を取らない `nil.__id__` に引数を渡しても例外が出なかった | 1 → 9 | 0 |
| [exception.rb](upstream/t/exception.rb) | 例外の生成、メッセージ、`rescue` 中の GC、引数なしの `raise` による再送出 | `Exception.exception` が未定義で、後の `NameError` の検査でスタックオーバーフローにより異常終了 | 1 → 39 | 0 |
| [indexerror.rb](upstream/t/indexerror.rb) | `IndexError` がクラスとして定義されていること | 失敗。`IndexError` 定数が未定義だった | 0 → 1 | 0 |
| [localjumperror.rb](upstream/t/localjumperror.rb) | `LocalJumpError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [nameerror.rb](upstream/t/nameerror.rb) | 未定義の名前を `alias` したときの `NameError#name`、明示的に渡した名前とメッセージ | 失敗。`alias` が参照した `:bar` を例外から取り出せなかった | 1 → 3 | 0 |
| [nomethoderror.rb](upstream/t/nomethoderror.rb) | 未定義メソッドの呼び出しで発生する例外と、渡した引数を返す `NoMethodError#args` | 失敗。`NoMethodError#args` が未定義だった | 1 → 2 | 0 |
| [rangeerror.rb](upstream/t/rangeerror.rb) | `RangeError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [regexperror.rb](upstream/t/regexperror.rb) | 上流で唯一の `assert` がコメントアウトされている。親クラスは `superclass.rb` で検査 | 成功（実行するブロックは0件） | 0 → 0 | 0 |
| [runtimeerror.rb](upstream/t/runtimeerror.rb) | `RuntimeError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [standarderror.rb](upstream/t/standarderror.rb) | `StandardError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |
| [sysfail.rb](upstream/t/sysfail.rb) | `SystemCallError` 未定義時に `mrb_sys_fail` が送出する `RuntimeError` のメッセージ | 失敗。テスト用の `TestSysFail` 定数が未定義だった | 0 → 0 | 1（この構成では `SystemCallError` が定義済み） |
| [typeerror.rb](upstream/t/typeerror.rb) | `TypeError` がクラスとして定義されていること | 成功 | 1 → 1 | 0 |

## 実行環境・GC・C API

| ファイル | 主な検査 | 改修前の結果と代表例 | 成功数（前 → 後） | 改修後のスキップ |
| --- | --- | --- | ---: | --- |
| [env.rb](upstream/t/env.rb) | クロージャが捕捉した環境の特殊変数領域と、同じスコープの Proc 間での共有 | 失敗。環境を観測するテスト用メソッド `__env_svar?` などが未定義だった | 0 → 6 | 2（C の `mrb_close` 終了時フック、C マクロ `MRB_ENV_SET_BIDX` の引数評価回数） |
| [gc.rb](upstream/t/gc.rb) | GC の有効化としきい値、VM 命令の一時値が回収されること、使用中のブロックが生存すること | 失敗。`GC` 定数が未定義で、`GC.enable` などを呼べなかった | 0 → 25 | 2（C ヒープ領域のアラインメント、整数の桁あふれで生じる多倍長の一時値） |
| [platform.rb](upstream/t/platform.rb) | `MRUBY_PLATFORM` が凍結済みの `cpu-os` 形式の文字列であること | 失敗。`MRUBY_PLATFORM` 定数が未定義だった | 0 → 2 | 0 |
| [version.rb](upstream/t/version.rb) | `MRUBY_REVISION` が凍結済みで、このビルドでは40桁の16進数であること | 失敗。`MRUBY_REVISION` 定数が未定義だった | 0 → 1 | 0 |
| [vformat.rb](upstream/t/vformat.rb) | C の可変長引数を受け取る `mrb_vformat` の書式変換 | 実行前に RITE バイトコードの読み込みが `InvalidFormat` で停止 | 0 → 0 | 1（Rust VM には C の `va_list` を受け取る API がない） |
