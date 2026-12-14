//! Optional Ruby standard-library compatibility layer. Enable the
//! `ruby-compat` feature and call [`register`] after creating a VM.

mod array;
mod comparable;
mod enumerable;
mod exceptions;
mod hash;
mod math;
mod numeric;
mod object_ext;
mod proc_ext;
mod range_extras;
mod string;
mod symbol_ext;
mod util;

#[cfg(test)]
mod tests;

use std::rc::Rc;

use crate::Error;
use crate::yamrb::helpers::{mrb_call_block, mrb_funcall};
use crate::yamrb::value::{RObject, RValue};
use crate::yamrb::vm::VM;

/// Outcome of running a user block from a compat iterator.
pub(crate) enum BlockResult {
    /// The block returned normally with this value.
    Value(Rc<RObject>),
    /// The block executed `break v`; the iterator must stop and return v.
    Broke(Rc<RObject>),
}

/// Runs a block like a prelude iterator, translating `break v` into
/// `BlockResult::Broke` instead of letting the Break error escape the native
/// method. Consumes the pending exception, mirroring `each`/`times`.
pub(crate) fn call_block_catch_break(
    vm: &mut VM,
    block: &Rc<RObject>,
    args: &[Rc<RObject>],
) -> Result<BlockResult, Error> {
    match mrb_call_block(vm, block.clone(), None, args, 0) {
        Ok(v) => Ok(BlockResult::Value(v)),
        Err(Error::Break(v)) => {
            vm.exception.take();
            vm.break_landing.take();
            Ok(BlockResult::Broke(v))
        }
        Err(e) => Err(e),
    }
}

/// The caller's block rides as the trailing argument in this VM, as a Proc.
pub(crate) fn block_of(args: &[Rc<RObject>]) -> Option<Rc<RObject>> {
    args.last()
        .filter(|a| matches!(&a.value, RValue::Proc(_)))
        .cloned()
}

/// Positional-only view of the arguments (trailing block stripped).
pub(crate) fn pos_args(args: &[Rc<RObject>]) -> &[Rc<RObject>] {
    match block_of(args) {
        Some(_) => &args[..args.len() - 1],
        None => args,
    }
}

/// The trailing block, or an ArgumentError when none was given.
pub(crate) fn need_block(args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    block_of(args).ok_or_else(|| Error::ArgumentError("no block given".into()))
}

/// Equality through the element's own `==` (honors custom overrides).
pub(crate) fn rb_eq(vm: &mut VM, a: &Rc<RObject>, b: &Rc<RObject>) -> Result<bool, Error> {
    let res = mrb_funcall(vm, Some(a.clone()), "==", std::slice::from_ref(b))?;
    Ok(res.is_truthy())
}

/// Registers the compatibility classes and methods on `vm`.
pub fn register(vm: &mut VM) -> Result<(), Error> {
    array::register(vm)?;
    math::register(vm)?;
    comparable::register(vm)?;
    numeric::register(vm)?;
    object_ext::register(vm)?;
    proc_ext::register(vm)?;
    range_extras::register(vm)?;
    string::register(vm)?;
    symbol_ext::register(vm)?;
    enumerable::register(vm)?;
    hash::register(vm)?;
    exceptions::register(vm)?;
    Ok(())
}
