use std::rc::Rc;

use crate::{
    Error,
    yamrb::{helpers::{mrb_call_block_under, mrb_define_cmethod, mrb_funcall}, value::*, vm::{VM, TargetContext}},
};

type Value = Rc<RObject>;
type ResultValue = Result<Value, Error>;

pub(crate) fn arity(given: usize, min: usize, max: usize) -> Result<(), Error> {
    if (min..=max).contains(&given) {
        return Ok(());
    }
    let expected = if min == max {
        min.to_string()
    } else if max == usize::MAX {
        format!("{min}+")
    } else {
        format!("{min}..{max}")
    };
    Err(Error::ArgumentError(format!(
        "wrong number of arguments (given {given}, expected {expected})"
    )))
}

pub(crate) fn initialize_module(vm: &mut VM) {
    let module_class = vm.define_standard_class("Module");
    for name in ["included", "prepended", "extended"] {
        mrb_define_cmethod(
            vm,
            module_class.clone(),
            name,
            Box::new(|_, _| Ok(RObject::nil_rc())),
        );
    }
    mrb_define_cmethod(vm, module_class.clone(), "===", Box::new(case_equal));
    mrb_define_cmethod(vm, module_class.clone(), "to_s", Box::new(inspect));
    mrb_define_cmethod(vm, module_class.clone(), "inspect", Box::new(inspect));
    mrb_define_cmethod(vm, module_class.clone(), "name", Box::new(name));
    mrb_define_cmethod(vm, module_class.clone(), "module_function", Box::new(module_function));
    for (name, visibility) in [
        ("public", Visibility::Public),
        ("protected", Visibility::Protected),
        ("private", Visibility::Private),
    ] {
        mrb_define_cmethod(
            vm,
            module_class.clone(),
            name,
            Box::new(move |vm, args| set_visibility(vm, args, visibility)),
        );
    }
    mrb_define_cmethod(vm, module_class.clone(), "define_method", Box::new(define_method));
    mrb_define_cmethod(vm, module_class.clone(), "module_eval", Box::new(module_eval));
    mrb_define_cmethod(vm, module_class.clone(), "class_eval", Box::new(module_eval));
    mrb_define_cmethod(vm, module_class.clone(), "remove_method", Box::new(remove_method));
    mrb_define_cmethod(vm, module_class.clone(), "undef_method", Box::new(undef_method));
    mrb_define_cmethod(vm, module_class.clone(), "alias_method", Box::new(alias_method));
    mrb_define_cmethod(vm, module_class.clone(), "include?", Box::new(includes));
    mrb_define_cmethod(vm, module_class.clone(), "prepend", Box::new(prepend));
    mrb_define_cmethod(vm, module_class.clone(), "remove_const", Box::new(remove_const));
    mrb_define_cmethod(vm, module_class.clone(), "const_set", Box::new(const_set));
    mrb_define_cmethod(vm, module_class.clone(), "const_missing", Box::new(const_missing));
    mrb_define_cmethod(vm, module_class.clone(), "const_get", Box::new(const_get));
    mrb_define_cmethod(vm, module_class.clone(), "const_defined?", Box::new(const_defined));
    mrb_define_cmethod(vm, module_class.clone(), "method_defined?", Box::new(method_defined));
    mrb_define_cmethod(
        vm,
        module_class.clone(),
        "include",
        Box::new(include),
    );
    mrb_define_cmethod(
        vm,
        module_class,
        "ancestors",
        Box::new(ancestors),
    );
}

fn mrb_module_include(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    if args.is_empty() {
        return Err(Error::RuntimeError(
            "Module#include expects at least one module".to_string(),
        ));
    }

    let arg0 = &args[0];
    let mixin = match &arg0.value {
        RValue::Module(module) => module.clone(),
        _ => {
            return Err(Error::RuntimeError(
                "Module#include expects module arguments".to_string(),
            ));
        }
    };

    let self_obj = vm.getself()?;
    match &self_obj.value {
        RValue::Class(klass) => mrb_include_module(klass, mixin)?,
        RValue::Module(module) => mrb_include_module(module, mixin)?,
        _ => {
            return Err(Error::RuntimeError(
                "Module#include must be called on class or module".to_string(),
            ));
        }
    };
    vm.bump_method_version();

    Ok(self_obj)
}

