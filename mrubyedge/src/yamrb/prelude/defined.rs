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

fn description(found: bool, label: &str) -> Value {
    if !found {
        return RObject::nil_rc();
    }
    let text = RObject::string(label.to_owned()).to_refcount_assigned();
    text.freeze();
    text
}

pub(crate) fn initialize(vm: &mut VM) {
    let kernel = vm.get_module_by_name("Kernel");
    type Query = fn(&mut VM, &[Value]) -> Result<bool, Error>;
    let queries: &[(&str, &str, Query)] = &[
        ("__defined_ivar?", "instance-variable", |vm, args| {
            Ok(vm
                .getself()?
                .ivar
                .borrow()
                .contains_key(&args[0].intern()?.name))
        }),
        ("__defined_gvar?", "global-variable", |vm, args| {
            Ok(vm.globals.contains_key(&args[0].intern()?.name))
        }),
        ("__defined_cvar?", "class variable", |vm, args| {
            Ok(super::super::optable::cvar_lookup(vm, &args[0].intern()?.name).is_ok())
        }),
        ("__defined_const?", "constant", |vm, args| {
            Ok(lexical_const(vm, &args[0].intern()?.name).is_some())
        }),
        ("__defined_const_path?", "constant", constant_path),
        ("__defined_method?", "method", bare_method),
        ("__defined_method_on?", "method", receiver_method),
        ("__defined_yield?", "yield", |vm, _| {
            Ok(vm.lexical_method().is_some_and(|ci| ci.has_block.get()))
        }),
        ("__defined_super?", "super", |vm, _| {
            let Some(ci) = vm.lexical_method() else {
                return Ok(false);
            };
            let recv = vm.getself()?;
            Ok(ci.method_owner.as_ref().is_some_and(|owner| {
                resolve_next_method(&recv.singleton_or_this_class(vm), &ci.method_id.name, owner)
                    .is_some()
            }))
        }),
    ];
    for &(name, label, query) in queries {
        let arity = match name {
            "__defined_yield?" | "__defined_super?" => 0,
            "__defined_const_path?" | "__defined_method_on?" => 2,
            _ => 1,
        };
        mrb_define_module_cmethod(
            vm,
            kernel.clone(),
            name,
            Box::new(move |vm, args| {
                if args.len() != arity {
                    return Err(Error::ArgumentError(format!("expected {arity} arguments")));
                }
                Ok(description(query(vm, args)?, label))
            }),
        );
        kernel
            .visibility
            .borrow_mut()
            .insert(name.into(), Visibility::Private);
    }
}

fn constant_path(vm: &mut VM, args: &[Value]) -> Result<bool, Error> {
    let RValue::Array(names) = &args[1].value else {
        return Err(Error::TypeMismatch);
    };
    let names = names.borrow();
    let mut outer = args[0].clone();
    for (i, key) in names.iter().enumerate() {
        let name = key.intern()?.name;
        let found = if i == 0 && outer.is_nil() {
            lexical_const(vm, &name)
        } else if let Ok(ns) = outer.namespace() {
            ns.chain()
                .into_iter()
                .take_while(|m| {
                    Rc::ptr_eq(&ns, &vm.object_class.module)
                        || !Rc::ptr_eq(m, &vm.object_class.module)
                })
                .find_map(|m| m.getmcnst(&name))
                .or_else(|| {
                    if Rc::ptr_eq(&ns, &vm.object_class.module) {
                        vm.consts.get(&name).cloned()
                    } else {
                        None
                    }
                })
        } else {
            None
        };
        let Some(value) = found else { return Ok(false) };
        outer = value;
    }
    Ok(!names.is_empty())
}

fn bare_method(vm: &mut VM, args: &[Value]) -> Result<bool, Error> {
    let recv = vm.getself()?;
    let cls = recv.singleton_or_this_class(vm);
    if resolve_method(&cls, "respond_to?").is_some() {
        return Ok(mrb_funcall(
            vm,
            Some(recv),
            "respond_to?",
            &[args[0].clone(), RObject::boolean_rc(true)],
        )?
        .is_truthy());
    }
    let name = args[0].intern()?.name;
    Ok(resolve_method(&cls, &name).is_some_and(|(_, method)| !method.unimplemented))
}

fn receiver_method(vm: &mut VM, args: &[Value]) -> Result<bool, Error> {
    let recv = &args[0];
    let name = args[1].intern()?.name;
    let cls = recv.singleton_or_this_class(vm);
    if let Some((owner, method)) = resolve_method(&cls, &name) {
        return Ok(!method.unimplemented
            && super::module::check_visible(vm, &owner, &name, recv, false).is_ok());
    }
    if resolve_method(&cls, "respond_to_missing?").is_none() {
        return Ok(false);
    }
    Ok(mrb_funcall(
        vm,
        Some(recv.clone()),
        "respond_to_missing?",
        &[args[1].clone(), RObject::boolean_rc(false)],
    )?
    .is_truthy())
}
