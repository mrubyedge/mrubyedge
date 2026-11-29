use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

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
    mrb_define_cmethod(vm, exp_class.clone(), "initialize", Box::new(initialize));
    mrb_define_cmethod(
        vm,
        vm.get_class_by_name("NameError"),
        "name",
        Box::new(|vm, _| {
            Ok(get(vm)?
                .name
                .borrow()
                .clone()
                .unwrap_or_else(RObject::nil_rc))
        }),
    );
    mrb_define_cmethod(
        vm,
        vm.get_class_by_name("NoMethodError"),
        "args",
        Box::new(|vm, _| {
            Ok(get(vm)?
                .args
                .borrow()
                .clone()
                .unwrap_or_else(RObject::nil_rc))
        }),
    );
    mrb_define_cmethod(
        vm,
        exp_class.clone(),
        "backtrace",
        Box::new(mrb_exception_backtrace),
    );
    mrb_define_cmethod(vm, exp_class, "message", Box::new(mrb_exception_message));
}

pub fn mrb_exception_message(vm: &mut VM, _: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let e = get(vm)?;
    Ok(RObject::string(e.message.borrow().clone()).to_refcount_assigned())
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

fn get(vm: &mut VM) -> Result<Rc<RException>, Error> {
    match &vm.getself()?.value {
        RValue::Exception(e) => Ok(e.clone()),
        _ => Err(Error::TypeMismatch),
    }
}

pub(crate) fn allocate(class: Rc<RClass>) -> RObject {
    let name = class.full_name();
    RObject::exception(Rc::new(RException {
        class,
        error_type: RefCell::new(Error::TaggedError(name.clone(), name.clone())),
        message: RefCell::new(name),
        has_message: Cell::new(false),
        raised_trace: RefCell::new(None),
        name: RefCell::new(None),
        args: RefCell::new(None),
        backtrace: Vec::new(),
    }))
}

fn initialize(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let e = get(vm)?;
    let name = e.class.full_name();
    let msg = match args.first() {
        None => name.clone(),
        Some(x) if x.is_nil() => name.clone(),
        Some(x) => String::try_from(x.as_ref())?,
    };
    e.error_type.replace(Error::TaggedError(name, msg.clone()));
    e.has_message.set(args.first().is_some_and(|v| !v.is_nil()));
    e.message.replace(msg);
    e.name.replace(args.get(1).cloned());
    e.args.replace(args.get(2).cloned());
    vm.getself()
}
