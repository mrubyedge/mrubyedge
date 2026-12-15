# mrubyedge

[![crates.io](https://img.shields.io/crates/v/mrubyedge.svg)](https://crates.io/crates/mrubyedge)
[![docs.rs](https://docs.rs/mrubyedge/badge.svg)](https://docs.rs/mrubyedge)

The `mrubyedge` crate runs mruby bytecode in Rust applications and WebAssembly
modules. The VM reads compiled `.mrb` files. Use
[`mrbedge`](https://github.com/mrubyedge/mrubyedge/tree/master/mrubyedge-cli)
or mruby 4.0's `mrbc` to compile Ruby source to the supported `RITE0400`
format. Recompile any mruby 3.x bytecode from source before loading it.

## Run bytecode in a Rust application

From a Rust binary project's root, add the VM and compile a Ruby expression.
These commands assume you have installed `mrubyedge-cli`.

```sh
cargo add mrubyedge@2.2
echo '6 * 7' > answer.rb
mrbedge compile-mrb answer.rb
```

Put the following in `src/main.rs` and run `cargo run`. The VM returns the
value of the last Ruby expression as an `Rc<RObject>`.

```rust
use mrubyedge::{VM, load};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("answer.mrb")?;
    let mut rite = load(&bytes)?;
    let mut vm = VM::try_open(&mut rite)?;
    let result = vm.run()?;
    let answer: i64 = result.as_ref().try_into()?;
    assert_eq!(answer, 42);
    Ok(())
}
```

Use `load(include_bytes!("../answer.mrb"))?` to bundle the bytecode at build time.
The [repository example](https://github.com/mrubyedge/mrubyedge#call-the-same-ruby-method-from-rust)
shows how to pass arguments to a Ruby method with `mrb_funcall`. For a VM
constructed directly from instructions, see
[`examples/newvm.rs`](https://github.com/mrubyedge/mrubyedge/blob/master/mrubyedge/examples/newvm.rs).

## Cargo features

| Feature | Effect |
| --- | --- |
| `wasi` (default) | Register `puts`, `p`, and `debug` on `Object`. |
| `mrubyedge-debug` (default) | Enable VM debug checks. Also enables `wasi`. |
| `mruby-random` | Add `Random`. |
| `mruby-regexp` | Add `Regexp` and matching support. |
| `ruby-compat` | Provide additional Ruby methods through explicit registration. |
| `bigint` | Enable arbitrary-precision integers. |
| `insn-limit` | Limit instruction execution. Set `MRUBYEDGE_INSN_LIMIT` at build time. |

For a Wasm build without WASI, disable the default features as well as
selecting `no-wasi`. Enabling `no-wasi` alone leaves `wasi` enabled.

```toml
[dependencies]
mrubyedge = { version = "2.2", default-features = false, features = ["no-wasi"] }
```

## Debug locations and backtraces

Compile with mruby 4.0's `mrbc -g -o answer.mrb answer.rb` to include debug information.

RITE bytecode compiled with a `DBG` section retains source filenames and line
numbers in each VM `IREP`, including nested methods and blocks. The
`IREP::debug_line` and `IREP::debug_filename` methods take an original bytecode
offset. Use `Op::pos` when starting from a decoded instruction. Missing
debug information and out-of-range offsets return `None`.

Exceptions capture their source frames before unwinding. Ruby code can read
`error.backtrace`, an array of strings such as `example.rb:12:in calculate`,
ordered from the innermost frame to the caller. Blocks use the name `<block>`.
`ensure` propagation and `raise error` preserve the original trace. Ruby frames
without debug information are omitted. A failing native method without a known
source location uses `(unknown):0:in method_name`.

Rust callers can inspect `vm.exception.as_ref().map(|error| &error.backtrace)`
after `VM::run` or `VM::eval_rite` returns an error. `VM::backtrace()` captures the
currently executing Ruby stack instead. The default `mruby-compiler2-sys`
compilation API does not emit a `DBG` section.

## Opt-in Ruby standard-library compatibility

The `ruby-compat` Cargo feature adds an optional layer of Ruby
standard-library methods that the core prelude does not implement, such as
`String#gsub`, `Array#take`, `Enumerable#filter_map`, `Comparable`, `Math` and
the standard exception subclasses. The feature is off by default and leaves the
core VM unchanged. Register the layer on each VM before running Ruby code.

```toml
[dependencies]
mrubyedge = { version = "2.2", features = ["ruby-compat"] }
```

```rust
// After VM::try_open and before vm.run()
mrubyedge::compat::register(&mut vm)?;
```

## Opt-in big integers

The `bigint` Cargo feature enables arbitrary-precision integers backed by
`num-bigint`. It is off by default and adds no dependencies to a default build.
With the feature enabled, big integer literals are materialized as `Integer`
values, arithmetic promotes on `i64` overflow, and `2 ** 100` produces an exact
big integer.

```toml
[dependencies]
mrubyedge = { version = "2.2", features = ["bigint"] }
```

```ruby
a = 99999999999999999999999
a * 2          # => 199999999999999999999998
2 ** 100       # => 1267650600228229401496703205376
a.to_f         # saturates at Infinity for huge magnitudes
```

Without the feature, loading bytecode that contains a big integer literal
returns an error from `VM::try_open` (or `VM::run` when using `VM::open`).
Integer division and `%` keep their existing truncating semantics, and big integers
follow the same rule. BigInt division by zero raises `ZeroDivisionError`,
whereas plain Integer division still panics. Bitwise operators, shifts, `chr`
and `times` on large big integers remain unsupported. Enabling `ruby-compat`
without `bigint` keeps `succ`/`pred` raising `RangeError` on `i64` overflow.

## Documentation

- [API Documentation](https://docs.rs/mrubyedge)
- [GitHub Repository](https://github.com/mrubyedge/mrubyedge)
- [Ruby Compatibility Coverage](https://github.com/mrubyedge/mrubyedge/blob/master/mrubyedge/COVERAGE.md)
- [Upstream mruby compatibility tests](https://github.com/mrubyedge/mrubyedge/tree/master/mrubyedge/tests/mruby_spec)

## License

See the [LICENSE](https://github.com/mrubyedge/mrubyedge/blob/master/LICENSE) file in the repository root.
