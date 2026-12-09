use mrubyedge::yamrb::{helpers::mrb_define_singleton_cmethod, vm::VM};

pub(super) fn install(vm: &mut VM) {
    vm.define_module("TestVFormat", None);
    mrb_define_singleton_cmethod(
        vm,
        vm.consts["TestVFormat"].clone(),
        "z",
        super::unavailable("mrb_vformat consumes a C va_list; the Rust VM has no such API"),
    );
}
