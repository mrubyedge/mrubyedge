use super::{argument, unavailable};
use mrubyedge::{
    Error,
    yamrb::{
        helpers::mrb_define_singleton_cmethod,
        value::{RObject, RValue},
        vm::VM,
    },
};

pub(super) fn install(vm: &mut VM) {
    vm.define_module("AryShared", None);
    let ary = vm.consts["AryShared"].clone();
    mrb_define_singleton_cmethod(
        vm,
        ary.clone(),
        "heap_empty?",
        Box::new(|_, args| {
            let RValue::Array(items) = &argument(args, 0)?.value else {
                return Err(Error::TypeMismatch);
            };
            let items = items.borrow();
            Ok(RObject::boolean_rc(
                items.is_empty() && items.capacity() > 0,
            ))
        }),
    );
    mrb_define_singleton_cmethod(
        vm,
        ary,
        "copy_ptr_null?",
        unavailable("mrb_ary_make_shared_copy exposes a C shared-buffer pointer"),
    );
}
