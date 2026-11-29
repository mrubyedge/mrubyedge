use std::rc::Rc;

use crate::{
    Error,
    yamrb::{
        helpers::{
            mrb_call_block_breakable, mrb_call_block_under, mrb_define_cmethod, mrb_define_cmethod_fast, mrb_funcall, mrb_funcall_with_block,
        },
        value::*,
        vm::VM,
    },
};

type Value = Rc<RObject>;
type NativeMethod = fn(&mut VM, &[Value]) -> ResultValue;
type ResultValue = Result<Value, Error>;

pub(crate) fn initialize_object(vm: &mut VM) {
    let object_class = vm.object_class.clone();
    let klass = RObject::class(object_class.clone(), vm);
    vm.consts.insert("Object".to_string(), klass);
    let basic = object_class.super_class.as_ref().unwrap().clone();
    let wrapper = RObject::class(basic.clone(), vm);
    vm.builtin_class_table.insert("BasicObject", basic.clone());
    basic
        .consts
        .borrow_mut()
        .insert("BasicObject".into(), wrapper.clone());
    object_class
        .consts
        .borrow_mut()
        .insert("BasicObject".into(), wrapper.clone());
    vm.consts.insert("BasicObject".into(), wrapper);
    vm.builtin_class_table
        .insert("Object", object_class.clone());

    let revision = RObject::string(env!("MRUBY_REVISION").into()).to_refcount_assigned();
    revision.freeze();
    object_class.consts.borrow_mut().insert("MRUBY_REVISION".into(), revision.clone());
    vm.consts.insert("MRUBY_REVISION".into(), revision);
    let platform = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
    let platform = RObject::string(platform).to_refcount_assigned();
    platform.freeze();
    object_class.consts.borrow_mut().insert("MRUBY_PLATFORM".into(), platform.clone());
    vm.consts.insert("MRUBY_PLATFORM".into(), platform);

    // define global consts:
    vm.consts.insert(
        "RUBY_VERSION".to_string(),
        Rc::new(RObject::string(crate::yamrb::vm::VERSION.to_string())),
    );
    vm.consts.insert(
        "MRUBY_VERSION".to_string(),
        Rc::new(RObject::string(crate::yamrb::vm::VERSION.to_string())),
    );
    vm.consts.insert(
        "MRUBY_EDGE_VERSION".to_string(),
        Rc::new(RObject::string(crate::yamrb::vm::VERSION.to_string())),
    );
    vm.consts.insert(
        "RUBY_ENGINE".to_string(),
        Rc::new(RObject::string(crate::yamrb::vm::ENGINE.to_string())),
    );
    mrb_define_cmethod(vm, object_class.clone(), "wasm?", Box::new(mrb_is_wasm));
}

