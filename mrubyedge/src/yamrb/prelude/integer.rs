use super::numeric;
use super::numeric::arg;
use super::numeric::as_integer;
use super::numeric::checked_integer;
use std::rc::Rc;

use crate::Error;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_define_cmethod_fast};

use crate::yamrb::value::{FastOp, RValue};
use crate::yamrb::{helpers::mrb_call_block_breakable, value::RObject, vm::VM};

pub(crate) fn initialize_integer(vm: &mut VM) {
    let integer_class =
        vm.define_standard_class_with_superclass("Integer", vm.get_class_by_name("Numeric"));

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
    numeric::define_operators(vm, &integer_class);
    for name in ["round", "ceil", "floor", "truncate"] {
        mrb_define_cmethod(
            vm,
            integer_class.clone(),
            name,
            Box::new(move |vm, args| round_integer(vm, args, name)),
        );
    }
    crate::yamrb::helpers::mrb_define_class_cmethod(
        vm,
        integer_class.clone(),
        "__ensure",
        Box::new(|_, args| Ok(RObject::integer_rc(as_integer(arg(args)?)?))),
    );
    for name in ["next", "succ"] {
        mrb_define_cmethod(
            vm,
            integer_class.clone(),
            name,
            Box::new(|vm, _| {
                let n: i64 = vm.getself()?.as_ref().try_into()?;
                checked_integer(n.checked_add(1))
            }),
        );
    }
    mrb_define_cmethod(vm, integer_class.clone(), "+@", Box::new(mrb_integer_to_i));
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "quo",
        Box::new(|vm, args| {
            Ok(numeric::float_value(
                numeric::as_float(&*vm.getself()?)? / numeric::as_float(arg(args)?)?,
            ))
        }),
    );
    mrb_define_cmethod(
        vm,
        integer_class.clone(),
        "divmod",
        Box::new(|vm, args| {
            let this = vm.getself()?;
            let other = arg(args)?;
            if matches!(other.value, RValue::Float(_)) {
                return super::float::divmod(&this, other);
            }
            let lhs = as_integer(&this)?;
            let rhs = as_integer(other)?;
            let rem = numeric::integer_mod(lhs, rhs)?;
            let div = numeric::NumericOp::Div.apply(&this, other)?;
            Ok(RObject::array(vec![div, RObject::integer_rc(rem)]).to_refcount_assigned())
        }),
    );
}

fn mrb_integer_inspect(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let value: i64 = vm.getself()?.as_ref().try_into()?;
    let base = match args {
        [] => 10,
        [base] => as_integer(base)?,
        _ => return Err(Error::ArgumentError("expected 0..1 arguments".into())),
    };
    if !(2..=36).contains(&base) {
        return Err(Error::ArgumentError("invalid radix".into()));
    }
    let mut n = value.unsigned_abs();
    let mut digits = Vec::new();
    loop {
        digits.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % base as u64) as usize]);
        n /= base as u64;
        if n == 0 {
            break;
        }
    }
    if value < 0 {
        digits.push(b'-');
    }
    digits.reverse();
    Ok(RObject::string_from_bytes(digits, true).to_refcount_assigned())
}

fn mrb_integer_times(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let block = vm
        .native_block
        .clone()
        .ok_or_else(|| Error::TaggedError("LocalJumpError".into(), "no block given".into()))?;
    for i in 0..this {
        if let Some(v) =
            mrb_call_block_breakable(vm, block.clone(), None, &[RObject::integer_rc(i)])?
        {
            return Ok(v);
        }
    }
    vm.getself()
}

fn mrb_integer_mod(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let rhs = arg(args)?;
    match rhs.value {
        RValue::Float(f) => Ok(numeric::float_value(numeric::float_mod(lhs as f64, f)?)),
        RValue::Integer(i) => Ok(RObject::integer_rc(numeric::integer_mod(lhs, i)?)),
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_bitref(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;
    let index = as_integer(arg(args)?)?;

    if index < 0 {
        return Ok(RObject::integer_rc(0));
    }

    let bit = (this >> index.min(63)) & 1;
    Ok(RObject::integer_rc(bit))
}

fn mrb_integer_negative(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;
    checked_integer(this.checked_neg())
}

fn mrb_integer_power(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let base: i64 = vm.getself()?.as_ref().try_into()?;
    let exponent_obj = arg(args)?;

    match &exponent_obj.value {
        RValue::Integer(exp) => numeric::integer_pow(base, *exp),
        RValue::Float(exp) => {
            // Float exponent - return float
            let result = (base as f64).powf(*exp);
            Ok(numeric::float_value(result))
        }
        _ => Err(Error::TypeMismatch),
    }
}

fn mrb_integer_and(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let RValue::Integer(rhs) = arg(args)?.value else {
        return Err(Error::TypeMismatch);
    };
    Ok(RObject::integer_rc(lhs & rhs))
}

fn mrb_integer_or(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let RValue::Integer(rhs) = arg(args)?.value else {
        return Err(Error::TypeMismatch);
    };
    Ok(RObject::integer_rc(lhs | rhs))
}

fn mrb_integer_xor(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let lhs: i64 = vm.getself()?.as_ref().try_into()?;
    let RValue::Integer(rhs) = arg(args)?.value else {
        return Err(Error::TypeMismatch);
    };
    Ok(RObject::integer_rc(lhs ^ rhs))
}

fn mrb_integer_not(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;
    Ok(RObject::integer_rc(!this))
}

fn mrb_integer_lshift(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    shift(vm, args, true)
}

fn mrb_integer_rshift(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    shift(vm, args, false)
}

fn mrb_integer_abs(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;
    checked_integer(this.checked_abs())
}

fn mrb_integer_to_i(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    vm.getself()
}

fn mrb_integer_to_f(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: i64 = vm.getself()?.as_ref().try_into()?;
    Ok(numeric::float_value(this as f64))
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

    let this: i64 = vm.getself()?.as_ref().try_into()?;
    let min: i64 = args[0].as_ref().try_into()?;
    let max: i64 = args[1].as_ref().try_into()?;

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

fn round_integer(vm: &mut VM, args: &[Rc<RObject>], mode: &str) -> Result<Rc<RObject>, Error> {
    let value = vm.getself()?;
    let precision = match args {
        [] => 0,
        [digits] => as_integer(digits)?,
        _ => return Err(Error::ArgumentError("expected 0..1 arguments".into())),
    };
    if precision >= 0 {
        return Ok(value);
    }
    let n = i128::from(as_integer(&value)?);
    // A scale larger than 10^20 exceeds twice the magnitude of every i64.
    let scale = 10_i128.pow(precision.unsigned_abs().min(20) as u32);
    let r = n % scale;
    let q = n / scale;
    let q = match mode {
        "ceil" if r > 0 => q + 1,
        "floor" if r < 0 => q - 1,
        "round" if r.abs() * 2 >= scale => q + r.signum(),
        _ => q,
    };
    checked_integer(i64::try_from(q * scale).ok())
}

fn shift(vm: &mut VM, args: &[Rc<RObject>], left: bool) -> Result<Rc<RObject>, Error> {
    let n: i64 = vm.getself()?.as_ref().try_into()?;
    let distance = as_integer(arg(args)?)?;
    let bits = distance.unsigned_abs();
    if left == (distance >= 0) {
        if n == 0 {
            return Ok(RObject::integer_rc(0));
        }
        if bits >= 64 {
            return Err(Error::RangeError("integer overflow".into()));
        }
        checked_integer(i64::try_from(i128::from(n) << bits).ok())
    } else {
        Ok(RObject::integer_rc(n >> bits.min(63)))
    }
}
