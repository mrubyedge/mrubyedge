# mrubyedge-time

This crate adds a Ruby `Time` class to mruby/edge.

## Usage

Add both dependencies to `Cargo.toml`.

```toml
[dependencies]
mrubyedge = "2.2"
mrubyedge-time = "0.3"
```

Register `Time` after creating your [VM](https://github.com/mrubyedge/mrubyedge/tree/master/mrubyedge)
and before calling `vm.run()`.

```rust
mrubyedge_time::init_time(&mut vm);
```

`Time.at` takes seconds since the Unix epoch and an optional nanosecond
component. It uses a UTC offset of zero.

```ruby
epoch = Time.at(0)
epoch.to_s          # => "1970-01-01 00:00:00 +0000"
(epoch + 3600).hour # => 1
Time.at(1, 42).nsec # => 42
```

## Clock source

`Time.now` calls `Time.__source`. Native and WASI builds provide a default
clock. On `wasm32-unknown-unknown`, supply a `Time.__source` method that
returns `[seconds_since_epoch, nanoseconds, utc_offset_in_seconds]` to use
`Time.now`. You can use `Time.at` without a clock.