pub(crate) fn initialize_kernel(vm: &mut VM) {
    let object_class = vm.define_module("Kernel", None);
    mrb_define_cmethod(vm, object_class.clone(), "inspect", Box::new(inspect));
    mrb_define_cmethod(vm, object_class.clone(), "`", Box::new(backtick));
    mrb_define_cmethod(vm, object_class.clone(), "hash", Box::new(mrb_object_object_id));
    mrb_define_cmethod(vm, object_class.clone(), "eql?", Box::new(mrb_object_double_eq));
    mrb_define_cmethod(vm, object_class.clone(), "initialize_copy", Box::new(mrb_object_initialize));
    mrb_define_cmethod(vm, object_class.clone(), "clone", Box::new(clone_object));
    mrb_define_cmethod(vm, object_class.clone(), "dup", Box::new(dup));
    mrb_define_cmethod(vm, object_class.clone(), "remove_instance_variable", Box::new(remove_ivar));
    mrb_define_cmethod(vm, object_class.clone(), "instance_variables", Box::new(ivars));
    mrb_define_cmethod(vm, object_class.clone(), "instance_variable_defined?", Box::new(ivar_defined));
    mrb_define_cmethod(vm, object_class.clone(), "instance_variable_set", Box::new(ivar_set));
    mrb_define_cmethod(vm, object_class.clone(), "instance_variable_get", Box::new(ivar_get));
    mrb_define_cmethod(vm, object_class.clone(), "respond_to_missing?", Box::new(mrb_object_nil_p));
    mrb_define_cmethod(vm, object_class.clone(), "send", Box::new(object_send));
        let basic = vm.get_class_by_name("BasicObject");
    let singleton = RObject::class_or_module(object_class.clone(), vm)
        .initialize_or_get_singleton_class_for_class(vm);
    let module_functions: &[(&str, NativeMethod)] = &[
        ("raise", mrb_object_raise),
        ("loop", mrb_object_loop),
        ("lambda", mrb_object_lambda),
        ("proc", mrb_object_proc),
        ("block_given?", mrb_object_block_given),
        ("iterator?", mrb_object_block_given),
    ];
    for &(name, f) in module_functions {
        mrb_define_cmethod(vm, object_class.clone(), name, Box::new(f));
        object_class
            .visibility
            .borrow_mut()
            .insert(name.into(), Visibility::Private);
        mrb_define_cmethod(vm, singleton.clone(), name, Box::new(f));
    }
    let basic_methods: &[(&str, NativeMethod)] = &[
        ("==", mrb_object_double_eq),
        ("!", negate),
        ("equal?", identity),
        ("__id__", mrb_object_object_id),
        ("__send__", object_send),
        ("initialize", mrb_object_initialize),
        ("method_missing", mrb_object_method_missing),
        ("instance_eval", instance_eval),
    ];
    for &(name, f) in basic_methods {
        mrb_define_cmethod(vm, basic.clone(), name, Box::new(f));
    }
    mrb_define_cmethod_fast(vm, basic, "!=", FastOp::NumNe, Box::new(mrb_object_not_eq));

    vm.object_class.mixed_in_modules.borrow_mut().push(object_class.clone());
    #[cfg(feature = "wasi")]
    {
        mrb_define_cmethod(vm, object_class.clone(), "puts", Box::new(mrb_kernel_puts));
        mrb_define_cmethod(vm, object_class.clone(), "p", Box::new(mrb_kernel_p));
        mrb_define_cmethod(
            vm,
            object_class.clone(),
            "debug",
            Box::new(mrb_kernel_debug),
        );
    }

                mrb_define_cmethod(
        vm,
        object_class.clone(),
        "===",
        Box::new(mrb_object_triple_eq),
    );
    mrb_define_cmethod(
        vm,
        object_class.clone(),
        "object_id",
        Box::new(mrb_object_object_id),
    );
        mrb_define_cmethod(vm, object_class.clone(), "to_s", Box::new(mrb_object_to_s));
            mrb_define_cmethod(vm, object_class.clone(), "nil?", Box::new(mrb_object_nil_p));
                mrb_define_cmethod(vm, object_class.clone(), "is_a?", Box::new(mrb_object_is_a));
    mrb_define_cmethod(
        vm,
        object_class.clone(),
        "kind_of?",
        Box::new(mrb_object_is_a),
    );
    mrb_define_cmethod(
        vm,
        object_class.clone(),
        "class",
        Box::new(mrb_object_class),
    );
    mrb_define_cmethod_fast(
        vm,
        object_class.clone(),
        "<=>",
        FastOp::NumCmp,
        Box::new(mrb_object_compare),
    );
        mrb_define_cmethod(
        vm,
        object_class.clone(),
        "extend",
        Box::new(mrb_object_extend),
    );
        mrb_define_cmethod(
        vm,
        object_class.clone(),
        "respond_to?",
        Box::new(mrb_object_respond_to),
    );
    mrb_define_cmethod(
        vm,
        object_class.clone(),
        "public_send",
        Box::new(mrb_object_public_send),
    );

    mrb_define_cmethod(vm, object_class.clone(), "=~", Box::new(no_match));
    mrb_define_cmethod(vm, object_class.clone(), "!~", Box::new(not_match));

    mrb_define_cmethod(vm, object_class.clone(), "freeze", Box::new(freeze));
    mrb_define_cmethod(vm, object_class.clone(), "frozen?", Box::new(frozen));
}

pub fn mrb_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    vm.getself()
}

#[cfg(feature = "wasi")]
pub fn mrb_kernel_puts(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let msg = args[0].clone();
    match &msg.value {
        RValue::String(s, _) => {
            println!("{}", String::from_utf8_lossy(&s.borrow()));
        }
        RValue::Integer(i) => {
            println!("{}", i);
        }
        _ => {
            let inspect = mrb_funcall(vm, Some(msg), "to_s", &[])?;
            let inspect: String = inspect.as_ref().try_into()?;
            println!("{}", inspect);
        }
    }
    Ok(RObject::nil_rc())
}

#[cfg(feature = "wasi")]
pub fn mrb_kernel_p(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let msg = args[0].clone();
    let inspect = mrb_funcall(vm, Some(msg), "inspect", &[])?;
    let inspect: String = inspect.as_ref().try_into()?;
    println!("{}", inspect);
    Ok(RObject::nil_rc())
}

#[cfg(feature = "wasi")]
pub fn mrb_kernel_debug(_vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    for (i, obj) in args.iter().enumerate() {
        dbg!(i, obj.clone());
    }
    Ok(RObject::nil_rc())
}

