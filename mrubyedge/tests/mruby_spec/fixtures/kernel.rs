use super::argument;
use mrubyedge::yamrb::{helpers::mrb_define_cmethod, vm::VM};

pub(super) fn install(vm: &mut VM) {
    let object = vm.object_class.clone();
    mrb_define_cmethod(
        vm,
        object,
        "__iv_set_hidden",
        Box::new(|vm, args| {
            let name = argument(args, 0)?.intern()?.name;
            let value = argument(args, 1)?.clone();
            vm.getself()?.set_ivar(name, value.clone());
            Ok(value)
        }),
    );
}
