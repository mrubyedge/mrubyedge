use mrubyedge::{
    Error,
    yamrb::{value::RFn, vm::VM},
};

mod string;
mod sysfail;
mod vformat;

fn unavailable(reason: &'static str) -> RFn {
    Box::new(move |_, _| Err(Error::TaggedError("MRubyTestSkip".into(), reason.into())))
}

pub(super) fn install(vm: &mut VM) {
    sysfail::install(vm);
    string::install(vm);
    vformat::install(vm);
}