// Honor user-defined #== overrides. Primitive pairs keep the structural fast
// path; anything else dispatches unless only the Object default (which would
// recurse back into this function) resolves.
pub fn mrb_object_is_equal(vm: &mut VM, lhs: Rc<RObject>, rhs: Rc<RObject>) -> Rc<RObject> {
    let structural = || RObject::boolean_rc(lhs.as_eq_value() == rhs.as_eq_value());
    let primitive = |o: &Rc<RObject>| {
        matches!(
            o.value,
            RValue::Integer(_)
                | RValue::Float(_)
                | RValue::String(..)
                | RValue::Bool(_)
                | RValue::Nil
                | RValue::Symbol(_)
        )
    };
    if primitive(&lhs) && primitive(&rhs) {
        return structural();
    }
    if let Some((owner, _method)) = resolve_method(&lhs.get_class(vm), "==")
        && owner.sym_id.name != "Object"
        && let Ok(r) = mrb_funcall(vm, Some(lhs.clone()), "==", std::slice::from_ref(&rhs))
    {
        return r;
    }
    structural()
}

pub fn mrb_object_is_not_equal(_vm: &mut VM, lhs: Rc<RObject>, rhs: Rc<RObject>) -> Rc<RObject> {
    RObject::boolean_rc(lhs.as_eq_value() != rhs.as_eq_value())
}

pub fn mrb_object_double_eq(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(args.len(), 1, 1)?;
    let lhs = vm.getself()?;
    Ok(RObject::boolean_rc(lhs.same_identity(&args[0])))
}

pub fn mrb_object_not_eq(vm: &mut VM, args: &[Value]) -> ResultValue {
    let lhs = vm.getself()?;
    Ok(RObject::boolean_rc(
        mrb_funcall(vm, Some(lhs), "==", args)?.is_falsy(),
    ))
}

pub fn mrb_object_triple_eq(vm: &mut VM, args: &[Value]) -> ResultValue {
    let lhs = vm.getself()?;
    mrb_funcall(vm, Some(lhs), "==", args)
}

// Object#<=>: Comparison operator (returns -1, 0, or 1)
pub fn mrb_object_compare(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs = vm.getself()?;
    let rhs = &args[0];

    // Use as_eq_value for comparison
    let lhs_val = lhs.as_eq_value();
    let rhs_val = rhs.as_eq_value();

    use ValueEquality::*;
    let result = match (&lhs_val, &rhs_val) {
        (Integer(a), Integer(b)) => {
            if a < b {
                -1
            } else if a > b {
                1
            } else {
                0
            }
        }
        (Float(a), Float(b)) => {
            if a < b {
                -1
            } else if a > b {
                1
            } else {
                0
            }
        }
        (String(a), String(b)) => {
            if a < b {
                -1
            } else if a > b {
                1
            } else {
                0
            }
        }
        (Integer(a), Float(b)) => {
            let a_float = *a as f64;
            if a_float < *b {
                -1
            } else if a_float > *b {
                1
            } else {
                0
            }
        }
        (Float(a), Integer(b)) => {
            let b_float = *b as f64;
            if a < &b_float {
                -1
            } else if a > &b_float {
                1
            } else {
                0
            }
        }
        (Symbol(a), Symbol(b)) => {
            if a < b {
                -1
            } else if a > b {
                1
            } else {
                0
            }
        }
        _ => {
            return Err(Error::ArgumentError(
                "comparison of incompatible types".to_string(),
            ));
        }
    };

    Ok(RObject::integer_rc(result))
}

pub fn mrb_object_object_id(vm: &mut VM, args: &[Value]) -> ResultValue {
    let keywords = usize::from(vm.get_kwargs().is_some_and(|kw| !kw.is_empty()));
    super::module::arity(args.len() + keywords, 0, 0)?;
    let obj = vm.getself()?;
    let id = if let RValue::Integer(n) = obj.value {
        n.wrapping_mul(2).wrapping_add(1)
    } else {
        obj.with_assigned_object_id().object_id.get() as i64
    };
    Ok(RObject::integer_rc(id))
}

pub fn mrb_object_to_s(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let obj = vm.getself()?;
    if obj.is_main() {
        return Ok(RObject::string("main".to_string()).to_refcount_assigned());
    }
    let class = obj.get_class(vm);
    let addr = format!("{:018p}", Rc::as_ptr(&obj));
    Ok(RObject::string(format!("#<{}:{}>", class.full_name(), addr)).to_refcount_assigned())
}

