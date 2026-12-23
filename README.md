# mruby/edge

[![VM on crates.io](https://img.shields.io/crates/v/mrubyedge.svg?label=mrubyedge)](https://crates.io/crates/mrubyedge)
[![CLI on crates.io](https://img.shields.io/crates/v/mrubyedge-cli.svg?label=mrubyedge-cli)](https://crates.io/crates/mrubyedge-cli)
[![Rust API](https://docs.rs/mrubyedge/badge.svg)](https://docs.rs/mrubyedge/)

mruby/edge is a Rust implementation of the mruby virtual machine designed for
WebAssembly. You can run Ruby locally with `mrbedge`, export Ruby methods as
WebAssembly functions, or embed the VM in a Rust application.

[Try the playground](https://mrubyedge.github.io/playground/) ·
[CLI guide](./mrubyedge-cli/README.md) ·
[Embedding guide](./mrubyedge/README.md) ·
[Compatibility report](https://mrubyedge.github.io/mruby-spec/)

## Run Ruby locally

Install Rust with Cargo (edition 2024 support), a C compiler, and libclang.
The CLI builds the Ruby compiler from source. You don't need a separate
Ruby or mruby installation.

```sh
cargo install mrubyedge-cli --locked
mrbedge -e 'puts "Hello from mruby/edge!"'
mrbedge repl
```

Type `exit` or press Ctrl+D to leave the REPL. The CLI compiles Ruby source
to mruby bytecode and runs it on the Rust VM. You can run a file directly
or save the bytecode and run it later.

```sh
echo 'puts 6 * 7' > answer.rb
mrbedge answer.rb   # 42
mrbedge compile-mrb answer.rb
mrbedge answer.mrb  # 42
```

## Call Ruby from JavaScript via WebAssembly

Save this method in `add.rb`.

```ruby
def add(a, b)
  a + b
end
```

Place `add.export.rbs` next to it. The signature tells the CLI which method to
export and how to pass values across the Wasm boundary. Here, each `Integer`
maps to a WebAssembly `i32`.

```rbs
def add: (Integer, Integer) -> Integer
```

With rustup and Node.js installed, run these commands in a POSIX shell.
The CLI uses Cargo to package the bytecode, VM, and exported function
in `add.wasm`. Use `--no-wasi` so Node.js can load the module directly.

```sh
rustup target add wasm32-unknown-unknown
mrbedge wasm --no-wasi add.rb -o add.wasm
```

Save the following as `run.mjs` and run `node run.mjs` in the same directory.

```js
import { readFileSync } from "node:fs";

const { instance } = await WebAssembly.instantiate(readFileSync("add.wasm"));
console.log(instance.exports.add(20, 22)); // 42
```

By default, `mrbedge wasm` targets WASI Preview 1 (`wasm32-wasip1`).
See the [CLI guide](./mrubyedge-cli/README.md) for a Wasmtime example,
the `--fnname` shortcut, and how to call host functions from Ruby.

## Call the same Ruby method from Rust

In a Rust binary project, put `add.rb` next to `Cargo.toml` and run the
following commands. The Rust VM loads the bytecode directly, so the RBS
file is only needed for the Wasm example.

```sh
cargo add mrubyedge@2.2
mrbedge compile-mrb add.rb -o add.mrb
```

Save this as `src/main.rs` and run `cargo run`. The first call to `vm.run()`
defines `add`. You can then call it repeatedly on the same VM.

```rust
use mrubyedge::{RObject, VM, load, yamrb::helpers::mrb_funcall};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rite = load(include_bytes!("../add.mrb"))?;
    let mut vm = VM::try_open(&mut rite)?;
    vm.run()?;

    let args = [RObject::integer_rc(20), RObject::integer_rc(22)];
    let result = mrb_funcall(&mut vm, None, "add", &args)?;
    let sum: i64 = result.as_ref().try_into()?;
    println!("{sum}"); // 42
    Ok(())
}
```

## Compatibility

The VM targets **mruby 4.0 bytecode** (`RITE0400`). Recompile mruby 3.x
bytecode from source with `mrbedge compile-mrb` or mruby 4.0's `mrbc`.

Ruby language and library support is partial. Use the
[built-in method list](./mrubyedge/COVERAGE.md) to look up a class and the
[opcode table](https://mrubyedge.github.io/mrubyedge/table.html) to check
individual instructions. The [compatibility report](https://mrubyedge.github.io/mruby-spec/)
shows how the native VM with default features handles upstream mruby's
Ruby core tests, including failures, skips, and interrupted files.

The [VM guide](./mrubyedge/README.md) covers optional features including
`bigint`, `ruby-compat`, `mruby-regexp`, and `mruby-random`. The CLI enables
regular expressions and random numbers for local execution. Wasm builds
select their features separately.

## Workspace

| Crate | Purpose |
| --- | --- |
| [`mrubyedge`](./mrubyedge) | Bytecode loader, VM, and built-in Ruby classes |
| [`mrubyedge-cli`](./mrubyedge-cli) | The `mrbedge` executable and Wasm build tools |
| [`mrubyedge-math`](./mruby-math) | Register `Math` with `mrubyedge_math::init_math` |
| [`mrubyedge-time`](./mruby-time) | Register `Time` with `mrubyedge_time::init_time` |
| [`mrubyedge-serde-json`](./mruby-serde-json) | Register `JSON` with `mrubyedge_serde_json::init_json` |

## Development

From the repository root, run the CLI from source and test the workspace.

```sh
cargo run -p mrubyedge-cli -- mrubyedge-cli/examples/hello.rb
cargo test --workspace
```

The [upstream mruby tests](./mrubyedge/tests/mruby_spec/README.md) run
separately. The [benchmark suite](./benchmarks/README.md) compares native
VM performance across Git revisions. With Python 3.11 or later, list the
workloads or compare the current commit with local changes.

```sh
python3 benchmarks/run.py --list
python3 benchmarks/run.py --ref HEAD --ref working-tree
```

[ADR 0001](./docs/adr/0001-vm-lockdown.md) proposes a one-way VM lockdown
for applications that retain Ruby callbacks after loading configuration.

## License

[BSD 3-Clause](./LICENSE). See also the [mruby/c license](./LICENSE.mrubyc)
and the [license for the upstream mruby tests](./mrubyedge/tests/mruby_spec/upstream/LICENSE).
