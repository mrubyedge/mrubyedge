use mrubyedge::yamrb::{helpers::mrb_define_cmethod, vm::VM};

pub(super) fn install(vm: &mut VM) {
    let object = vm.object_class.clone();
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__gc_add_region_undersized",
        super::unavailable("mrb_gc_add_region accepts a raw C heap region"),
    );
}