pub fn mrb_object_raise(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(args.len(), 0, 2)?;
    let target = match args.first() {
        None => vm.globals.get("$!").filter(|v| !v.is_nil()).cloned(),
        Some(v) => Some(v.clone()),
    };
    let Some(target) = target else {
        return Err(Error::RuntimeError(String::new()));
    };
    let message = args.get(1).filter(|v| !v.is_nil());
    let object = match &target.value {
        RValue::String(_, _) if args.len() == 1 => {
            return Err(Error::RuntimeError(String::try_from(target.as_ref())?));
        }
        RValue::Class(_) => mrb_funcall(
            vm,
            Some(target),
            "new",
            message.map_or(&[][..], std::slice::from_ref),
        )?,
        RValue::Exception(_) => match message {
            Some(message) => {
                mrb_funcall(vm, Some(target), "exception", std::slice::from_ref(message))?
            }
            None => target,
        },
        _ => {
            return Err(Error::TaggedError(
                "TypeError".into(),
                "exception class/object expected".into(),
            ));
        }
    };
    let RValue::Exception(exception) = &object.value else {
        return Err(Error::TaggedError(
            "Exception".into(),
            "exception object expected".into(),
        ));
    };
    if exception.backtrace.is_empty() && exception.raised_trace.borrow().is_none() {
        exception.raised_trace.replace(Some(vm.backtrace()));
    }
    vm.pending_exception = Some(exception.clone());
    Err(exception.error_type.borrow().clone())
}

fn mrb_object_nil_p(_vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(RObject::boolean_rc(false))
}

fn mrb_object_block_given(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(RObject::boolean_rc(
        vm.lexical_method().is_some_and(|ci| ci.has_block.get()),
    ))
}

pub fn mrb_object_initialize(_vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    // Abstract method; do nothing
    Ok(RObject::nil_rc())
}

pub fn mrb_object_lambda(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = mrb_object_proc(vm, args)?;
    let RValue::Proc(proc) = &block.value else {
        unreachable!()
    };
    if proc.is_lambda {
        return Ok(block);
    }
    // As in mruby, convert a copy so the source Proc keeps its return target.
    let mut proc = proc.clone();
    proc.is_lambda = true;
    proc.return_target = None;
    Ok(RObject::proc(proc).to_refcount_assigned())
}

pub fn mrb_object_proc(_vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    match args.last() {
        Some(block) if matches!(block.value, RValue::Proc(_)) => Ok(block.clone()),
        _ => Err(Error::ArgumentError(
            "tried to create Proc object without a block".into(),
        )),
    }
}

fn mrb_object_is_a(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let obj = vm.getself()?;
    let class_arg = &args[0];
    let is_a = match &class_arg.value {
        RValue::Class(c) => mrb_is_a(vm, obj, c.clone()),
        RValue::Module(m) => mrb_is_a(vm, obj, m.clone()),
        _ => {
            return Err(Error::TypeMismatch);
        }
    };
    Ok(RObject::boolean_rc(is_a))
}

fn mrb_object_class(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let obj = vm.getself()?;
    let class = obj.get_class(vm);
    Ok(RObject::class_or_module(class.as_module(), vm))
}

fn mrb_object_loop(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = args
        .first()
        .cloned()
        .ok_or_else(|| Error::ArgumentError("no block given".into()))?;
    if !matches!(block.value, RValue::Proc(_)) {
        return Err(Error::ArgumentError(
            "Object#loop expects a block".to_string(),
        ));
    }

    let this = vm.getself()?;
    loop {
        if let Some(v) = mrb_call_block_breakable(vm, block.clone(), Some(this.clone()), &[])? {
            return Ok(v);
        }
    }
}

fn mrb_object_respond_to(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(args.len(), 1, 2)?;
    let name = args[0].intern()?;
    let recv = vm.getself()?;
    let cls = recv.singleton_or_this_class(vm);
    let private = args.get(1).is_some_and(|v| v.is_truthy());
    if let Some((owner, method)) = resolve_method(&cls, &name.name) {
        if method.unimplemented {
            return Ok(RObject::boolean_rc(false));
        }
        match owner.method_visibility(&name.name) {
            Visibility::Public => return Ok(RObject::boolean_rc(true)),
            _ if private => return Ok(RObject::boolean_rc(true)),
            _ => {}
        }
    }
    if resolve_method(&cls, "respond_to_missing?").is_none() {
        return Ok(RObject::boolean_rc(false));
    }
    Ok(RObject::boolean_rc(
        mrb_funcall(
            vm,
            Some(recv),
            "respond_to_missing?",
            &[
                RObject::symbol(name).to_refcount_assigned(),
                args.get(1)
                    .cloned()
                    .unwrap_or_else(|| RObject::boolean_rc(false)),
            ],
        )?
        .is_truthy(),
    ))
}

