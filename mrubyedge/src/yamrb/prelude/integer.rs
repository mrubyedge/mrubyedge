use std::rc::Rc;

#[cfg(feature = "bigint")]
use num_bigint::BigInt;
#[cfg(feature = "bigint")]
use num_traits::{Signed, ToPrimitive, Zero};

use crate::Error;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_define_cmethod_fast};

use crate::yamrb::value::{FastOp, RValue};
use crate::yamrb::{helpers::mrb_call_block_breakable, value::RObject, vm::VM};

pub(crate) fn initialize_integer(vm: &mut VM) {
    let integer_class = vm.define_standard_class("Integer");

    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "[]",
        Box::new(mrb_integer_bitref),
    );
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "-@",
        Box::new(mrb_integer_negative),
    );
    mrb_define_cmethod(vm, integer_class.clone(), "+", Box::new(mrb_integer_add));
    mrb_define_cmethod(vm, integer_class.clone(), "-", Box::new(mrb_integer_sub));
    mrb_define_cmethod_fast(
        vm,
        integer_class.clone(),
        "**",
        FastOp::IntPow,
        Box::new(mrb_integer_power),
    );
    mrb_define_cmethod_fast(
        vm,
        integer_class.clone(),
        "%",
        FastOp::IntMod,
        Box::new(mrb_integer_mod),
    );
    mrb_define_cmethod(vm, integer_class.clone(), "&", Box::new(mrb_integer_and));
    mrb_define_cmethod(vm, integer_class.clone(), "|", Box::new(mrb_integer_or));
    mrb_define_cmethod(vm, integer_class.clone(), "^", Box::new(mrb_integer_xor));
    mrb_define_cmethod(vm, integer_class.clone(), "~", Box::new(mrb_integer_not));
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "<<",
        Box::new(mrb_integer_lshift),
    );
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        ">>",
        Box::new(mrb_integer_rshift),
    );
    mrb_define_cmethod(vm, integer_class.clone(), "abs", Box::new(mrb_integer_abs));
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "to_i",
        Box::new(mrb_integer_to_i),
    );
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "to_f",
        Box::new(mrb_integer_to_f),
    );
    mrb_define_cmethod(vm, integer_class.clone(), "chr", Box::new(mrb_integer_chr));
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "times",
        Box::new(mrb_integer_times),
    );
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "inspect",
        Box::new(mrb_integer_inspect),
    );
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "to_s",
        Box::new(mrb_integer_inspect),
    );
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "clamp",
        Box::new(mrb_integer_clamp),
    );
}

