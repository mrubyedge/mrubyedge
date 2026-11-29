# Host services used by the mruby core specs

The 48 Ruby files at revision `891d1d9dc90f1578eedd1003d645250d94eb07e9` contain no assertion that needs to read a host file, run a command, inspect the process environment, read a clock, or obtain system randomness. Their bytecode can be supplied by the embedder. The native test driver does use host services.

| Upstream case | What runs in the guest |
| --- | --- |
| `syntax.rb`, “External command execution.” | Installs a Ruby method named after the backtick operator, captures its arguments in an array and checks the resulting strings. |
| `codegen.rb`, “register window of calls (#3783)” | Checks that both literal and interpolated backticks raise `NotImplementedError`. |
| `syntax.rb`, “__FILE__” and “__LINE__” | Reads the filename and line embedded by the compiler. The compiler must receive the original filename. |
| `syntax.rb`, “defined? sees through a bare begin around one expression” | Queries an expression mentioning `puts`. The undefined argument makes the expression undefined without writing anything. |
| `exception.rb`, “Exception 7” | A `return` runs two `ensure` bodies and leaves the method before the `p :end` statement. |
| `platform.rb`, both `MRUBY_PLATFORM` tests | Inspects the frozen CPU–OS string supplied by the build. |
| `sysfail.rb`, “mrb_sys_fail without SystemCallError” | Selects a branch by class availability. The upstream fixture supplies error number 2 explicitly, so the assertion needs no failing system call. |
| `env.rb` | Exercises captured Ruby lexical environments. These values live in VM memory. |

## Running the driver on a Wasm host

| Native operation | Requirement if moved into a Wasm guest |
| --- | --- |
| Reading Ruby sources and writing compiler inputs, bytecode, logs and JSONL events | A WASI filesystem with preopened directories, or an embedder that provides bytes and collects events in memory. |
| `t_print` and diagnostic output | WASI standard output/error or callbacks supplied by the embedder. Pattern matching for `assert_match` runs in memory. |
| Looking up driver configuration (`MRUBYEDGE_SPEC_*`) | Environment access or configuration passed by the host. |
| Per-file timeouts | The native supervisor uses a monotonic clock and sleeps between checks. A Wasm embedder can enforce the timeout outside the guest. |
| Compiling with `mrbc` and launching an isolated child for each file | Keep these processes on the host. WASI Preview 1 does not provide a general child-process API. Instantiate a fresh VM for each file when running only the bytecode in Wasm. |

The crate's `wasi` Cargo feature enables output methods such as `puts` and `p` and can also be enabled in a native build. All 48 files also pass on native with that feature disabled. The Wasm library compiles for `wasm32-unknown-unknown` using the same feature selection.

```sh
python3 scripts/mruby_spec_report.py --no-default-features --features no-wasi
cargo check -p mrubyedge --target wasm32-unknown-unknown --no-default-features --features no-wasi
```