/// Public helper.
/// Includes `mixin` module into `target`.
pub fn mrb_include_module(target: &impl AsModule, mixin: Rc<RModule>) -> Result<(), Error> {
    mix_module(&target.as_module(), mixin, false)
}

fn mrb_module_ancestors(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let self_module = vm.getself()?;
    let target_module = match &self_module.value {
        RValue::Module(module) => module.clone(),
        _ => {
            return Err(Error::RuntimeError(
                "Module#ancestors must be called on class or module".to_string(),
            ));
        }
    };
    let ancestors: Vec<Rc<RObject>> = build_module_lookup_chain(&target_module)
        .iter()
        .map(|m| RObject::module(m.clone()).to_refcount_assigned())
        .collect();
    Ok(RObject::array(ancestors).to_refcount_assigned())
}

fn method_defined(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 1, 2)?;
    let name = args[0].intern()?.name;
    let recv = vm.getself()?.namespace()?;
    let inherit = args.get(1).is_none_or(|v| v.is_truthy());
    let found = recv.lookup(&name, inherit).is_some_and(|(owner, method)| {
        !method.unimplemented
            && matches!(
                owner.method_visibility(&name),
                Visibility::Public | Visibility::Protected
            )
    });
    Ok(RObject::boolean_rc(found))
}

pub(crate) fn valid_const(name: &str) -> Result<(), Error> {
    let mut chars = name.chars();
    if chars.next().is_some_and(char::is_uppercase)
        && chars.all(|c| c == '_' || c.is_alphanumeric())
    {
        Ok(())
    } else {
        Err(Error::NameError(format!("wrong constant name {name}")))
    }
}

pub(crate) fn find_const(
    vm: &VM,
    module: &Rc<RModule>,
    name: &str,
    inherit: bool,
) -> Option<Value> {
    let chain = if inherit {
        module.chain()
    } else {
        vec![module.clone()]
    };
    chain.into_iter().find_map(|m| {
        m.getmcnst(name).or_else(|| {
            if Rc::ptr_eq(&m, &vm.object_class.module) {
                vm.consts.get(name).cloned()
            } else {
                None
            }
        })
    })
}

fn query_const(vm: &mut VM, args: &[Value], predicate: bool) -> ResultValue {
    arity(args.len(), 1, 2)?;
    let path = args[0].intern()?.name;
    let inherit = args.get(1).is_none_or(|v| v.is_truthy());
    let mut recv = if path.starts_with("::") {
        RObject::class(vm.object_class.clone(), vm)
    } else {
        vm.getself()?
    };
    for component in path.strip_prefix("::").unwrap_or(&path).split("::") {
        valid_const(component)?;
        match find_const(vm, &recv.namespace()?, component, inherit) {
            Some(value) => recv = value,
            None if predicate => return Ok(RObject::boolean_rc(false)),
            None => {
                recv = mrb_funcall(
                    vm,
                    Some(recv),
                    "const_missing",
                    &[RObject::symbol(RSym::new(component.into())).to_refcount_assigned()],
                )?
            }
        }
    }
    Ok(if predicate {
        RObject::boolean_rc(true)
    } else {
        recv
    })
}

fn const_defined(vm: &mut VM, args: &[Value]) -> ResultValue {
    query_const(vm, args, true)
}

fn const_get(vm: &mut VM, args: &[Value]) -> ResultValue {
    query_const(vm, args, false)
}

fn const_missing(_vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 1, 1)?;
    Err(Error::NameError(format!(
        "uninitialized constant {}",
        args[0].intern()?.name
    )))
}

