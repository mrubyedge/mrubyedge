use std::rc::Rc;

use crate::{
    Error,
    yamrb::{helpers::mrb_define_cmethod, value::*, vm::VM},
};

pub(crate) fn initialize_exception(vm: &mut VM) {
    let exp_class: Rc<RClass> = vm.define_standard_class("Exception");
    let _ = vm.define_standard_class_with_superclass("InternalError", exp_class.clone());

    // fill in ruby's standard exceptions:
    let std_exp_class: Rc<RClass> =
        vm.define_standard_class_with_superclass("StandardError", exp_class.clone());
    let runtime_error =
        vm.define_standard_class_with_superclass("RuntimeError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("FrozenError", runtime_error);
    let _ = vm.define_standard_class_with_superclass("TypeError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("ArgumentError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("LocalJumpError", std_exp_class.clone());
    vm.define_standard_class_with_superclass("IndexError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("RangeError", std_exp_class.clone());
    let _ =
        vm.define_standard_class_with_superclass("NoMatchingPatternError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("ZeroDivisionError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("NoMemoryError", exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("ScriptError", exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("LoadError", exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("NotImplementedError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("SyntaxError", exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("SecurityError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("SignalException", exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("Interrupt", exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("SystemExit", exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("SystemStackError", exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("SystemCallError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("NoMethodError", std_exp_class.clone());
    let _ = vm.define_standard_class_with_superclass("NameError", std_exp_class.clone());

    // Dummy class for 'break' control flow
    let _ = vm.define_standard_class("_Break");
    let _ = vm.define_standard_class("_BlockReturn");
    let _ = vm.define_standard_class("_UnwindJump");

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
            let message = e.as_ref().message.clone();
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