fn mrb_object_public_send(vm: &mut VM, args: &[Value]) -> ResultValue {
    forward_send(vm, args, true)
}

fn mrb_object_method_missing(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let method_name_obj = &args
        .first()
        .ok_or_else(|| Error::Internal("[BUG] method_missing without any args".to_string()))?;
    let method_name: String = method_name_obj.as_ref().try_into()?;
    let err = Error::NoMethodError(format!(
        "undefined method '{}' for {}",
        method_name,
        vm.getself()?.get_class(vm).full_name()
    ));
    vm.prepare_exception(&err, Some("method_missing"));
    if let Some(e) = &vm.pending_exception {
        e.name.replace(Some(args[0].clone()));
        e.args.replace(Some(
            RObject::array(args[1..].to_vec()).to_refcount_assigned(),
        ));
    }
    Err(err)
}

pub fn mrb_is_a(vm: &mut VM, obj: Rc<RObject>, class: impl AsModule) -> bool {
    let obj_class = obj.singleton_or_this_class(vm);
    let target_module = class.as_module();
    for module in build_lookup_chain(&obj_class).iter() {
        if Rc::ptr_eq(module, &target_module) {
            return true;
        }
    }
    false
}

fn mrb_is_wasm(_vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let is_wasm = cfg!(target_arch = "wasm32");
    Ok(RObject::boolean_rc(is_wasm))
}

#[test]
fn test_mrb_object_is_equal() {
    let mut vm = VM::empty();

    let lhs = RObject::integer(1).to_refcount_assigned();
    let rhs = RObject::integer(1).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::integer(1).to_refcount_assigned();
    let rhs = RObject::integer(3).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let lhs = RObject::string("mruby/edge is Ruby".into()).to_refcount_assigned();
    let rhs = RObject::string("mruby/edge is Ruby".into()).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::string("mruby/edge is Ruby".into()).to_refcount_assigned();
    let rhs = RObject::string("mruby/edge is not Ruby".into()).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let lhs = RObject::symbol("some".into()).to_refcount_assigned();
    let rhs = RObject::symbol("some".into()).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::symbol("some".into()).to_refcount_assigned();
    let rhs = RObject::symbol("other".into()).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let lhs = RObject::boolean(true).to_refcount_assigned();
    let rhs = RObject::boolean(true).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::boolean(false).to_refcount_assigned();
    let rhs = RObject::boolean(false).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::boolean(true).to_refcount_assigned();
    let rhs = RObject::boolean(false).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let lhs = RObject::float(0.1).to_refcount_assigned();
    let rhs = RObject::float(0.1).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::float(0.2).to_refcount_assigned();
    let rhs = RObject::float(0.1).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let lhs = RObject::nil().to_refcount_assigned();
    let rhs = RObject::nil().to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::integer(100).to_refcount_assigned();
    let rhs = RObject::nil().to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let lhs = RObject::integer(100).to_refcount_assigned();
    let rhs = RObject::nil().to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);
}

#[test]
fn test_mrb_object_is_equal_range() {
    let mut vm = VM::empty();

    let s = RObject::integer(1).to_refcount_assigned();
    let e = RObject::integer(10).to_refcount_assigned();
    let lhs = RObject::range(s.clone(), e.clone(), true).to_refcount_assigned();
    let rhs = RObject::range(s.clone(), e.clone(), true).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let s = RObject::integer(1).to_refcount_assigned();
    let e = RObject::integer(10).to_refcount_assigned();
    let lhs = RObject::range(s.clone(), e.clone(), true).to_refcount_assigned();
    let rhs = RObject::range(s.clone(), e.clone(), false).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let s = RObject::integer(1).to_refcount_assigned();
    let e = RObject::integer(10).to_refcount_assigned();
    let e2 = RObject::integer(11).to_refcount_assigned();
    let lhs = RObject::range(s.clone(), e.clone(), true).to_refcount_assigned();
    let rhs = RObject::range(s.clone(), e2.clone(), true).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let s = RObject::string("a".into()).to_refcount_assigned();
    let e = RObject::string("z".into()).to_refcount_assigned();
    let lhs = RObject::range(s.clone(), e.clone(), true).to_refcount_assigned();
    let rhs = RObject::range(s.clone(), e.clone(), true).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let s = RObject::string("a".into()).to_refcount_assigned();
    let e = RObject::string("z".into()).to_refcount_assigned();
    let e2 = RObject::string("A".into()).to_refcount_assigned();
    let lhs = RObject::range(s.clone(), e.clone(), true).to_refcount_assigned();
    let rhs = RObject::range(s.clone(), e2.clone(), true).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);
}

