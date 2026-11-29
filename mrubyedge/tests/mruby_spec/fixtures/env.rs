use super::argument;
use mrubyedge::{
    Error,
    yamrb::{
        helpers::{mrb_define_cmethod, mrb_native_proc},
        value::{RObject, RValue},
        vm::{ENV, VM},
    },
};
use std::rc::Rc;
type Value = Rc<RObject>;

fn environment(args: &[Value]) -> Result<Option<&Rc<ENV>>, Error> {
    match &argument(args, 0)?.value {
        RValue::Proc(proc) => Ok(proc.environ.as_ref()),
        _ => Err(Error::TypeMismatch),
    }
}

pub(super) fn install(vm: &mut VM) {
    let object = vm.object_class.clone();
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__env_svar_read",
        Box::new(|vm, _| Ok(vm.last_line())),
    );
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__env_svar_write",
        Box::new(|vm, args| {
            let value = argument(args, 0)?.clone();
            vm.set_last_line(value.clone());
            Ok(value)
        }),
    );
    for (name, symbol) in [("__env_svar?", false), ("__env_svar_slot", true)] {
        mrb_define_cmethod(
            vm,
            object.clone(),
            name,
            Box::new(move |_, args| {
                let present = environment(args)?.is_some_and(|env| env.special.borrow().is_some());
                if symbol {
                    Ok(
                        RObject::symbol(if present { "svar" } else { "none" }.into())
                            .to_refcount_assigned(),
                    )
                } else {
                    Ok(RObject::boolean_rc(present))
                }
            }),
        );
    }
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__env_len",
        Box::new(|_, args| {
            Ok(RObject::integer_rc(
                environment(args)?.map_or(0, |env| env.nlocals) as i64,
            ))
        }),
    );
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__env_cfunc_proc",
        Box::new(|vm, args| {
            let captured = argument(args, 0)?.clone();
            mrb_native_proc(vm, Box::new(move |_, _| Ok(captured.clone())))
        }),
    );
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__env_shutdown_svar",
        super::unavailable("requires the C mrb_close atexit hook during MRB_GC_STRESS teardown"),
    );
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__env_set_bidx_eval_count",
        super::unavailable("MRB_ENV_SET_BIDX is a C preprocessor macro"),
    );
}
