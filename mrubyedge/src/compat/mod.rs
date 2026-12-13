//! Optional Ruby standard-library compatibility layer. Enable the
//! `ruby-compat` feature and call [`register`] after creating a VM.

mod comparable;
mod exceptions;
mod util;

#[cfg(test)]
mod tests;

use crate::Error;
use crate::yamrb::vm::VM;

/// Registers the compatibility classes and methods on `vm`.
pub fn register(vm: &mut VM) -> Result<(), Error> {
    comparable::register(vm)?;
    exceptions::register(vm)?;
    Ok(())
}