#[test]
fn test_mrb_object_is_equal_array() {
    let mut vm = VM::empty();

    let lhs = RObject::array(vec![]).to_refcount_assigned();
    let rhs = RObject::array(vec![]).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = vec![
        RObject::integer(1).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
        RObject::integer(3).to_refcount_assigned(),
    ];
    let rhs = vec![
        RObject::integer(1).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
        RObject::integer(3).to_refcount_assigned(),
    ];
    let lhs = RObject::array(lhs).to_refcount_assigned();
    let rhs = RObject::array(rhs).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = vec![
        RObject::integer(1).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
        RObject::integer(3).to_refcount_assigned(),
    ];
    let rhs = vec![
        RObject::integer(1).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
        RObject::integer(4).to_refcount_assigned(),
    ];
    let lhs = RObject::array(lhs).to_refcount_assigned();
    let rhs = RObject::array(rhs).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);
}

#[test]
fn test_mrb_object_is_equal_hash() {
    use crate::yamrb::prelude::hash::*;

    let mut vm = VM::empty();

    let lhs = RObject::hash(RHashMap::default()).to_refcount_assigned();
    let rhs = RObject::hash(RHashMap::default()).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::hash(RHashMap::default()).to_refcount_assigned();
    mrb_hash_set_index(
        lhs.clone(),
        RObject::symbol("key1".into()).to_refcount_assigned(),
        RObject::integer(1).to_refcount_assigned(),
    )
    .expect("set index failed");
    mrb_hash_set_index(
        lhs.clone(),
        RObject::symbol("key2".into()).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
    )
    .expect("set index failed");

    let rhs = RObject::hash(RHashMap::default()).to_refcount_assigned();
    mrb_hash_set_index(
        rhs.clone(),
        RObject::symbol("key2".into()).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
    )
    .expect("set index failed");
    mrb_hash_set_index(
        rhs.clone(),
        RObject::symbol("key1".into()).to_refcount_assigned(),
        RObject::integer(1).to_refcount_assigned(),
    )
    .expect("set index failed");

    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::hash(RHashMap::default()).to_refcount_assigned();
    mrb_hash_set_index(
        lhs.clone(),
        RObject::symbol("key1".into()).to_refcount_assigned(),
        RObject::integer(1).to_refcount_assigned(),
    )
    .expect("set index failed");
    mrb_hash_set_index(
        lhs.clone(),
        RObject::symbol("key2".into()).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
    )
    .expect("set index failed");

    let rhs = RObject::hash(RHashMap::default()).to_refcount_assigned();
    mrb_hash_set_index(
        rhs.clone(),
        RObject::symbol("key2".into()).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
    )
    .expect("set index failed");
    mrb_hash_set_index(
        rhs.clone(),
        RObject::symbol("key1".into()).to_refcount_assigned(),
        RObject::integer(3).to_refcount_assigned(),
    )
    .expect("set index failed");

    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);

    let lhs = RObject::hash(RHashMap::default()).to_refcount_assigned();
    mrb_hash_set_index(
        lhs.clone(),
        RObject::symbol("key1".into()).to_refcount_assigned(),
        RObject::integer(1).to_refcount_assigned(),
    )
    .expect("set index failed");
    mrb_hash_set_index(
        lhs.clone(),
        RObject::symbol("key2".into()).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
    )
    .expect("set index failed");

    let rhs = RObject::hash(RHashMap::default()).to_refcount_assigned();
    mrb_hash_set_index(
        rhs.clone(),
        RObject::symbol("key2".into()).to_refcount_assigned(),
        RObject::integer(2).to_refcount_assigned(),
    )
    .expect("set index failed");
    mrb_hash_set_index(
        rhs.clone(),
        RObject::symbol("key1-b".into()).to_refcount_assigned(),
        RObject::integer(1).to_refcount_assigned(),
    )
    .expect("set index failed");

    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);
}

#[test]
fn test_mrb_object_is_equal_klass() {
    let mut vm = VM::empty();

    let lhs: Rc<RClass> = vm.get_class_by_name("String");
    let rhs: Rc<RClass> = RObject::string("String".into()).get_class(&vm);
    let lhs = RObject::class(lhs.clone(), &mut vm);
    let rhs = RObject::class(rhs.clone(), &mut vm);
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs: Rc<RClass> = RObject::integer(5471).get_class(&vm);
    let rhs: Rc<RClass> = RObject::string("String".into()).get_class(&vm);
    let lhs = RObject::class(lhs.clone(), &mut vm);
    let rhs = RObject::class(rhs.clone(), &mut vm);
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);
}

