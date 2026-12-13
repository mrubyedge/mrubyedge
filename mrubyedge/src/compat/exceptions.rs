// Missing exception classes plus Exception#new/message/to_s/inspect.

use std::rc::Rc;

use crate::Error;
use crate::compat::util::class_rc;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall};
use crate::yamrb::value::{RClass, RException, RObject, RValue};
use crate::yamrb::vm::VM;

fn subclass(vm: &mut VM, name: &str, base: &Rc<RClass>) {
    if vm.get_const_by_name(name).is_none() {
        vm.define_class(name, Some(base.clone()), None);
    }
}

// Exception#initialize(msg = nil): stores the text for message/to_s.
fn cm_exception_initialize(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    if let Some(msg) = args.first() {
        this.set_ivar("@__msg", msg.clone())?;
    }
    Ok(RObject::nil_rc())
}

fn exception_text(vm: &mut VM) -> Result<String, Error> {
    let this = vm.getself()?;
    let stored = this.get_ivar("@__msg");
    if !stored.is_nil() {
        if let RValue::String(b, _) = &stored.value {
            return Ok(String::from_utf8_lossy(&b.borrow()).to_string());
        }
        let s = mrb_funcall(vm, Some(stored), "to_s", &[])?;
        return Ok(String::try_from(s.as_ref()).unwrap_or_default());
    }
    match &this.value {
        RValue::Exception(e) => Ok(match &*e.error_type.borrow() {
            Error::TaggedError(_, msg) => msg.clone(),
            _ => e.message.clone(),
        }),
        _ => Ok(String::new()),
    }
}

// Exception#message: stored message or the internal one.
fn cm_exception_message(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(Rc::new(RObject::string(exception_text(vm)?)))
}

// Exception#to_s.
fn cm_exception_to_s(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(Rc::new(RObject::string(exception_text(vm)?)))
}

// Exception#inspect: "#<ClassName: message>".
fn cm_exception_inspect(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let name = match &this.value {
        RValue::Exception(e) => e.class.full_name(),
        _ => this.get_class(vm).full_name(),
    };
    Ok(Rc::new(RObject::string(format!(
        "#<{name}: {}>",
        exception_text(vm)?
    ))))
}

// Exception#new(msg = nil): built natively because the generic Class#new
// allocation loses the message the raise pipeline needs.
pub(crate) fn build_exception_instance(
    vm: &mut VM,
    class: Rc<RClass>,
    args: &[Rc<RObject>],
) -> Result<Rc<RObject>, Error> {
    let msg = match args.first() {
        Some(m) => match &m.value {
            RValue::String(b, _) => String::from_utf8_lossy(&b.borrow()).to_string(),
            _ => {
                let s = mrb_funcall(vm, Some(m.clone()), "to_s", &[])?;
                String::try_from(s.as_ref()).unwrap_or_default()
            }
        },
        None => class.full_name(),
    };
    let exc = RException {
        class: class.clone(),
        error_type: std::cell::RefCell::new(Error::TaggedError(class.full_name(), msg.clone())),
        message: msg,
        backtrace: Vec::new(),
    };
    Ok(RObject::exception(Rc::new(exc)).to_refcount_assigned())
}

// Class#new: exception subclasses allocate an RException so raising the
// instance keeps its class and message; everything else keeps the stock
// allocate-then-initialize flow.
fn cm_class_new(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let RValue::Class(klass) = &this.value else {
        return Err(Error::RuntimeError(
            "Class#new must be called from class".into(),
        ));
    };
    let exception = class_rc(vm, "Exception")?;
    if crate::compat::util::inherits_from(klass, &exception) {
        return build_exception_instance(vm, klass.clone(), args);
    }
    let obj = RObject::instance(klass.clone()).to_refcount_assigned();
    mrb_funcall(vm, Some(obj.clone()), "initialize", args)?;
    Ok(obj)
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    // Classes the prelude lacks; game code rescues them by name.
    let standard = class_rc(vm, "StandardError")?;
    for name in ["KeyError", "IndexError", "StopIteration", "IOError"] {
        subclass(vm, name, &standard);
    }

    let exc = class_rc(vm, "Exception")?;
    mrb_define_cmethod(
        vm,
        exc.clone(),
        "initialize",
        Box::new(cm_exception_initialize),
    );
    mrb_define_cmethod(vm, exc.clone(), "message", Box::new(cm_exception_message));
    mrb_define_cmethod(vm, exc.clone(), "to_s", Box::new(cm_exception_to_s));
    mrb_define_cmethod(vm, exc, "inspect", Box::new(cm_exception_inspect));

    let class = class_rc(vm, "Class")?;
    mrb_define_cmethod(vm, class, "new", Box::new(cm_class_new));
    Ok(())
}
