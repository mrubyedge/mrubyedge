use mrubyedge::{
    Error,
    yamrb::{
        helpers::{mrb_define_class_cmethod, mrb_define_cmethod},
        value::{RException, RObject},
        vm::VM,
    },
};
use std::rc::Rc;
type Value = Rc<RObject>;

fn unimplemented_method(vm: &mut VM, _: &[Value]) -> Result<Value, Error> {
    let description = "function is unimplemented on this machine";
    let name = vm
        .current_breadcrumb
        .as_ref()
        .and_then(|frame| frame.caller.as_ref());
    let message = name.map_or_else(
        || description.to_owned(),
        |name| format!("{name}() {description}"),
    );
    Err(Error::TaggedError("NotImplementedError".into(), message))
}

pub(super) fn install(vm: &mut VM) {
    let test = vm.define_class("TestNotImplement", None, None);
    mrb_define_cmethod(vm, test.clone(), "gone", Box::new(unimplemented_method));
    mrb_define_class_cmethod(vm, test.clone(), "gone", Box::new(unimplemented_method));
    test.mark_unimplemented("gone");
    RObject::class_singleton(test.clone(), vm).mark_unimplemented("gone");
    let result = unimplemented_method(vm, &[]);
    let raised = result.is_err();
    let result = result.unwrap_or_else(|err| {
        RObject::exception(Rc::new(RException::from_error(vm, &err))).to_refcount_assigned()
    });
    test.consts
        .borrow_mut()
        .insert("NAMELESS_RAISED".into(), RObject::boolean_rc(raised));
    test.consts
        .borrow_mut()
        .insert("NAMELESS_RESULT".into(), result);
}
