//! Shared conversion helpers for the compat layer.

use std::rc::Rc;

use crate::Error;
use crate::yamrb::value::{RClass, RObject, RValue};

pub(crate) fn nil() -> Rc<RObject> {
    RObject::nil_rc()
}

pub(crate) fn ret_bool(b: bool) -> Rc<RObject> {
    RObject::boolean_rc(b)
}

pub(crate) fn arg_i64(args: &[Rc<RObject>], i: usize) -> Result<i64, Error> {
    args.get(i)
        .and_then(|v| i64::try_from(v.as_ref()).ok())
        .ok_or_else(|| Error::ArgumentError(format!("expected Integer at arg {i}")))
}

pub(crate) fn arg_f64(args: &[Rc<RObject>], i: usize) -> Result<f64, Error> {
    args.get(i)
        .and_then(|v| f64::try_from(v.as_ref()).ok())
        .ok_or_else(|| Error::ArgumentError(format!("expected number at arg {i}")))
}

pub(crate) fn arg_string(args: &[Rc<RObject>], i: usize) -> Result<String, Error> {
    match args.get(i) {
        Some(o) => match &o.value {
            RValue::String(s, _) => Ok(String::from_utf8_lossy(&s.borrow()).to_string()),
            _ => Err(Error::ArgumentError(format!("expected String at arg {i}"))),
        },
        None => Err(Error::ArgumentError(format!("missing arg {i}"))),
    }
}

/// Whether `start` inherits from `target` (identity excluded).
pub(crate) fn inherits_from(start: &Rc<RClass>, target: &Rc<RClass>) -> bool {
    let mut cur = start.super_class.clone();
    while let Some(c) = cur {
        if Rc::ptr_eq(&c, target) {
            return true;
        }
        cur = c.super_class.clone();
    }
    false
}

pub(crate) fn class_rc(vm: &crate::yamrb::vm::VM, name: &str) -> Result<Rc<RClass>, Error> {
    let obj = vm
        .get_const_by_name(name)
        .ok_or_else(|| Error::NameError(name.to_string()))?;
    match &obj.value {
        RValue::Class(c) => Ok(c.clone()),
        _ => Err(Error::NameError(name.to_string())),
    }
}

macro_rules! native {
    ($kind:ident, $vm:expr, $target:expr, $name:expr, $func:expr) => {{
        #[allow(clippy::redundant_clone)]
        let target = $target.clone();
        $kind($vm, target, $name, Box::new($func));
    }};
}

pub(crate) use native;
