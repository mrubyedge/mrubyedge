use mrubyedge::yamrb::{helpers::mrb_define_singleton_cmethod, vm::VM};

pub(super) fn install(vm: &mut VM) {
    vm.define_module("Mrbtest", None);
    mrb_define_singleton_cmethod(
        vm,
        vm.consts["Mrbtest"].clone(),
        "nofree_cstr?",
        super::unavailable("requires C static buffer ownership flags in mrb_str_to_cstr"),
    );
}
