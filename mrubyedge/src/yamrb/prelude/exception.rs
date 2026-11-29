use std::rc::Rc;

use crate::{
    Error,
    yamrb::{helpers::mrb_define_cmethod, value::*, vm::VM},
};

pub(crate) fn initialize_exception(vm: &mut VM) {
    let exp_class = vm.define_standard_class("Exception");
    for (name, parent) in [
        ("InternalError", "Exception"),
        ("StandardError", "Exception"),
        ("RuntimeError", "StandardError"),
        ("FrozenError", "RuntimeError"),
        ("TypeError", "StandardError"),
        ("ArgumentError", "StandardError"),
        ("LocalJumpError", "StandardError"),
        ("RangeError", "StandardError"),
        ("RegexpError", "StandardError"),
        ("IndexError", "StandardError"),
        ("KeyError", "IndexError"),
        ("NoMatchingPatternError", "StandardError"),
        ("ZeroDivisionError", "StandardError"),
        ("NoMemoryError", "Exception"),
        ("ScriptError", "Exception"),
        ("LoadError", "ScriptError"),
        ("NotImplementedError", "ScriptError"),
        ("SyntaxError", "ScriptError"),
        ("SecurityError", "Exception"),
        ("SignalException", "Exception"),
        ("Interrupt", "SignalException"),
        ("SystemExit", "Exception"),
        ("SystemStackError", "Exception"),
        ("SystemCallError", "StandardError"),
        ("NameError", "StandardError"),
        ("NoMethodError", "NameError"),
    ] {
        vm.define_standard_class_with_superclass(name, vm.get_class_by_name(parent));
    }
    for name in ["_Break", "_BlockReturn", "_UnwindJump"] {
        vm.define_standard_class(name);
    }
    mrb_define_cmethod(
        vm,
        exp_class.clone(),
        "backtrace",
        Box::new(mrb_exception_backtrace),
    );
    mrb_define_cmethod(vm, exp_class, "message", Box::new(mrb_exception_message));
}

pub fn mrb_exception_message(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let exp = vm.getself()?;
    match &exp.value {
        RValue::Exception(e) => {
            let message = e.as_ref().message.borrow().clone();
            Ok(RObject::string(message).to_refcount_assigned())
        }
        _ => Err(Error::RuntimeError(
            "Exception#message must be called on an Exception".to_string(),
        )),
    }
}

pub fn mrb_exception_backtrace(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let receiver = vm.getself()?;
    match &receiver.value {
        RValue::Exception(exception) => Ok(RObject::array(
            exception
                .backtrace
                .iter()
                .map(|line| RObject::string(line.clone()).to_refcount_assigned())
                .collect(),
        )
        .to_refcount_assigned()),
        _ => Err(Error::RuntimeError(
            "Exception#backtrace must be called on an Exception".to_string(),
        )),
    }
}
