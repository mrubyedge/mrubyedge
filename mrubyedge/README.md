# mrubyedge

[![crates.io](https://img.shields.io/crates/v/mrubyedge.svg)](https://crates.io/crates/mrubyedge)
[![docs.rs](https://docs.rs/mrubyedge/badge.svg)](https://docs.rs/mrubyedge)

A pure-Rust reimplementation of the mruby VM that keeps its core execution engine `no_std`-friendly while striving for behavioral compatibility with upstream mruby.

## Overview

mruby/edge is an mruby-compatible virtual machine implementation written in Rust, specifically designed for WebAssembly environments and embedded systems. It aims to provide:

- **WebAssembly-first design**: Optimized for running Ruby code in browsers and edge computing environments
- **Lightweight runtime**: Minimal footprint and binary size suitable for constrained environments
- **`no_std` core**: Can run in environments without standard library support
- **mruby compatibility**: Executes mruby bytecode (`.mrb` files) and Ruby source code
- **Rust safety**: Built with Rust for memory safety and reliability

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
mrubyedge = "2.2.0"
```

## Usage

### Running Precompiled Bytecode

Load and execute a `*.mrb` file produced by mruby 4.0's `mrbc`. A chunk whose
header does not say `RITE0400` is refused, so mruby 3.x bytecode has to be
recompiled:

```rust
use mrubyedge::rite;
use mrubyedge::yamrb::vm;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let script = std::fs::read("script.mrb")?;
    let mut rite = rite::load(&script)?;
    let mut vm = vm::VM::open(&mut rite);
    let value = vm.run()?;
    println!("{:?}", value);
    Ok(())
}
```

### Creating VMs Programmatically

You can also construct IREP (internal representation) structures directly:

```rust
use mrubyedge::yamrb::{op, vm, value::RSym};
use mrubyedge::rite::insn::{Fetched, OpCode};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let irep = vm::IREP {
        __id: 0,
        nlocals: 0,
        nregs: 7,
        rlen: 0,
        code: vec![
            op::Op { code: OpCode::LOADI_1, operand: Fetched::B(1), pos: 0, len: 2 },
            op::Op { code: OpCode::LOADI_2, operand: Fetched::B(2), pos: 2, len: 2 },
            op::Op { code: OpCode::ADD, operand: Fetched::B(1), pos: 4, len: 2 },
            op::Op { code: OpCode::STOP, operand: Fetched::Z, pos: 6, len: 1 },
        ],
        syms: vec![],
        pool: Vec::new(),
        reps: Vec::new(),
        catch_target_pos: Vec::new(),
    };

    let mut vm = vm::VM::new_by_raw_irep(irep);
    let value = vm.run()?;
    println!("{:?}", value);
    Ok(())
}
```

## Debug locations and backtraces

RITE bytecode compiled with a `DBG` section retains source filenames and line
numbers in each VM `IREP`, including nested methods and blocks. The
`IREP::debug_line` and `IREP::debug_filename` methods take an original bytecode
offset, not an index into `IREP::code`; use `Op::pos` when starting from a decoded
instruction. Missing debug information and out-of-range offsets return `None`.

Exceptions capture their source frames before unwinding. Ruby code can read
`error.backtrace`, an array of strings such as `example.rb:12:in calculate`,
ordered from the innermost frame to the caller. Blocks use the name `<block>`.
`ensure` propagation and `raise error` preserve the original trace. Ruby frames
without debug information are omitted; a failing native method without a known
source location uses `(unknown):0:in method_name`.

Rust callers can inspect `vm.exception.as_ref().map(|error| &error.backtrace)`
after `VM::run` or `VM::eval_rite` returns an error. `VM::backtrace()` captures the
currently executing Ruby stack instead. Source locations require debug bytecode;
the default `mruby-compiler2-sys` compilation API does not emit a `DBG` section.

## Opt-in Ruby standard-library compatibility

The `ruby-compat` Cargo feature adds an optional layer of Ruby
standard-library methods that the core prelude does not implement, such as
`String#gsub`, `Array#take`, `Enumerable#filter_map`, `Comparable`, `Math` and
the standard exception subclasses. The feature is off by default and leaves the
core VM unchanged. Register the layer after building a VM:

```toml
[dependencies]
mrubyedge = { version = "2.2.0", features = ["ruby-compat"] }
```

```rust
use mrubyedge::yamrb::vm;

let mut vm = vm::VM::empty();
mrubyedge::compat::register(&mut vm)?;
```

## Opt-in big integers

The `bigint` Cargo feature enables arbitrary-precision integers backed by
`num-bigint`. It is off by default and adds no dependencies to a default build.
With the feature enabled, big integer literals are materialized as `Integer`
values, arithmetic promotes on `i64` overflow, and `2 ** 100` produces an exact
big integer:

```toml
[dependencies]
mrubyedge = { version = "2.2.0", features = ["bigint"] }
```

```ruby
a = 99999999999999999999999
a * 2          # => 199999999999999999999998
2 ** 100       # => 1267650600228229401496703205376
a.to_f         # saturates at Infinity for huge magnitudes
```

Without the feature, loading bytecode that contains a big integer literal
returns an error whose message names the missing `bigint` feature from
`VM::try_open` (or `VM::run` when using `VM::open`); it never panics. Integer
division and `%` keep their existing truncating semantics, and big integers
follow the same rule. BigInt division by zero raises `ZeroDivisionError`,
whereas plain Integer division still panics. Bitwise operators, shifts, `chr`
and `times` on large big integers remain unsupported. Enabling `ruby-compat`
without `bigint` keeps `succ`/`pred` raising `RangeError` on `i64` overflow.

## Use Cases

- **Embedded Systems**: Run Ruby in resource-constrained devices
- **WebAssembly Applications**: Deploy Ruby code in browsers and serverless environments
- **Edge Computing**: Lightweight Ruby runtime for edge nodes
- **Rust Integration**: Embed Ruby scripting in Rust applications

## CLI Tool

For a command-line interface to compile and run Ruby scripts, see [mrubyedge-cli](../mrubyedge-cli).

## Documentation

- [API Documentation](https://docs.rs/mrubyedge)
- [GitHub Repository](https://github.com/mrubyedge/mrubyedge)
- [Ruby Compatibility Coverage](./COVERAGE.md)
- [Upstream mruby compatibility tests](./tests/mruby_spec/README.md)

## License

See the [LICENSE](../LICENSE) file in the repository root.