#[test]
fn test_mrb_object_is_equal_instance() {
    let mut vm = VM::empty();

    let lhs = RObject::instance(vm.object_class.clone()).to_refcount_assigned();
    let rhs = lhs.clone();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(ret);

    let lhs = RObject::instance(vm.object_class.clone()).to_refcount_assigned();
    let rhs = RObject::instance(vm.object_class.clone()).to_refcount_assigned();
    let ret: bool = mrb_object_is_equal(&mut vm, lhs, rhs)
        .as_ref()
        .try_into()
        .expect("must return bool");
    assert!(!ret);
}

fn mrb_object_extend(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;

    if args.is_empty() {
        return Err(Error::ArgumentError(
            "wrong number of arguments (given 0, expected 1+)".to_string(),
        ));
    }

    this.check_frozen()?;
    let singleton = match this.tt {
        RType::Class | RType::Module => this.initialize_or_get_singleton_class_for_class(vm),
        _ => this.initialize_or_get_singleton_class(vm),
    };
    for arg in args.iter().rev() {
        let RValue::Module(m) = &arg.value else {
            return Err(Error::TypeMismatch);
        };
        super::module::mrb_include_module(&singleton, m.clone())?;
        vm.bump_method_version();
        vm.bump_const_version();
        mrb_funcall(
            vm,
            Some(arg.clone()),
            "extended",
            std::slice::from_ref(&this),
        )?;
    }
    Ok(this)
}

fn no_match(_vm: &mut VM, args: &[Value]) -> ResultValue {
    super::module::arity(args.len(), 1, 1)?;
    Ok(RObject::nil_rc())
}

fn not_match(vm: &mut VM, args: &[Value]) -> ResultValue {
    let recv = vm.getself()?;
    Ok(RObject::boolean_rc(
        mrb_funcall(vm, Some(recv), "=~", args)?.is_falsy(),
    ))
}

fn freeze(vm: &mut VM, _: &[Value]) -> ResultValue {
    let obj = vm.getself()?;
    obj.freeze();
    if let Some(sc) = obj.get_singleton_class() {
        RObject::class(sc, vm).freeze();
    }
    Ok(obj)
}

fn frozen(vm: &mut VM, _: &[Value]) -> ResultValue {
    Ok(RObject::boolean_rc(vm.getself()?.is_frozen()))
}

fn object_send(vm: &mut VM, args: &[Value]) -> ResultValue {
    forward_send(vm, args, false)
}

fn forward_send(vm: &mut VM, args: &[Value], public: bool) -> ResultValue {
    let block = vm.native_block.clone();
    let args = vm.native_args(args);
    super::module::arity(args.len(), 1, usize::MAX)?;
    let name = args[0].intern()?.name;
    let recv = vm.getself()?;
    if public
        && resolve_method(&recv.singleton_or_this_class(vm), &name)
            .is_some_and(|(m, _)| !matches!(m.method_visibility(&name), Visibility::Public))
    {
        return Err(Error::NoMethodError(name));
    }
    vm.forward_keywords();
    mrb_funcall_with_block(vm, Some(recv), &name, &args[1..], block)
}

pub(crate) fn valid_ivar(name: &str) -> bool {
    let Some(body) = name.strip_prefix('@') else {
        return false;
    };
    let mut chars = body.chars();
    chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric())
}

fn ivar_arg(args: &[Value], n: usize) -> Result<String, Error> {
    super::module::arity(args.len(), n, n)?;
    let name = args[0].intern()?.name;
    if !valid_ivar(&name) {
        return Err(Error::NameError(format!(
            "invalid instance variable name {name}"
        )));
    }
    Ok(name)
}

fn ivar_get(vm: &mut VM, args: &[Value]) -> ResultValue {
    Ok(vm.getself()?.get_ivar(&ivar_arg(args, 1)?))
}

fn ivar_set(vm: &mut VM, args: &[Value]) -> ResultValue {
    let recv = vm.getself()?;
    recv.check_frozen()?;
    recv.set_ivar(ivar_arg(args, 2)?, args[1].clone());
    Ok(args[1].clone())
}

fn ivar_defined(vm: &mut VM, args: &[Value]) -> ResultValue {
    Ok(RObject::boolean_rc(
        vm.getself()?
            .ivar
            .borrow()
            .contains_key(&ivar_arg(args, 1)?),
    ))
}

fn ivars(vm: &mut VM, _: &[Value]) -> ResultValue {
    Ok(RObject::array(
        vm.getself()?
            .ivar
            .borrow()
            .keys()
            .filter(|s| valid_ivar(s))
            .map(|s| RObject::symbol(RSym::new(s.to_string())).to_refcount_assigned())
            .collect(),
    )
    .to_refcount_assigned())
}

