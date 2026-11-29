//! Native equivalents of the small probes installed by mruby-test/driver.c.
use std::rc::Rc;

use mrubyedge::Error;
use mrubyedge::yamrb::{
    helpers::{
        mrb_define_class_cmethod, mrb_define_cmethod, mrb_define_singleton_cmethod, mrb_native_proc,
    },
    value::{RException, RFn, RObject, RValue},
    vm::{ENV, VM},
};

type Value = Rc<RObject>;

fn argument(args: &[Value], index: usize) -> Result<&Value, Error> {
    args.get(index)
        .ok_or_else(|| Error::ArgumentError("missing fixture argument".into()))
}

fn environment(args: &[Value]) -> Result<Option<&Rc<ENV>>, Error> {
    match &argument(args, 0)?.value {
        RValue::Proc(proc) => Ok(proc.environ.as_ref()),
        _ => Err(Error::TypeMismatch),
    }
}

fn unavailable(reason: &'static str) -> RFn {
    Box::new(move |_, _| Err(Error::TaggedError("MRubyTestSkip".into(), reason.into())))
}

fn unimplemented_method(vm: &mut VM, _: &[Value]) -> Result<Value, Error> {
    let description = "function is unimplemented on this machine";
    let name = vm
        .current_breadcrumb
        .as_ref()
        .and_then(|frame| frame.caller.as_ref());
    let message = name.map_or_else(
        || description.to_owned(),
        |name| format!("{name}() {description}"),
    );
    Err(Error::TaggedError("NotImplementedError".into(), message))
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
        unavailable("requires the C mrb_close atexit hook during MRB_GC_STRESS teardown"),
    );
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__env_set_bidx_eval_count",
        unavailable("MRB_ENV_SET_BIDX is a C preprocessor macro"),
    );
    mrb_define_cmethod(
        vm,
        object.clone(),
        "__gc_add_region_undersized",
        unavailable("mrb_gc_add_region accepts a raw C heap region"),
    );
    mrb_define_cmethod(
        vm,
        object,
        "__iv_set_hidden",
        Box::new(|vm, args| {
            let name = argument(args, 0)?.intern()?.name;
            let value = argument(args, 1)?.clone();
            vm.getself()?.set_ivar(name, value.clone());
            Ok(value)
        }),
    );

    let test = vm.define_class("TestNotImplement", None, None);
    mrb_define_cmethod(vm, test.clone(), "gone", Box::new(unimplemented_method));
    mrb_define_class_cmethod(vm, test.clone(), "gone", Box::new(unimplemented_method));
    test.mark_unimplemented("gone");
    RObject::class_singleton(test.clone(), vm).mark_unimplemented("gone");
    let result = unimplemented_method(vm, &[]);
    let raised = result.is_err();
    let result = result.unwrap_or_else(|err| {
        RObject::exception(Rc::new(RException::from_error(vm, &err))).to_refcount_assigned()
    });
    test.consts
        .borrow_mut()
        .insert("NAMELESS_RAISED".into(), RObject::boolean_rc(raised));
    test.consts
        .borrow_mut()
        .insert("NAMELESS_RESULT".into(), result);

    let sysfail = vm.define_class("TestSysFail", None, None);
    let has_system_error = vm.consts.contains_key("SystemCallError");
    sysfail.consts.borrow_mut().insert(
        "SYSTEM_CALL_ERROR_DEFINED".into(),
        RObject::boolean_rc(has_system_error),
    );
    mrb_define_class_cmethod(
        vm,
        sysfail,
        "fail",
        Box::new(move |_, args| {
            let errno = i64::try_from(argument(args, 0)?.as_ref())?;
            let mut message = if has_system_error {
                std::io::Error::from_raw_os_error(errno as i32).to_string()
            } else {
                format!("errno: {errno}")
            };
            if let Some(detail) = args.get(1).filter(|v| !v.is_nil()) {
                message.push_str(" - ");
                message.push_str(&String::try_from(detail.as_ref())?);
            }
            if has_system_error {
                Err(Error::TaggedError("SystemCallError".into(), message))
            } else {
                Err(Error::RuntimeError(message))
            }
        }),
    );

    vm.define_module("Mrbtest", None);
    mrb_define_singleton_cmethod(
        vm,
        vm.consts["Mrbtest"].clone(),
        "nofree_cstr?",
        unavailable("requires the C static string buffer and mrb_str_to_cstr ownership flags"),
    );
    vm.define_module("TestVFormat", None);
    mrb_define_singleton_cmethod(
        vm,
        vm.consts["TestVFormat"].clone(),
        "z",
        unavailable("mrb_vformat formats a C va_list and has no Rust VM entry point"),
    );
    vm.define_module("AryShared", None);
    let ary = vm.consts["AryShared"].clone();
    mrb_define_singleton_cmethod(
        vm,
        ary.clone(),
        "heap_empty?",
        Box::new(|_, args| {
            let RValue::Array(items) = &argument(args, 0)?.value else {
                return Err(Error::TypeMismatch);
            };
            let items = items.borrow();
            Ok(RObject::boolean_rc(
                items.is_empty() && items.capacity() > 0,
            ))
        }),
    );
    mrb_define_singleton_cmethod(
        vm,
        ary,
        "copy_ptr_null?",
        unavailable("mrb_ary_make_shared_copy exposes a C shared-buffer pointer"),
    );
}
