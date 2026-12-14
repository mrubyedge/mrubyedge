// Proc methods missing from the mrubyedge prelude.

use std::rc::Rc;

use crate::Error;
use crate::compat::util::class_rc;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall};
use crate::yamrb::value::RObject;
use crate::yamrb::vm::VM;

// Proc#===: case/when dispatch alias of call.
fn cm_proc_call_alias(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    mrb_funcall(vm, Some(this), "call", args)
}

// Proc#to_proc: identity.
fn cm_proc_to_proc(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    vm.getself()
}

// Proc#arity: reports -1 (accepts any count); precise arity needs irep
// introspection that the public API does not expose.
fn cm_proc_arity(_vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(RObject::integer_rc(-1))
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    let proc_class = class_rc(vm, "Proc")?;
    mrb_define_cmethod(vm, proc_class.clone(), "===", Box::new(cm_proc_call_alias));
    mrb_define_cmethod(vm, proc_class.clone(), "to_proc", Box::new(cm_proc_to_proc));
    mrb_define_cmethod(vm, proc_class, "arity", Box::new(cm_proc_arity));
    Ok(())
}