pub(crate) fn set_const(vm: &mut VM, module: &Rc<RModule>, name: String, value: Value) {
    if let Ok(inner) = value.namespace()
        && inner.sym_id.name.is_empty()
        && inner.assigned_name.borrow().is_none()
        && !Rc::ptr_eq(&inner, module)
    {
        inner.assigned_name.replace(Some(name.clone()));
        if !Rc::ptr_eq(module, &vm.object_class.module) {
            inner.parent.replace(Some(module.clone()));
        }
    }
    if Rc::ptr_eq(module, &vm.object_class.module) {
        vm.consts.insert(name.clone(), value.clone());
    }
    module.consts.borrow_mut().insert(name, value);
    vm.bump_const_version();
}

fn const_set(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 2, 2)?;
    let recv = vm.getself()?;
    recv.check_frozen()?;
    let name = args[0].intern()?.name;
    valid_const(&name)?;
    set_const(vm, &recv.namespace()?, name, args[1].clone());
    Ok(args[1].clone())
}

fn remove_const(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 1, 1)?;
    let recv = vm.getself()?;
    recv.check_frozen()?;
    let name = args[0].intern()?.name;
    valid_const(&name)?;
    let module = recv.namespace()?;
    if Rc::ptr_eq(&module, &vm.object_class.module) {
        vm.consts.remove(&name);
    }
    vm.bump_const_version();
    module
        .consts
        .borrow_mut()
        .remove(&name)
        .ok_or_else(|| Error::NameError(format!("constant {name} not defined")))
}

fn mix_module(target: &Rc<RModule>, mixin: Rc<RModule>, prepend: bool) -> Result<(), Error> {
    if mixin.chain().iter().any(|m| Rc::ptr_eq(m, target)) {
        return Err(Error::ArgumentError("cyclic include detected".into()));
    }
    if build_module_lookup_chain(target)
        .iter()
        .any(|m| Rc::ptr_eq(m, &mixin))
    {
        return Ok(());
    }
    let list = if prepend {
        &target.prepended
    } else {
        &target.mixed_in_modules
    };
    if !list.borrow().iter().any(|m| Rc::ptr_eq(m, &mixin)) {
        list.borrow_mut().insert(0, mixin);
    }
    Ok(())
}

fn mix(vm: &mut VM, args: &[Value], prepend: bool) -> ResultValue {
    let recv = vm.getself()?;
    recv.check_frozen()?;
    arity(args.len(), 1, usize::MAX)?;
    let target = recv.namespace()?;
    for arg in args.iter().rev() {
        let RValue::Module(m) = &arg.value else {
            return Err(Error::TypeMismatch);
        };
        mix_module(&target, m.clone(), prepend)?;
        vm.bump_method_version();
        vm.bump_const_version();
        mrb_funcall(
            vm,
            Some(arg.clone()),
            if prepend { "prepended" } else { "included" },
            std::slice::from_ref(&recv),
        )?;
    }
    Ok(recv)
}

fn include(vm: &mut VM, args: &[Value]) -> ResultValue {
    mix(vm, args, false)
}

fn prepend(vm: &mut VM, args: &[Value]) -> ResultValue {
    mix(vm, args, true)
}

fn includes(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 1, 1)?;
    let module = vm.getself()?.namespace()?;
    let target = args[0].namespace()?;
    Ok(RObject::boolean_rc(
        !Rc::ptr_eq(&module, &target) && module.chain().iter().any(|m| Rc::ptr_eq(m, &target)),
    ))
}

fn ancestors(vm: &mut VM, _: &[Value]) -> ResultValue {
    let module = vm.getself()?.namespace()?;
    Ok(RObject::array(
        module
            .chain()
            .into_iter()
            .map(|m| RObject::class_or_module(m, vm))
            .collect(),
    )
    .to_refcount_assigned())
}

pub(crate) fn current_module(vm: &VM) -> Rc<RModule> {
    match &vm.target_class {
        TargetContext::Module(m) => m.clone(),
        TargetContext::Class(c) => c.module.clone(),
    }
}

pub(crate) fn scope(module: &Rc<RModule>) -> TargetContext {
    match module
        .underlying
        .borrow()
        .as_ref()
        .and_then(|c| c.upgrade())
    {
        Some(c) => TargetContext::Class(c),
        None => TargetContext::Module(module.clone()),
    }
}

