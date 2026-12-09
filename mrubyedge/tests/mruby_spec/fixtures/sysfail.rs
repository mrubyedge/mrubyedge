use mrubyedge::{
    Error,
    yamrb::{helpers::mrb_define_class_cmethod, value::RObject, vm::VM},
};

pub(super) fn install(vm: &mut VM) {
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
            let errno = i64::try_from(
                args.first()
                    .ok_or_else(|| Error::ArgumentError("expected errno".into()))?
                    .as_ref(),
            )?;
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
}
