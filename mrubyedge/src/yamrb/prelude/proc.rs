use crate::yamrb::helpers::invoke_block;
use crate::yamrb::optable::EnterArgInfo;
use std::rc::Rc;

use crate::{
    Error,
    yamrb::{
        helpers::{mrb_call_block, mrb_define_class_cmethod, mrb_define_cmethod},
        value::*,
        vm::{Breadcrumb, VM},
    },
};

pub(crate) fn initialize_proc(vm: &mut VM) {
    let proc_class = vm.define_standard_class("Proc");

    mrb_define_class_cmethod(vm, proc_class.clone(), "new", Box::new(mrb_proc_new));

    mrb_define_cmethod(
        vm,
        proc_class.clone(),
        "to_proc",
        Box::new(|vm, args| {
            super::module::arity(vm.native_args(args).len(), 0, 0)?;
            vm.getself()
        }),
    );
    for name in ["call", "[]"] {
        mrb_define_cmethod(vm, proc_class.clone(), name, Box::new(mrb_proc_call));
    }
    mrb_define_cmethod(
        vm,
        proc_class.clone(),
        "lambda?",
        Box::new(|vm, _| {
            let obj = vm.getself()?;
            let RValue::Proc(p) = &obj.value else {
                return Err(Error::TypeMismatch);
            };
            Ok(RObject::boolean_rc(p.is_lambda))
        }),
    );
    mrb_define_cmethod(vm, proc_class.clone(), "arity", Box::new(mrb_proc_arity));
    for name in ["==", "eql?"] {
        mrb_define_cmethod(
            vm,
            proc_class.clone(),
            name,
            Box::new(|vm, args| {
                let obj = vm.getself()?;
                let other = args
                    .first()
                    .ok_or_else(|| Error::ArgumentError("expected one argument".into()))?;
                let (RValue::Proc(a), RValue::Proc(b)) = (&obj.value, &other.value) else {
                    return Ok(RObject::boolean_rc(false));
                };
                Ok(RObject::boolean_rc(proc_id(a) == proc_id(b)))
            }),
        );
    }
    mrb_define_cmethod(
        vm,
        proc_class,
        "hash",
        Box::new(|vm, _| {
            let obj = vm.getself()?;
            let RValue::Proc(p) = &obj.value else {
                return Err(Error::TypeMismatch);
            };
            let (code, env) = proc_id(p);
            Ok(RObject::integer_rc((code ^ env.rotate_left(11)) as i64))
        }),
    );
}

fn mrb_proc_new(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = vm.native_block.clone().ok_or_else(|| {
        Error::ArgumentError("tried to create Proc object without a block".into())
    })?;
    let class = vm.getself()?;
    let RValue::Class(class) = &class.value else {
        return Err(Error::TypeMismatch);
    };
    if Rc::ptr_eq(class, &block.get_class(vm)) {
        return Ok(block);
    }
    let RValue::Proc(p) = &block.value else {
        return Err(Error::TypeMismatch);
    };
    let obj = RObject::proc(p.clone())
        .with_class(class.clone())
        .to_refcount_assigned();
    super::super::helpers::mrb_funcall_with_block(
        vm,
        Some(obj.clone()),
        "initialize",
        vm.native_args(args),
        Some(block),
    )?;
    Ok(obj)
}

pub fn mrb_proc_call(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    // Keywords belong to the block being invoked through Proc#call.
    vm.forward_keywords();
    invoke_block(
        vm,
        this,
        None,
        vm.native_args(args),
        vm.native_block.clone(),
        0,
        None,
    )
}

fn mrb_proc_arity(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let obj = vm.getself()?;
    let RValue::Proc(p) = &obj.value else {
        return Err(Error::TypeMismatch);
    };
    let Some(first) = p.irep.as_ref().and_then(|ir| ir.code.first()) else {
        return Ok(RObject::integer_rc(-1));
    };
    if !matches!(first.code, crate::rite::insn::OpCode::ENTER) {
        return Ok(RObject::integer_rc(0));
    }
    let spec = EnterArgInfo::from(first.operand.as_w()?);
    let required = i64::from(spec.m1 + spec.m2);
    Ok(RObject::integer_rc(
        if spec.r != 0 || (p.is_lambda && spec.o != 0) {
            -1 - required
        } else {
            required
        },
    ))
}

fn proc_id(p: &RProc) -> (usize, usize) {
    if let Some(callback) = &p.native_callback {
        return (0, Rc::as_ptr(&callback.0) as usize);
    }
    (
        p.irep
            .as_ref()
            .map_or(p.func.unwrap_or_default(), |ir| ir.__id),
        p.environ.as_ref().map_or(0, |env| Rc::as_ptr(env) as usize),
    )
}