pub(crate) fn install_method(
    vm: &mut VM,
    target: &Rc<RModule>,
    name: &str,
    method: RProc,
    visibility: Visibility,
) -> Result<(), Error> {
    let recv = RObject::class_or_module(target.clone(), vm);
    recv.check_frozen()?;
    let vis = if visibility == Visibility::ModuleFunction {
        let obj = RObject::class_or_module(target.clone(), vm);
        obj.initialize_or_get_singleton_class_for_class(vm)
            .procs
            .borrow_mut()
            .insert(name.to_owned(), method.clone());
        Visibility::Private
    } else if matches!(name, "initialize" | "initialize_copy") {
        Visibility::Private
    } else {
        visibility
    };
    target.undefined.borrow_mut().remove(name);
    target.visibility.borrow_mut().insert(name.to_owned(), vis);
    target.procs.borrow_mut().insert(name.to_owned(), method);
    vm.bump_method_version();
    let attached = target
        .underlying
        .borrow()
        .as_ref()
        .and_then(|w| w.upgrade())
        .and_then(|c| c.attached.borrow().as_ref().and_then(|w| w.upgrade()));
    let (hook, receiver) = attached.map_or(("method_added", recv), |obj| {
        ("singleton_method_added", obj)
    });
    if resolve_method(&receiver.singleton_or_this_class(vm), hook).is_some() {
        mrb_funcall(
            vm,
            Some(receiver),
            hook,
            &[RObject::symbol(RSym::new(name.into())).to_refcount_assigned()],
        )?;
    }
    Ok(())
}

pub(crate) fn body_visibility(vm: &VM, target: &Rc<RModule>) -> Visibility {
    if Rc::ptr_eq(target, &current_module(vm)) {
        vm.default_visibility.get()
    } else {
        Visibility::Public
    }
}

pub(crate) fn copy_alias(vm: &mut VM, m: &Rc<RModule>, new: &str, old: &str) -> Result<(), Error> {
    let (owner, method) = m
        .lookup(old, true)
        .or_else(|| {
            if m.underlying.borrow().is_none() {
                vm.object_class.module.lookup(old, true)
            } else {
                None
            }
        })
        .ok_or_else(|| Error::NameError(old.into()))?;
    let visibility = owner.method_visibility(old);
    install_method(vm, m, new, method, visibility)?;
    Ok(())
}

fn alias_method(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 2, 2)?;
    let recv = vm.getself()?;
    recv.check_frozen()?;
    copy_alias(
        vm,
        &recv.namespace()?,
        &args[0].intern()?.name,
        &args[1].intern()?.name,
    )?;
    Ok(recv)
}

pub(crate) fn undef(vm: &mut VM, module: &Rc<RModule>, name: &str) -> Result<(), Error> {
    if module.lookup(name, true).is_none() {
        return Err(Error::NameError(name.into()));
    }
    module.procs.borrow_mut().remove(name);
    module.undefined.borrow_mut().insert(name.into());
    vm.bump_method_version();
    Ok(())
}

fn undef_method(vm: &mut VM, args: &[Value]) -> ResultValue {
    let recv = vm.getself()?;
    recv.check_frozen()?;
    for arg in args {
        undef(vm, &recv.namespace()?, &arg.intern()?.name)?;
    }
    Ok(recv)
}

fn remove_method(vm: &mut VM, args: &[Value]) -> ResultValue {
    let recv = vm.getself()?;
    recv.check_frozen()?;
    let module = recv.namespace()?;
    for arg in args {
        let name = arg.intern()?.name;
        module
            .procs
            .borrow_mut()
            .remove(&name)
            .ok_or(Error::NameError(name.clone()))?;
        module.visibility.borrow_mut().remove(&name);
        vm.bump_method_version();
    }
    Ok(recv)
}

fn module_eval(vm: &mut VM, args: &[Value]) -> ResultValue {
    let recv = vm.getself()?;
    let block = vm
        .native_block
        .clone()
        .or_else(|| {
            args.last()
                .filter(|v| matches!(v.value, RValue::Proc(_)))
                .cloned()
        })
        .ok_or_else(|| Error::ArgumentError("no block given".into()))?;
    mrb_call_block_under(
        vm,
        block,
        recv.clone(),
        std::slice::from_ref(&recv),
        scope(&recv.namespace()?),
    )
}

