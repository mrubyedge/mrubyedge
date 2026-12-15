# mrbedge

[![mrubyedge-cli on crates.io](https://img.shields.io/crates/v/mrubyedge-cli.svg)](https://crates.io/crates/mrubyedge-cli)

`mrbedge` is the command-line tool for [mruby/edge](https://github.com/mrubyedge/mrubyedge).
It runs Ruby locally, compiles Ruby to mruby bytecode, and builds WebAssembly
modules that expose Ruby methods to a host.

## Install

You need Rust and Cargo with edition 2024 support, a C compiler, and libclang.
The CLI uses `mruby-compiler2-sys` to build the bundled Ruby compiler.

```sh
cargo install mrubyedge-cli --locked
mrbedge --version
mrbedge -e 'puts 6 * 7'  # 42
```

To run from a checkout, use `cargo run -p mrubyedge-cli -- --help` from the
workspace root. To build the executable, run `cargo build --release -p mrubyedge-cli`
and use `target/release/mrbedge`.

## Run Ruby and inspect bytecode

```sh
echo 'puts "Hello from mruby/edge!"' > greeting.rb
mrbedge greeting.rb
mrbedge run greeting.rb
mrbedge compile-mrb greeting.rb -o greeting.mrb
mrbedge greeting.mrb
```

The `run` subcommand is optional. The CLI detects bytecode by its `RITE`
header. It targets mruby 4.0 (`RITE0400`). Recompile older bytecode from
Ruby source. Without `-o`, `compile-mrb` replaces the input extension with
`.mrb`.

To see the compiler's instructions, pass Ruby source to either command.

```sh
# Dump instructions, then run the program.
mrbedge run --dump-insns greeting.rb

# Dump instructions without running the program or writing a .mrb file.
mrbedge compile-mrb --dump-insns --skip-generate-mrb greeting.rb
```

Use `mrbedge repl` for an interactive session. Press Enter to evaluate,
Alt+Enter (Option+Enter on macOS) to continue on another line, or Ctrl+D
to quit. The REPL registers `Math` and `Time` in addition to the classes
available in `mrbedge run`.

## Build a WebAssembly module

`mrbedge wasm` compiles the Ruby source, generates Rust bindings, and runs
Cargo in a temporary directory. It needs a POSIX shell (`/bin/sh`), Cargo,
and the Rust target for your host. Cargo may fetch dependencies on the
first build.

| Host | Rust target | CLI option |
| --- | --- | --- |
| WASI Preview 1 runtime such as Wasmtime | `wasm32-wasip1` | Default |
| JavaScript with the WebAssembly API | `wasm32-unknown-unknown` | `--no-wasi` |

Choose an export for every build. Use `--fnname` for a single method with
no arguments and no return value exposed to the host. Use an `.export.rbs`
file for typed arguments, return values, or multiple methods. If the file
exists, it takes precedence over `--fnname`.

### Invoke a Ruby method with Wasmtime

Save this as `hello.rb`.

```ruby
def hello
  puts "Hello from mruby/edge!"
end
```

With Wasmtime installed, build and invoke the exported function.

```sh
rustup target add wasm32-wasip1
mrbedge wasm --fnname hello hello.rb -o hello.wasm
wasmtime run --invoke hello hello.wasm
# Hello from mruby/edge!
```

### Pass values between Ruby and JavaScript

See the [addition example](https://github.com/mrubyedge/mrubyedge#call-ruby-from-javascript-via-webassembly)
for an export with no host dependencies. To also call JavaScript from Ruby,
place the following three files in a directory whose path has no spaces.
The CLI reads a subset of RBS method signatures. Here, all arguments and
results cross the boundary as signed 32-bit integers.

**`score.rb`**

```ruby
def total(n)
  n + bonus(n)
end
```

**`score.export.rbs`** declares the function JavaScript can call.

```rbs
def total: (Integer) -> Integer
```

**`score.import.rbs`** declares the function JavaScript must provide.

```rbs
def bonus: (Integer) -> Integer
```

Build with Rust's Wasm linker. The list of imported symbols lets `rust-lld`
leave `bonus` for the host to resolve at instantiation.

```sh
rustup target add wasm32-unknown-unknown
echo bonus > imports.txt
RUSTFLAGS="-C link-arg=--allow-undefined-file=$PWD/imports.txt" \
  mrbedge wasm --no-wasi score.rb -o score.wasm
```

Save the following as `score.mjs` and run `node score.mjs` in that directory.

```js
import { readFileSync } from "node:fs";

const imports = { env: { bonus: n => n / 2 } };
const { instance } = await WebAssembly.instantiate(
  readFileSync("score.wasm"),
  imports
);
console.log(instance.exports.total(28)); // 42
```

### Build options

- `--no-wasi` omits the VM's `puts`, `p`, and `debug` methods. Return values
  or call an imported function to communicate with the host.
- `-F mruby-regexp` enables regular expressions in the generated module.
  Repeat `-F` for each additional [VM feature](https://github.com/mrubyedge/mrubyedge/tree/master/mrubyedge#cargo-features).
  The CLI's local `run` and `repl` commands already enable `mruby-regexp` and
  `mruby-random`.
- `--mruby-edge-version '=2.2.0'` pins the VM in the generated Cargo project.
  By default Cargo resolves the version requirement `>= 1` independently of
  the installed CLI.
- `--verbose` prints the bytecode, generated Rust, and Cargo output.
  `--skip-cleanup` keeps the temporary project after a successful build.

## License

[BSD 3-Clause](https://github.com/mrubyedge/mrubyedge/blob/master/LICENSE)
