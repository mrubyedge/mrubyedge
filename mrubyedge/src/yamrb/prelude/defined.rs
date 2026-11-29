//! Queries emitted by mrbc for defined?. A missing constant or method must
//! not be invoked while computing its description.
use super::super::{
    helpers::{mrb_define_module_cmethod, mrb_funcall},
    value::*,
    vm::{TargetContext, VM},
};
use crate::Error;
use std::rc::Rc;

type Value = Rc<RObject>;

pub(crate) fn lexical_const(vm: &VM, name: &str) -> Option<Value> {
    let scope = match &vm.lexical_scope {
        TargetContext::Class(c) => c.module.clone(),
        TargetContext::Module(m) => m.clone(),
    };
    // The top level is reached through Object after the receiver's ancestors.
    // Opening class Object explicitly makes it a lexical scope, like any class.
    for namespace in vm.lexical_nesting.iter().rev() {
        if let Some(value) = namespace.getmcnst(name) {
            return Some(value);
        }
    }
    if let Some(value) = super::module::find_const(vm, &scope, name, true) {
        return Some(value);
    }
    let mut attached = scope;
    loop {
        let Some(class) = attached
            .underlying
            .borrow()
            .as_ref()
            .and_then(|c| c.upgrade())
        else {
            return vm.consts.get(name).cloned();
        };
        if !class.is_singleton {
            return vm.consts.get(name).cloned();
        }
        let object = class.attached.borrow().as_ref().and_then(|o| o.upgrade())?;
        attached = object.namespace().ok()?;
        if let Some(value) = super::module::find_const(vm, &attached, name, true) {
            return Some(value);
        }
    }
}