fn define_method(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 2, 2)?;
    let recv = vm.getself()?;
    recv.check_frozen()?;
    let module = recv.namespace()?;
    let name = args[0].intern()?;
    let RValue::Proc(proc) = &args[1].value else {
        return Err(Error::TypeMismatch);
    };
    let mut method = proc.clone();
    method.sym_id = Some(name.clone());
    method.definition_target = Some(scope(&module));
    method.visibility_scope = None;
    install_method(
        vm,
        &module,
        &name.name,
        method,
        body_visibility(vm, &module),
    )?;
    Ok(RObject::symbol(name).to_refcount_assigned())
}

fn set_visibility(vm: &mut VM, args: &[Value], visibility: Visibility) -> ResultValue {
    let recv = vm.getself()?;
    let module = recv.namespace()?;
    if args.is_empty() {
        vm.default_visibility.set(visibility);
    } else {
        recv.check_frozen()?;
        let args = if let [value] = args
            && let RValue::Array(items) = &value.value
        {
            items.borrow().clone()
        } else {
            args.to_vec()
        };
        for arg in args {
            let name = arg.intern()?.name;
            let method = module
                .procs
                .borrow()
                .get(&name)
                .cloned()
                .or_else(|| module.lookup(&name, true).map(|(_, m)| m))
                .ok_or_else(|| Error::NameError(name.clone()))?;
            module.procs.borrow_mut().insert(name.clone(), method);
            module.visibility.borrow_mut().insert(name, visibility);
        }
        vm.bump_method_version();
    }
    Ok(recv)
}

fn module_function(vm: &mut VM, args: &[Value]) -> ResultValue {
    let recv = vm.getself()?;
    let RValue::Module(module) = &recv.value else {
        return Err(Error::TypeMismatch);
    };
    if args.is_empty() {
        vm.default_visibility.set(Visibility::ModuleFunction);
    }
    for arg in args {
        let name = arg.intern()?.name;
        let (_, method) = module
            .lookup(&name, true)
            .ok_or_else(|| Error::NameError(name.clone()))?;
        install_method(vm, module, &name, method, Visibility::ModuleFunction)?;
    }
    Ok(recv)
}

pub(crate) fn check_visible(
    vm: &mut VM,
    owner: &Rc<RModule>,
    name: &str,
    recv: &Value,
    operator: bool,
) -> Result<(), Error> {
    let vis = owner.method_visibility(name);
    if !matches!(vis, Visibility::Private | Visibility::Protected) {
        return Ok(());
    }
    let caller = vm.getself()?;
    if operator && caller.same_identity(recv) {
        return Ok(());
    }
    if vis == Visibility::Protected && super::object::mrb_is_a(vm, caller, owner.clone()) {
        return Ok(());
    }
    let vis = if vis == Visibility::Private {
        "private"
    } else {
        "protected"
    };
    Err(Error::TaggedError(
        "NoMethodError".into(),
        format!(
            "{vis} method '{name}' called for {}",
            recv.get_class(vm).full_name()
        ),
    ))
}

fn name(vm: &mut VM, _: &[Value]) -> ResultValue {
    let module = vm.getself()?.namespace()?;
    Ok(
        if module.sym_id.name.is_empty() && module.assigned_name.borrow().is_none() {
            RObject::nil_rc()
        } else {
            RObject::string(module.full_name()).to_refcount_assigned()
        },
    )
}

fn inspect(vm: &mut VM, _: &[Value]) -> ResultValue {
    Ok(RObject::string(vm.getself()?.namespace()?.full_name()).to_refcount_assigned())
}

fn case_equal(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 1, 1)?;
    let module = vm.getself()?.namespace()?;
    Ok(RObject::boolean_rc(super::object::mrb_is_a(
        vm,
        args[0].clone(),
        module,
    )))
}
