# mrubyedge-serde-json

This crate adds a Ruby `JSON` class to mruby/edge using `serde_json`.

## Usage

Add both dependencies to `Cargo.toml`.

```toml
[dependencies]
mrubyedge = "2.2"
mrubyedge-serde-json = "0.3"
```

Register `JSON` after creating your [VM](https://github.com/mrubyedge/mrubyedge/tree/master/mrubyedge)
and before calling `vm.run()`.

```rust
mrubyedge_serde_json::init_json(&mut vm);
```

Ruby code can then use `JSON.generate` (alias `JSON.dump`) and `JSON.parse`
(alias `JSON.load`).

```ruby
JSON.generate({"answer" => 42})  # => '{"answer":42}'
JSON.parse(JSON.dump([6, 7]))[0] # => 6
```

Serialization supports integers, floats, strings, symbols, arrays, hashes,
booleans, and `nil`. Hash keys must be strings or symbols. For other objects
the serializer calls `to_json` and serializes the returned value. A missing
or failing `to_json` can panic in the Rust host.
