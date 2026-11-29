//! Native equivalents of the test-driver methods called by the upstream Ruby files.
use std::rc::Rc;

use mrubyedge::{
    Error,
    yamrb::{
        value::{RFn, RObject},
        vm::VM,
    },
};

type Value = Rc<RObject>;

mod array;
mod env;
mod exception;
mod gc;
mod kernel;
mod string;
mod sysfail;
mod vformat;

fn argument(args: &[Value], index: usize) -> Result<&Value, Error> {
    args.get(index)
        .ok_or_else(|| Error::ArgumentError("missing fixture argument".into()))
}

fn unavailable(reason: &'static str) -> RFn {
    Box::new(move |_, _| Err(Error::TaggedError("MRubyTestSkip".into(), reason.into())))
}

pub(super) fn install(vm: &mut VM) {
    sysfail::install(vm);
    string::install(vm);
    env::install(vm);
    kernel::install(vm);
    exception::install(vm);
    array::install(vm);
    gc::install(vm);
    vformat::install(vm);
}
