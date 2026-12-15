// The Comparable module: derives the comparison family from <=>.

use std::rc::Rc;

use crate::Error;
use crate::compat::util::{class_rc, ret_bool};
use crate::yamrb::helpers::mrb_funcall;
use crate::yamrb::prelude::module::mrb_include_module;
use crate::yamrb::value::RObject;
use crate::yamrb::vm::VM;

type CMethod = fn(&mut VM, &[Rc<RObject>]) -> Result<Rc<RObject>, Error>;

/// Result of `<=>` as a Rust ordering; None means incomparable.
fn cmp(vm: &mut VM, other: &Rc<RObject>) -> Result<Option<i64>, Error> {
    let this = vm.getself()?;
    let r = mrb_funcall(vm, Some(this), "<=>", std::slice::from_ref(other))?;
    if r.is_nil() {
        return Ok(None);
    }
    i64::try_from(r.as_ref())
        .map(Some)
        .map_err(|_| Error::ArgumentError("bad <=> result".into()))
}

fn arg(args: &[Rc<RObject>]) -> Result<&Rc<RObject>, Error> {
    args.first()
        .ok_or_else(|| Error::ArgumentError("expected an argument".into()))
}

fn cm_comparable_lt(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let o = arg(args)?;
    Ok(ret_bool(matches!(cmp(vm, o)?, Some(v) if v < 0)))
}

fn cm_comparable_le(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let o = arg(args)?;
    Ok(ret_bool(matches!(cmp(vm, o)?, Some(v) if v <= 0)))
}

fn cm_comparable_gt(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let o = arg(args)?;
    Ok(ret_bool(matches!(cmp(vm, o)?, Some(v) if v > 0)))
}

fn cm_comparable_ge(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let o = arg(args)?;
    Ok(ret_bool(matches!(cmp(vm, o)?, Some(v) if v >= 0)))
}

fn cm_comparable_eq(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let o = arg(args)?;
    match cmp(vm, o) {
        Ok(Some(0)) => Ok(ret_bool(true)),
        Ok(_) => Ok(ret_bool(false)),
        // Core Object#<=> raises ArgumentError for incompatible types (e.g. `1 <=> nil`).
        // Treat incomparable operands as not equal, matching Ruby's Comparable#==.
        Err(Error::ArgumentError(_)) => {
            vm.exception.take();
            Ok(ret_bool(false))
        }
        Err(e) => Err(e),
    }
}

fn arg_pair(args: &[Rc<RObject>]) -> Result<(Rc<RObject>, Rc<RObject>), Error> {
    match (args.first(), args.get(1)) {
        (Some(lo), Some(hi)) => Ok((lo.clone(), hi.clone())),
        _ => Err(Error::ArgumentError("two arguments required".into())),
    }
}

// Comparable#between?(lo, hi).
fn cm_comparable_between(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let (lo, hi) = arg_pair(args)?;
    Ok(match cmp(vm, &lo)? {
        Some(v) if v < 0 => ret_bool(false),
        _ => ret_bool(matches!(cmp(vm, &hi)?, Some(v) if v <= 0)),
    })
}

// Comparable#clamp(lo, hi).
fn cm_comparable_clamp(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let (lo, hi) = arg_pair(args)?;
    if matches!(cmp_pair(vm, &hi, &lo)?, Some(v) if v < 0) {
        return Err(Error::ArgumentError(
            "min argument must be smaller than max".into(),
        ));
    }
    Ok(match cmp(vm, &lo)? {
        Some(v) if v < 0 => lo,
        _ => match cmp(vm, &hi)? {
            Some(v) if v > 0 => hi,
            _ => this,
        },
    })
}

fn cmp_pair(vm: &mut VM, a: &Rc<RObject>, b: &Rc<RObject>) -> Result<Option<i64>, Error> {
    let r = mrb_funcall(vm, Some(a.clone()), "<=>", std::slice::from_ref(b))?;
    if r.is_nil() {
        return Ok(None);
    }
    i64::try_from(r.as_ref())
        .map(Some)
        .map_err(|_| Error::ArgumentError("bad <=> result".into()))
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    let comparable = vm.define_module("Comparable", None);
    let defs: &[(&str, CMethod)] = &[
        ("<", cm_comparable_lt),
        ("<=", cm_comparable_le),
        (">", cm_comparable_gt),
        (">=", cm_comparable_ge),
        ("==", cm_comparable_eq),
        ("between?", cm_comparable_between),
        ("clamp", cm_comparable_clamp),
    ];
    for (name, func) in defs {
        crate::yamrb::helpers::mrb_define_module_cmethod(
            vm,
            comparable.clone(),
            name,
            Box::new(*func),
        );
    }

    // Core scalar types gain between?/clamp through Comparable.
    for name in ["Integer", "Float", "String"] {
        let class = class_rc(vm, name)?;
        mrb_include_module(&class, comparable.clone())?;
    }
    Ok(())
}
