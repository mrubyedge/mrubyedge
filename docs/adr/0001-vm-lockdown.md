# ADR 0001 — One-way VM lockdown for embedded Ruby

**Status** Proposed

## Context

An embedder can run a trusted Ruby prelude to define a DSL, evaluate user
configuration with [`VM::eval_rite`](../../mrubyedge/src/yamrb/vm.rs), and keep
the same VM alive for callbacks. For example, suppose the prelude provides
`on_up` and `on_down` to register two hooks.

```ruby
starts = 0
on_up(->(name) {
  starts += 1
  "#{name} up #{starts}"
})
on_down(->(name) { "#{name} down #{starts}" })
```

Calling the hooks for `web` in the order up, down, up should return
`web up 1`, `web down 1`, `web up 2`. The closures need to share a mutable
local. The embedder also needs the DSL's method definitions to stay intact.

A restriction scoped to the evaluation call ends too soon. A lambda can
install a method when called, long after configuration has returned. Even
asking a result for `inspect` can re-enter Ruby.

## Decision

Add an opt-in `lockdown` Cargo feature. The Rust embedder decides when to
permanently restrict a VM. In this proposed API, `prelude` and `user_script`
are separate RITE programs.

```rust,ignore
let mut vm = VM::try_open(&mut prelude)?;
vm.run()?;
vm.lockdown(LockdownPolicy::dsl())?;
let config = vm.eval_rite(&mut user_script)?;
```

Only the Rust embedder can lock the VM. Reject attempts to lock an active or
already locked VM. There is no unlock API. The policy remains in force across
returns, exceptions, later evaluations and host calls into Ruby. Code defined
during bootstrap runs under the same policy when called after lockdown.
To change policy, construct a fresh VM and register its callbacks again.

### Initial DSL policy

| Operation | Behavior after lockdown |
| --- | --- |
| Create or reopen classes, modules or singleton classes | Reject `CLASS`, `MODULE` and `SCLASS`. |
| Define, replace, alias or remove methods | Reject `DEF`, `TDEF`, `SDEF`, `ALIAS` and `UNDEF`. |
| Rebind constants, class variables or globals | Reject `SETCONST`, `SETMCNST`, `SETCV` and `SETGV`. |
| Change method tables or ancestry through built-ins | Deny `attr_reader`, `attr_writer`, `attr_accessor`, `include` and `extend`. |
| Dispatch by a user-supplied name | Deny `send`, `__send__` and `public_send`, including optional compatibility implementations. |
| Call existing methods, create closures and update captured locals | Allow ordinary sends, `LAMBDA`, `BLOCK` and `SETUPVAR` under the same policy. |

Ordinary instance and collection state stays mutable. Preventing constant
reassignment still allows a caller to modify an array held by a constant.
Embedders must keep sensitive mutable objects out of reach.

### Enforcement

The bytecode emitted by mruby-compiler2 illustrates why we need two checks.

| Ruby source | Relevant instructions | Decision |
| --- | --- | --- |
| The `on_up` hook above | `LAMBDA`, `SSEND` and a nested `SETUPVAR` | Allow registration and the counter update. |
| `-> { def added; 42; end }` | `LAMBDA` with `TDEF` in the child IREP | Reject the program before registration. |
| `Object.attr_reader(:port)` | `GETCONST`, `LOADSYM`, `SEND` | Reject the method installation at runtime. |

Blocking the Ruby method `send` must leave the `SEND` and `SSEND` instruction
families available for ordinary method calls.

1. **Check each submitted program before execution.** On a locked VM, `run`
   and `eval_rite` walk the decoded `IREP` and every child in `IREP::reps`.
   Reject forbidden instructions even in an uncalled block or a branch that
   never runs. Use the [decoded opcodes](../../mrubyedge/src/rite/insn.rs) and
   report the offending instruction's original byte offset within its IREP.
2. **Guard operations at runtime.** Apply the same instruction policy to
   previously loaded code. Check method and ancestor changes before mutation,
   including [native accessors](../../mrubyedge/src/yamrb/prelude/class.rs).
   A prelude alias for a restricted built-in must retain its restriction.
   Reject prohibited names before falling back to `method_missing`. Check the
   resolved operation on both [cache hits and misses](../../mrubyedge/src/yamrb/optable.rs)
   before any inline fast path.
   Keep the instruction rules shared between validation and execution.
3. **Cover every entry into Ruby.** Normal calls, `super`, `Proc#call`, `yield`,
   native iterators and [Rust helpers](../../mrubyedge/src/yamrb/helpers.rs)
   such as `mrb_funcall` and `mrb_call_block` must observe the VM policy.
   A helper that calls Ruby during result conversion follows the same rule.

A violation must fail the current invocation before the denied operation takes
effect. Report a distinct policy error to the embedder with the operation and,
when available, the bytecode location. Ruby `rescue` must not turn a violation
into a successful invocation. Earlier state changes are not rolled back.

## Scope and consequences

- **mruby/edge** enforces the Ruby rules above. The compiler, Rust embedder
  and native extensions are trusted. The policy assumes well-formed bytecode.
  Raw Rust access to VM internals remains privileged.
- **The application** owns configuration validation, JSON conversion, hook IDs
  and the point at which registration closes. It can keep the `Proc` objects in
  their originating VM and pass only IDs to the host. A reload replaces both
  the VM and its hook registry. A rejected configuration must never go live.
- **The runtime or host** controls CPU and memory budgets and access to external
  resources. In a Wardite embedding, Wasm fuel and memory limits belong in
  Wardite. The existing [`insn-limit` feature](../../mrubyedge/README.md#cargo-features)
  counts Ruby instructions and does not cover compilation or native work.

Lockdown grants no I/O permissions. A future optional `File` adapter could
support `File.open("/logs/events.log", "a")` when the host grants append access.
The host must enforce directory containment and allowed operations. A DSL
cannot grant itself access by naming a path. Keep this adapter separate from
the initial VM change so lockdown works in native and WASI-free builds.

## Alternatives considered

- **Temporarily restrict evaluation.** This leaves a later hook call outside
  the restricted period. Capturing a policy in each `RProc` and combining it
  with the caller's policy could support mixed trust levels, at the cost of
  tracking permissions across every call and unwind. The one-way transition
  avoids that complexity for a VM dedicated to one configuration.
- **Validate bytecode only.** This misses changes made by native methods
  and calls into code loaded before lockdown.

## Implementation and acceptance

1. Add the feature, VM state, violation reporting and recursive checks. Test
   active and repeated transitions, two independent VMs, nested definitions
   and rejection before the first top-level side effect.
2. Add runtime guards before exposing the feature for use. Warm a method
   cache during bootstrap and call the same site after lockdown. Test a
   pre-existing alias, a native accessor and a forbidden operation inside a
   retained callback with `rescue`. Verify that the host sees a violation and
   the denied operation leaves method lookup, ancestry and bindings unchanged.
3. Exercise the counter example across separate host calls on native and Wasm
   builds. Check the same policy with and without `ruby-compat`. Repeat with a
   callback that raises, then verify lockdown is still active.
4. Compare feature off, feature on with an unlocked VM, and locked execution
   using the same allowed workload. Record Wasm size, configuration load time
   and repeated callback cost. Keep existing behavior for unlocked VMs.
