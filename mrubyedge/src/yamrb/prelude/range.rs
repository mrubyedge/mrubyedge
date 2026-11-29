use super::collection::equal;
use crate::yamrb::helpers::mrb_define_class_cmethod;
use crate::yamrb::helpers::mrb_funcall;
use std::rc::Rc;

use crate::{
    Error,
    yamrb::{
        helpers::{mrb_call_block_breakable, mrb_define_cmethod},
        prelude::module::mrb_include_module,
        value::{RObject, RValue},
        vm::VM,
    },
};

pub(crate) fn initialize_range(vm: &mut VM) {
    let range_class = vm.define_standard_class("Range");

    mrb_define_cmethod(vm, range_class.clone(), "each", Box::new(mrb_range_each));

    let enumerable_module = vm.get_module_by_name("Enumerable");
    mrb_include_module(&range_class, enumerable_module).expect("failed to include Enumerable");
    mrb_define_class_cmethod(
        vm,
        range_class.clone(),
        "new",
        Box::new(|vm, args| match vm.native_args(args) {
            [beg, end] => make_range(vm, beg.clone(), end.clone(), false),
            [beg, end, exc] => make_range(vm, beg.clone(), end.clone(), exc.is_truthy()),
            _ => Err(Error::ArgumentError("expected 2..3 arguments".into())),
        }),
    );
    for name in ["begin", "first", "end", "last", "exclude_end?"] {
        mrb_define_cmethod(
            vm,
            range_class.clone(),
            name,
            Box::new(move |vm, args| {
                super::module::arity(vm.native_args(args).len(), 0, 0)?;
                let this = vm.getself()?;
                let RValue::Range(beg, end, exc) = &this.value else {
                    return Err(Error::TypeMismatch);
                };
                Ok(match name {
                    "exclude_end?" => RObject::boolean_rc(*exc),
                    "end" | "last" => end.clone(),
                    _ => beg.clone(),
                })
            }),
        );
    }
    for name in ["==", "eql?"] {
        mrb_define_cmethod(
            vm,
            range_class.clone(),
            name,
            Box::new(move |vm, args| {
                let this = vm.getself()?;
                let RValue::Range(a, b, exc) = &this.value else {
                    return Err(Error::TypeMismatch);
                };
                let [other] = vm.native_args(args) else {
                    return Err(Error::ArgumentError("expected one argument".into()));
                };
                let RValue::Range(x, y, exc2) = &other.value else {
                    return Ok(RObject::boolean_rc(false));
                };
                Ok(RObject::boolean_rc(
                    exc == exc2 && equal(vm, a, x, name)? && equal(vm, b, y, name)?,
                ))
            }),
        );
    }
    for name in ["to_s", "inspect"] {
        mrb_define_cmethod(
            vm,
            range_class.clone(),
            name,
            Box::new(move |vm, args| {
                super::module::arity(vm.native_args(args).len(), 0, 0)?;
                let this = vm.getself()?;
                let RValue::Range(a, b, exc) = &this.value else {
                    return Err(Error::TypeMismatch);
                };
                let mut result = Vec::new();
                if !a.is_nil() {
                    result.extend(Vec::<u8>::try_from(
                        mrb_funcall(vm, Some(a.clone()), name, &[])?.as_ref(),
                    )?);
                }
                result.extend(if *exc { &b"..."[..] } else { &b".."[..] });
                if !b.is_nil() {
                    result.extend(Vec::<u8>::try_from(
                        mrb_funcall(vm, Some(b.clone()), name, &[])?.as_ref(),
                    )?);
                }
                Ok(RObject::string_from_vec(result).to_refcount_assigned())
            }),
        );
    }
    for name in ["include?", "member?", "==="] {
        mrb_define_cmethod(
            vm,
            range_class.clone(),
            name,
            Box::new(mrb_range_is_include),
        );
    }
    mrb_define_cmethod(
        vm,
        range_class.clone(),
        "initialize",
        Box::new(|_, _| Err(Error::NameError("range already initialized".into()))),
    );
    mrb_define_cmethod(
        vm,
        range_class.clone(),
        "initialize_copy",
        Box::new(|vm, args| {
            super::module::arity(vm.native_args(args).len(), 1, 1)?;
            let this = vm.getself()?;
            if vm.copying(&this) {
                Ok(this)
            } else {
                Err(Error::NameError("range already initialized".into()))
            }
        }),
    );
    mrb_define_cmethod(
        vm,
        range_class.clone(),
        "hash",
        Box::new(|vm, args| {
            super::module::arity(vm.native_args(args).len(), 0, 0)?;
            let this = vm.getself()?;
            let RValue::Range(a, b, exc) = &this.value else {
                return Err(Error::TypeMismatch);
            };
            let mut code = *exc as i64;
            for item in [a, b] {
                let part: i64 = mrb_funcall(vm, Some(item.clone()), "hash", &[])?
                    .as_ref()
                    .try_into()?;
                code = code.wrapping_mul(31).wrapping_add(part);
            }
            Ok(RObject::integer_rc(code))
        }),
    );
}

pub fn mrb_range_is_include(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let RValue::Range(beg, end, excl) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    let [obj] = vm.native_args(args) else {
        return Err(Error::ArgumentError("expected one argument".into()));
    };
    for (bound, first) in [(beg, true), (end, false)] {
        if bound.is_nil() {
            continue;
        }
        let sign = mrb_funcall(vm, Some(bound.clone()), "<=>", std::slice::from_ref(obj))?;
        if !matches!(sign.value, RValue::Integer(n) if if first {n <= 0} else {n > 0 || n == 0 && !excl})
        {
            return Ok(RObject::boolean_rc(false));
        }
    }
    Ok(RObject::boolean_rc(true))
}

pub fn mrb_range_each(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let RValue::Range(beg, end, excl) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    let block = super::collection::iteration_block(vm, args)?;
    let mut item = beg.clone();
    loop {
        if !end.is_nil() {
            let sign = mrb_funcall(vm, Some(item.clone()), "<=>", std::slice::from_ref(end))?;
            let RValue::Integer(n) = sign.value else {
                return Err(Error::TypeMismatch);
            };
            if n > 0 || n == 0 && *excl {
                break;
            }
            if let Some(v) =
                mrb_call_block_breakable(vm, block.clone(), None, std::slice::from_ref(&item))?
            {
                return Ok(v);
            }
            if n == 0 {
                break;
            }
        } else if let Some(v) =
            mrb_call_block_breakable(vm, block.clone(), None, std::slice::from_ref(&item))?
        {
            return Ok(v);
        }
        item = match item.value {
            RValue::Integer(n) => RObject::integer_rc(
                n.checked_add(1)
                    .ok_or_else(|| Error::RangeError("integer overflow".into()))?,
            ),
            _ => mrb_funcall(vm, Some(item), "succ", &[])?,
        }
    }
    Ok(this)
}

pub(crate) fn make_range(
    vm: &mut VM,
    a: Rc<RObject>,
    b: Rc<RObject>,
    exc: bool,
) -> Result<Rc<RObject>, Error> {
    if !(a.is_nil()
        || b.is_nil()
        || matches!(
            (&a.value, &b.value),
            (RValue::Integer(_), RValue::Integer(_))
        ))
        && mrb_funcall(vm, Some(a.clone()), "<=>", std::slice::from_ref(&b))?.is_nil()
    {
        return Err(Error::ArgumentError("bad value for range".into()));
    }
    Ok(RObject::range(a, b, exc).to_refcount_assigned())
}
