//! Prelude that wires up the built-in Ruby-like standard library for yamrb.
//! Each submodule exposes initializers that install core classes and constants
//! into a [`VM`] so user bytecode starts with the expected environment.

use super::vm::VM;

pub mod array;
pub mod class;
mod collection;
pub(crate) mod defined;
pub mod enumerable;
pub mod exception;
pub mod falseclass;
pub mod float;
pub(crate) mod gc;
pub mod hash;
pub mod integer;
pub mod module;
pub mod nilclass;
pub mod numeric;
pub mod object;
pub mod proc;
pub mod range;
pub mod shared_memory;
pub mod string;
pub mod symbol;
pub mod trueclass;

#[cfg(feature = "mruby-random")]
pub mod rand;

#[cfg(feature = "mruby-regexp")]
pub mod regexp;

pub fn prelude(vm: &mut VM) {
    object::initialize_object(vm);
    module::initialize_module(vm);
    class::initialize_class(vm);
    object::initialize_kernel(vm);
    exception::initialize_exception(vm);
    numeric::initialize_numeric(vm);
    integer::initialize_integer(vm);
    nilclass::initialize_nilclass(vm);
    trueclass::initialize_trueclass(vm);
    falseclass::initialize_falseclass(vm);
    symbol::initialize_symbol(vm);
    proc::initialize_proc(vm);
    gc::initialize(vm);
    defined::initialize(vm);
    string::initialize_string(vm);
    enumerable::initialize_enumerable(vm);
    array::initialize_array(vm);
    hash::initialize_hash(vm);
    range::initialize_range(vm);
    shared_memory::initialize_shared_memory(vm);
    float::initialize_float(vm);
    // Duplicating a built-in class copies its allocator even though the
    // duplicate is a sibling of the original in the superclass chain.
    use super::value::RType;
    for (name, tt) in [
        ("Array", RType::Array),
        ("Hash", RType::Hash),
        ("String", RType::String),
        ("Exception", RType::Exception),
    ] {
        vm.get_class_by_name(name).instance_type.set(Some(tt));
    }
    #[cfg(feature = "mruby-random")]
    rand::initialize_rand(vm);
    #[cfg(feature = "mruby-regexp")]
    regexp::initialize_regexp(vm);
}