fn remove_ivar(vm: &mut VM, args: &[Value]) -> ResultValue {
    let recv = vm.getself()?;
    let name = ivar_arg(args, 1)?;
    recv.check_frozen()?;
    recv.ivar
        .borrow_mut()
        .remove(&name)
        .ok_or_else(|| Error::NameError(format!("instance variable {name} not defined")))
}

fn identity(vm: &mut VM, args: &[Value]) -> ResultValue {
    super::module::arity(args.len(), 1, 1)?;
    Ok(RObject::boolean_rc(vm.getself()?.same_identity(&args[0])))
}

fn negate(vm: &mut VM, _: &[Value]) -> ResultValue {
    Ok(RObject::boolean_rc(vm.getself()?.is_falsy()))
}

fn instance_eval(vm: &mut VM, _: &[Value]) -> ResultValue {
    let recv = vm.getself()?;
    let block = vm
        .native_block
        .clone()
        .ok_or_else(|| Error::ArgumentError("no block given".into()))?;
    let sc = if matches!(recv.value, RValue::Class(_) | RValue::Module(_)) {
        recv.initialize_or_get_singleton_class_for_class(vm)
    } else {
        recv.initialize_or_get_singleton_class(vm)
    };
    mrb_call_block_under(
        vm,
        block,
        recv.clone(),
        std::slice::from_ref(&recv),
        crate::yamrb::vm::TargetContext::Class(sc),
    )
}

fn copy(vm: &mut VM, clone: bool) -> ResultValue {
    let src = vm.getself()?;
    if src.is_immediate() || matches!(src.tt, RType::Symbol | RType::Float) {
        return Ok(src);
    }
    let duplicate = match &src.value {
        RValue::Class(c) => {
            let new = Rc::new(RClass::new("", c.super_class.clone(), None));
            new.instance_type.set(super::class::instance_type(c));
            new.update_module_weakref();
            new.module.copy_methods_from(&c.module);
            RObject::class(new, vm)
        }
        RValue::Module(m) => {
            let new = Rc::new(RModule::new(""));
            new.copy_methods_from(m);
            RObject::class_or_module(new, vm)
        }
        _ => src.dup_object(),
    };
    let mut iv = src.ivar.borrow().clone();
    iv.thaw();
    duplicate.ivar.replace(iv);
    if (clone || matches!(src.tt, RType::Class | RType::Module))
        && let Some(sc) = src.get_singleton_class()
    {
        let new = Rc::new(RClass::new_singleton(
            &format!(
                "#<Class:{}>",
                duplicate
                    .namespace()
                    .map_or_else(|_| duplicate.get_class(vm).full_name(), |m| m.full_name())
            ),
            sc.super_class.clone(),
            None,
        ));
        new.update_module_weakref();
        new.module.copy_methods_from(&sc.module);
        new.attached.replace(Some(Rc::downgrade(&duplicate)));
        duplicate.set_singleton_class(Some(new));
    }
    let previous = vm.copying_object.replace(duplicate.clone());
    let result = mrb_funcall(
        vm,
        Some(duplicate.clone()),
        "initialize_copy",
        std::slice::from_ref(&src),
    );
    vm.copying_object = previous;
    result?;
    if clone && src.is_frozen() {
        duplicate.freeze()
    }
    Ok(duplicate)
}

fn dup(vm: &mut VM, _: &[Value]) -> ResultValue {
    copy(vm, false)
}

fn clone_object(vm: &mut VM, _: &[Value]) -> ResultValue {
    copy(vm, true)
}

fn inspect(vm: &mut VM, _: &[Value]) -> ResultValue {
    let obj = vm.getself()?;
    let mut base: String = mrb_object_to_s(vm, &[])?.as_ref().try_into()?;
    if obj.is_main() {
        return Ok(RObject::string(base).to_refcount_assigned());
    }
    let names: Vec<_> = obj
        .ivar
        .borrow()
        .keys()
        .filter(|k| valid_ivar(k))
        .cloned()
        .collect();
    if !names.is_empty() {
        base.pop();
        for key in names {
            let value = obj.ivar.borrow().get(&key).cloned();
            if let Some(value) = value {
                let desc = if value.same_identity(&obj) {
                    "...".into()
                } else {
                    String::try_from(mrb_funcall(vm, Some(value), "inspect", &[])?.as_ref())?
                };
                base.push_str(&format!(" {key}={desc}"));
            }
        }
        base.push('>');
    }
    Ok(RObject::string(base).to_refcount_assigned())
}

fn backtick(_vm: &mut VM, _: &[Value]) -> ResultValue {
    Err(Error::TaggedError(
        "NotImplementedError".into(),
        "command execution is unavailable".into(),
    ))
}
