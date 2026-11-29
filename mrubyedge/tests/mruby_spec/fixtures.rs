use mrubyedge::{
    Error,
    yamrb::{value::RFn, vm::VM},
};

mod vformat;

fn unavailable(reason: &'static str) -> RFn {
    Box::new(move |_, _| Err(Error::TaggedError("MRubyTestSkip".into(), reason.into())))
}

pub(super) fn install(vm: &mut VM) {
    vformat::install(vm);
}