fn mrb_integer_inspect(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        RValue::Integer(n) => Ok(Rc::new(RObject::string(n.to_string()))),
        #[cfg(feature = "bigint")]
        RValue::BigInt(b) => Ok(Rc::new(RObject::string(b.to_string()))),
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_times(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    #[cfg(feature = "bigint")]
    let this: i64 = i64::try_from(this.as_ref())
        .map_err(|_| Error::RangeError("big integer too large".to_string()))?;
    #[cfg(not(feature = "bigint"))]
    let this: i64 = this.as_ref().try_into()?;
    for i in 0..this {
        let block = args[0].clone();
        let args = vec![RObject::integer_rc(i)];
        if let Some(v) = mrb_call_block_breakable(vm, block, None, &args)? {
            return Ok(v);
        }
    }
    vm.getself()
}

// Dividing i64::MIN by -1 is the only signed division that overflows.
pub(crate) fn divide_by_minus_one(n: i64) -> Result<Rc<RObject>, Error> {
    #[cfg(feature = "bigint")]
    {
        Ok(crate::yamrb::bigint::neg_i64(n))
    }
    #[cfg(not(feature = "bigint"))]
    {
        n.checked_neg()
            .map(RObject::integer_rc)
            .ok_or_else(|| Error::RangeError("integer overflow".into()))
    }
}

fn mrb_integer_mod(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs = vm.getself()?;
    let rhs = &args[0];

    match (&lhs.value, &rhs.value) {
        // The remainder is zero even when the quotient does not fit in i64.
        (RValue::Integer(a), RValue::Integer(b)) => Ok(RObject::integer_rc(a.wrapping_rem(*b))),
        (RValue::Integer(a), RValue::Float(b)) => {
            Ok(RObject::integer_rc(a.wrapping_rem(*b as i64)))
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(a), RValue::BigInt(b)) => {
            if b.is_zero() {
                Err(Error::ZeroDivisionError)
            } else {
                Ok(crate::yamrb::bigint::result(a.as_ref() % b.as_ref()))
            }
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(a), RValue::Integer(b)) => {
            if *b == 0 {
                Err(Error::ZeroDivisionError)
            } else {
                Ok(crate::yamrb::bigint::result(a.as_ref() % BigInt::from(*b)))
            }
        }
        #[cfg(feature = "bigint")]
        (RValue::Integer(a), RValue::BigInt(b)) => {
            if b.is_zero() {
                Err(Error::ZeroDivisionError)
            } else {
                Ok(crate::yamrb::bigint::result(BigInt::from(*a) % b.as_ref()))
            }
        }
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_bitref(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;
    let index: i64 = args[0].as_ref().try_into()?;

    if index < 0 {
        return Ok(RObject::integer_rc(0));
    }

    let bit = (this >> index) & 1;
    Ok(RObject::integer_rc(bit))
}

fn mrb_integer_negative(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        RValue::Integer(n) => {
            #[cfg(feature = "bigint")]
            {
                Ok(crate::yamrb::bigint::neg_i64(*n))
            }
            #[cfg(not(feature = "bigint"))]
            {
                Ok(RObject::integer_rc(-n))
            }
        }
        #[cfg(feature = "bigint")]
        RValue::BigInt(b) => Ok(crate::yamrb::bigint::result(-b.as_ref())),
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_add(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs = vm.getself()?;
    let rhs = &args[0];

    match (&lhs.value, &rhs.value) {
        (RValue::Integer(l), RValue::Integer(r)) => {
            #[cfg(feature = "bigint")]
            {
                Ok(crate::yamrb::bigint::add_i64(*l, *r))
            }
            #[cfg(not(feature = "bigint"))]
            {
                Ok(RObject::integer_rc(l + r))
            }
        }
        (RValue::Integer(l), RValue::Float(r)) => Ok(Rc::new(RObject::float(*l as f64 + r))),
        #[cfg(feature = "bigint")]
        (RValue::BigInt(l), RValue::BigInt(r)) => {
            Ok(crate::yamrb::bigint::result(l.as_ref() + r.as_ref()))
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(l), RValue::Integer(r)) => {
            Ok(crate::yamrb::bigint::result(l.as_ref() + BigInt::from(*r)))
        }
        #[cfg(feature = "bigint")]
        (RValue::Integer(l), RValue::BigInt(r)) => {
            Ok(crate::yamrb::bigint::result(BigInt::from(*l) + r.as_ref()))
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(l), RValue::Float(r)) => {
            Ok(Rc::new(RObject::float(crate::yamrb::bigint::to_f64(l) + r)))
        }
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_sub(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs = vm.getself()?;
    let rhs = &args[0];

    match (&lhs.value, &rhs.value) {
        (RValue::Integer(l), RValue::Integer(r)) => {
            #[cfg(feature = "bigint")]
            {
                Ok(crate::yamrb::bigint::sub_i64(*l, *r))
            }
            #[cfg(not(feature = "bigint"))]
            {
                Ok(RObject::integer_rc(l - r))
            }
        }
        (RValue::Integer(l), RValue::Float(r)) => Ok(Rc::new(RObject::float(*l as f64 - r))),
        #[cfg(feature = "bigint")]
        (RValue::BigInt(l), RValue::BigInt(r)) => {
            Ok(crate::yamrb::bigint::result(l.as_ref() - r.as_ref()))
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(l), RValue::Integer(r)) => {
            Ok(crate::yamrb::bigint::result(l.as_ref() - BigInt::from(*r)))
        }
        #[cfg(feature = "bigint")]
        (RValue::Integer(l), RValue::BigInt(r)) => {
            Ok(crate::yamrb::bigint::result(BigInt::from(*l) - r.as_ref()))
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(l), RValue::Float(r)) => {
            Ok(Rc::new(RObject::float(crate::yamrb::bigint::to_f64(l) - r)))
        }
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_power(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let exponent = &args[0];

    match (&this.value, &exponent.value) {
        (RValue::Integer(base), RValue::Integer(exp)) => {
            if *exp >= 0 {
                #[cfg(feature = "bigint")]
                {
                    let exp = u32::try_from(*exp)
                        .map_err(|_| Error::RangeError("exponent too large".to_string()))?;
                    Ok(match base.checked_pow(exp) {
                        Some(n) => RObject::integer_rc(n),
                        None => crate::yamrb::bigint::result(BigInt::from(*base).pow(exp)),
                    })
                }
                #[cfg(not(feature = "bigint"))]
                {
                    Ok(RObject::integer_rc(base.pow(*exp as u32)))
                }
            } else {
                Ok(Rc::new(RObject::float((*base as f64).powf(*exp as f64))))
            }
        }
        (RValue::Integer(base), RValue::Float(exp)) => {
            Ok(Rc::new(RObject::float((*base as f64).powf(*exp))))
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(base), RValue::Integer(exp)) => {
            if *exp >= 0 {
                let exp = u32::try_from(*exp)
                    .map_err(|_| Error::RangeError("exponent too large".to_string()))?;
                Ok(crate::yamrb::bigint::result(base.as_ref().pow(exp)))
            } else {
                Ok(Rc::new(RObject::float(
                    crate::yamrb::bigint::to_f64(base).powf(*exp as f64),
                )))
            }
        }
        #[cfg(feature = "bigint")]
        (RValue::Integer(base), RValue::BigInt(exp)) => {
            let exp = exp
                .to_i64()
                .ok_or_else(|| Error::RangeError("exponent too large".to_string()))?;
            if exp >= 0 {
                let exp = u32::try_from(exp)
                    .map_err(|_| Error::RangeError("exponent too large".to_string()))?;
                Ok(match base.checked_pow(exp) {
                    Some(n) => RObject::integer_rc(n),
                    None => crate::yamrb::bigint::result(BigInt::from(*base).pow(exp)),
                })
            } else {
                Ok(Rc::new(RObject::float((*base as f64).powf(exp as f64))))
            }
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(base), RValue::BigInt(exp)) => {
            let exp = exp
                .to_i64()
                .ok_or_else(|| Error::RangeError("exponent too large".to_string()))?;
            if exp >= 0 {
                let exp = u32::try_from(exp)
                    .map_err(|_| Error::RangeError("exponent too large".to_string()))?;
                Ok(crate::yamrb::bigint::result(base.as_ref().pow(exp)))
            } else {
                Ok(Rc::new(RObject::float(
                    crate::yamrb::bigint::to_f64(base).powf(exp as f64),
                )))
            }
        }
        #[cfg(feature = "bigint")]
        (RValue::BigInt(base), RValue::Float(exp)) => Ok(Rc::new(RObject::float(
            crate::yamrb::bigint::to_f64(base).powf(*exp),
        ))),
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_and(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let rhs: i64 = args[0].as_ref().try_into()?;
    Ok(RObject::integer_rc(lhs & rhs))
}

fn mrb_integer_or(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let rhs: i64 = args[0].as_ref().try_into()?;
    Ok(RObject::integer_rc(lhs | rhs))
}

fn mrb_integer_xor(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let rhs: i64 = args[0].as_ref().try_into()?;
    Ok(RObject::integer_rc(lhs ^ rhs))
}

fn mrb_integer_not(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;
    Ok(RObject::integer_rc(!this))
}

fn mrb_integer_lshift(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let rhs: i64 = args[0].as_ref().try_into()?;

    if rhs < 0 {
        return Err(Error::ArgumentError("negative shift count".to_string()));
    }

    Ok(RObject::integer_rc(lhs << rhs))
}

fn mrb_integer_rshift(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let rhs: i64 = args[0].as_ref().try_into()?;

    if rhs < 0 {
        return Err(Error::ArgumentError("negative shift count".to_string()));
    }

    Ok(RObject::integer_rc(lhs >> rhs))
}

fn mrb_integer_abs(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        RValue::Integer(n) => {
            #[cfg(feature = "bigint")]
            {
                Ok(crate::yamrb::bigint::abs_i64(*n))
            }
            #[cfg(not(feature = "bigint"))]
            {
                Ok(RObject::integer_rc(n.abs()))
            }
        }
        #[cfg(feature = "bigint")]
        RValue::BigInt(b) => Ok(crate::yamrb::bigint::result(b.as_ref().abs())),
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_to_i(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    vm.getself()
}

fn mrb_integer_to_f(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        RValue::Integer(n) => Ok(Rc::new(RObject::float(*n as f64))),
        #[cfg(feature = "bigint")]
        RValue::BigInt(b) => Ok(Rc::new(RObject::float(crate::yamrb::bigint::to_f64(b)))),
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_chr(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;

    if !(0..=0x10FFFF).contains(&this) {
        return Err(Error::RangeError(format!("{} out of char range", this)));
    }

    let ch = char::from_u32(this as u32)
        .ok_or_else(|| Error::RangeError(format!("invalid codepoint: {}", this)))?;

    Ok(Rc::new(RObject::string(ch.to_string())))
}

fn mrb_integer_clamp(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    if args.len() < 2 {
        return Err(Error::ArgumentError(format!(
            "wrong number of arguments (given {}, expected 2)",
            args.len()
        )));
    }

    let this = vm.getself()?;
    let min_obj = args[0].clone();
    let max_obj = args[1].clone();

    #[cfg(feature = "bigint")]
    if matches!(this.value, RValue::BigInt(_))
        || matches!(min_obj.value, RValue::BigInt(_))
        || matches!(max_obj.value, RValue::BigInt(_))
    {
        use std::cmp::Ordering;
        if crate::yamrb::bigint::compare(&min_obj.value, &max_obj.value)
            .is_some_and(|o| o == Ordering::Greater)
        {
            return Err(Error::ArgumentError(
                "min argument must be smaller than max argument".to_string(),
            ));
        }
        if crate::yamrb::bigint::compare(&this.value, &min_obj.value)
            .is_some_and(|o| o == Ordering::Less)
        {
            return Ok(min_obj);
        }
        if crate::yamrb::bigint::compare(&this.value, &max_obj.value)
            .is_some_and(|o| o == Ordering::Greater)
        {
            return Ok(max_obj);
        }
        return Ok(this);
    }

    let this: i64 = this.as_ref().try_into()?;
    let min: i64 = min_obj.as_ref().try_into()?;
    let max: i64 = max_obj.as_ref().try_into()?;

    if min > max {
        return Err(Error::ArgumentError(
            "min argument must be smaller than max argument".to_string(),
        ));
    }

    let result = if this < min {
        min
    } else if this > max {
        max
    } else {
        this
    };

    Ok(RObject::integer_rc(result))
}
