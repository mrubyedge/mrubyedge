// Integer and Float methods missing from the mrubyedge prelude.

use std::rc::Rc;

#[cfg(feature = "bigint")]
use num_bigint::BigInt;
#[cfg(feature = "bigint")]
use num_traits::{ToPrimitive, Zero};

use crate::Error;
use crate::compat::util::{arg_f64, arg_i64, class_rc, native};
use crate::yamrb::helpers::mrb_define_cmethod;
use crate::yamrb::value::{RClass, RObject, RValue};
use crate::yamrb::vm::VM;

use super::{BlockResult, block_of, call_block_catch_break, need_block, pos_args};

type CMethod = fn(&mut VM, &[Rc<RObject>]) -> Result<Rc<RObject>, Error>;

fn int_of(vm: &mut VM) -> Result<i64, Error> {
    match &vm.getself()?.value {
        RValue::Integer(n) => Ok(*n),
        #[cfg(feature = "bigint")]
        RValue::BigInt(b) => b
            .to_i64()
            .ok_or_else(|| Error::RangeError("big integer too large".into())),
        _ => Err(Error::RuntimeError("receiver is not an Integer".into())),
    }
}

#[cfg(feature = "bigint")]
fn int_big_of(obj: &Rc<RObject>) -> Option<BigInt> {
    crate::yamrb::bigint::as_bigint(&obj.value)
}

fn float_of(vm: &mut VM) -> Result<f64, Error> {
    f64::try_from(vm.getself()?.as_ref())
        .map_err(|_| Error::RuntimeError("receiver is not a number".into()))
}

fn is_float_receiver(vm: &mut VM) -> Result<bool, Error> {
    Ok(matches!(vm.getself()?.value, RValue::Float(_)))
}

/// Walks a sequence, stopping early with the break value when the block breaks.
fn walk(
    vm: &mut VM,
    block: &Rc<RObject>,
    items: impl Iterator<Item = i64>,
) -> Result<Option<Rc<RObject>>, Error> {
    for i in items {
        let arg = RObject::integer_rc(i);
        if let BlockResult::Broke(v) = call_block_catch_break(vm, block, &[arg])? {
            return Ok(Some(v));
        }
    }
    Ok(None)
}

// Integer#upto(n) { |i| }: inclusive ascending walk.
fn cm_integer_upto(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = need_block(args)?;
    let start = int_of(vm)?;
    let limit = arg_i64(pos_args(args), 0)?;
    if let Some(v) = walk(vm, &block, start..=limit)? {
        return Ok(v);
    }
    vm.getself()
}

// Integer#downto(n) { |i| }: inclusive descending walk.
fn cm_integer_downto(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = need_block(args)?;
    let start = int_of(vm)?;
    let limit = arg_i64(pos_args(args), 0)?;
    // Reverse range avoids underflowing at i64::MIN.
    if let Some(v) = walk(vm, &block, (limit..=start).rev())? {
        return Ok(v);
    }
    vm.getself()
}

// Numeric#step(limit, step = 1): arithmetic walk in either direction.
fn cm_numeric_step(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = need_block(args)?;
    let positional = pos_args(args);
    let limit = arg_f64(positional, 0)?;
    let step = if positional.len() > 1 {
        arg_f64(positional, 1)?
    } else {
        1.0
    };
    if step == 0.0 {
        return Err(Error::ArgumentError("step cannot be zero".into()));
    }
    let float_receiver = is_float_receiver(vm)?;
    let mut cur = float_of(vm)?;
    while (step > 0.0 && cur <= limit) || (step < 0.0 && cur >= limit) {
        let arg = if float_receiver {
            Rc::new(RObject::float(cur))
        } else if cur.fract() == 0.0 && cur.abs() < i64::MAX as f64 {
            RObject::integer_rc(cur as i64)
        } else {
            Rc::new(RObject::float(cur))
        };
        if let BlockResult::Broke(v) = call_block_catch_break(vm, &block, &[arg])? {
            return Ok(v);
        }
        cur += step;
    }
    vm.getself()
}

// Integer#even? / #odd?.
fn cm_integer_even(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    #[cfg(feature = "bigint")]
    if let RValue::BigInt(b) = &vm.getself()?.value {
        return Ok(RObject::boolean_rc(
            (b.as_ref() % BigInt::from(2)).is_zero(),
        ));
    }
    Ok(RObject::boolean_rc(int_of(vm)? % 2 == 0))
}

fn cm_integer_odd(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    #[cfg(feature = "bigint")]
    if let RValue::BigInt(b) = &vm.getself()?.value {
        return Ok(RObject::boolean_rc(
            !(b.as_ref() % BigInt::from(2)).is_zero(),
        ));
    }
    Ok(RObject::boolean_rc(int_of(vm)? % 2 != 0))
}

fn cm_integer_zero(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    sign_predicates(vm, 0)
}

fn cm_integer_positive(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    sign_predicates(vm, 1)
}

fn cm_integer_negative(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    sign_predicates(vm, 2)
}

// Numeric sign predicates shared by Integer and Float receivers.
fn sign_predicates(vm: &mut VM, want: u8) -> Result<Rc<RObject>, Error> {
    let v = float_of(vm)?;
    let hit = match want {
        0 => v == 0.0,
        1 => v > 0.0,
        _ => v < 0.0,
    };
    Ok(RObject::boolean_rc(hit))
}

// Integer#succ / #pred.
#[cfg(feature = "bigint")]
fn cm_integer_succ(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let n = int_big_of(&this)
        .ok_or_else(|| Error::RuntimeError("receiver is not an Integer".into()))?;
    Ok(crate::yamrb::bigint::result(n + BigInt::from(1)))
}

#[cfg(not(feature = "bigint"))]
fn cm_integer_succ(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    int_of(vm)?
        .checked_add(1)
        .map(RObject::integer_rc)
        .ok_or_else(|| Error::RangeError("integer overflow".into()))
}

#[cfg(feature = "bigint")]
fn cm_integer_pred(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let n = int_big_of(&this)
        .ok_or_else(|| Error::RuntimeError("receiver is not an Integer".into()))?;
    Ok(crate::yamrb::bigint::result(n - BigInt::from(1)))
}

#[cfg(not(feature = "bigint"))]
fn cm_integer_pred(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    int_of(vm)?
        .checked_sub(1)
        .map(RObject::integer_rc)
        .ok_or_else(|| Error::RangeError("integer overflow".into()))
}

/// Ruby's floored modulo: the result carries the divisor's sign.
fn mod_i64(a: i64, b: i64) -> i64 {
    let r = a % b;
    if r != 0 && (r < 0) != (b < 0) {
        r + b
    } else {
        r
    }
}

fn mod_f64(a: f64, b: f64) -> f64 {
    let r = a % b;
    if r != 0.0 && (r < 0.0) != (b < 0.0) {
        r + b
    } else {
        r
    }
}

// Integer#divmod(n): [quotient, modulus] following Ruby's floored division.
fn cm_integer_divmod(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    #[cfg(feature = "bigint")]
    {
        let this = vm.getself()?;
        let positional = pos_args(args);
        let other = positional
            .first()
            .ok_or_else(|| Error::ArgumentError("missing argument at arg 0".into()))?;
        if matches!(this.value, RValue::BigInt(_)) || matches!(other.value, RValue::BigInt(_)) {
            let a = int_big_of(&this)
                .ok_or_else(|| Error::RuntimeError("receiver is not an Integer".into()))?;
            let b = int_big_of(other).ok_or(Error::TypeMismatch)?;
            if b.is_zero() {
                return Err(Error::ZeroDivisionError);
            }
            let (q, r) = crate::yamrb::bigint::floored_div_rem(&a, &b);
            return Ok(RObject::array(vec![
                crate::yamrb::bigint::result(q),
                crate::yamrb::bigint::result(r),
            ])
            .to_refcount_assigned());
        }
    }

    let a = int_of(vm)?;
    let b = arg_i64(pos_args(args), 0)?;
    if b == 0 {
        return Err(Error::ZeroDivisionError);
    }
    // i64::MIN / -1 overflows; the true quotient has no i64 representation.
    let (q, r) = if b == -1 {
        (
            a.checked_neg()
                .ok_or_else(|| Error::RangeError("integer overflow".into()))?,
            0,
        )
    } else {
        // The floored quotient fits in i64 for every other divisor; compute the
        // intermediate in i128 so `a - r` cannot overflow.
        let r = mod_i64(a, b);
        let q = ((a as i128 - r as i128) / b as i128) as i64;
        (q, r)
    };
    Ok(RObject::array(vec![RObject::integer_rc(q), RObject::integer_rc(r)]).to_refcount_assigned())
}

// Integer#modulo(n): Ruby's floored modulo, result carries the divisor's
// sign.
fn cm_integer_mod(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    #[cfg(feature = "bigint")]
    {
        let this = vm.getself()?;
        let positional = pos_args(args);
        let first = positional
            .first()
            .ok_or_else(|| Error::ArgumentError("missing argument at arg 0".into()))?;
        if matches!(this.value, RValue::BigInt(_)) || matches!(first.value, RValue::BigInt(_)) {
            if let RValue::Float(b) = &first.value {
                if *b == 0.0 {
                    return Err(Error::ZeroDivisionError);
                }
                let a: f64 = this.as_ref().try_into()?;
                return Ok(Rc::new(RObject::float(mod_f64(a, *b))));
            }
            let a = int_big_of(&this)
                .ok_or_else(|| Error::RuntimeError("receiver is not an Integer".into()))?;
            let b = int_big_of(first).ok_or(Error::TypeMismatch)?;
            if b.is_zero() {
                return Err(Error::ZeroDivisionError);
            }
            let (_, r) = crate::yamrb::bigint::floored_div_rem(&a, &b);
            return Ok(crate::yamrb::bigint::result(r));
        }
    }

    let a = int_of(vm)?;
    let first = pos_args(args)
        .first()
        .ok_or_else(|| Error::ArgumentError("missing argument at arg 0".into()))?;
    match &first.value {
        RValue::Float(b) => {
            if *b == 0.0 {
                return Err(Error::ZeroDivisionError);
            }
            Ok(Rc::new(RObject::float(mod_f64(a as f64, *b))))
        }
        _ => {
            let b = arg_i64(pos_args(args), 0)?;
            if b == 0 {
                return Err(Error::ZeroDivisionError);
            }
            // i64::MIN % -1 overflows; the result is 0.
            if b == -1 {
                return Ok(RObject::integer_rc(0));
            }
            Ok(RObject::integer_rc(mod_i64(a, b)))
        }
    }
}

// Float#% / #modulo(n): floored modulo, matching Integer#modulo.
fn cm_float_mod(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let a = float_of(vm)?;
    let b = arg_f64(pos_args(args), 0)?;
    if b == 0.0 {
        return Err(Error::ZeroDivisionError);
    }
    Ok(Rc::new(RObject::float(mod_f64(a, b))))
}

// Float#divmod(n): [floored quotient, modulo] as floats.
fn cm_float_divmod(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let a = float_of(vm)?;
    let b = arg_f64(pos_args(args), 0)?;
    if b == 0.0 {
        return Err(Error::ZeroDivisionError);
    }
    let q = (a / b).floor();
    Ok(RObject::array(vec![
        Rc::new(RObject::float(q)),
        Rc::new(RObject::float(a - b * q)),
    ])
    .to_refcount_assigned())
}

// Float#remainder(n): truncated remainder, carries the dividend's sign.
fn cm_float_remainder(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let a = float_of(vm)?;
    let b = arg_f64(pos_args(args), 0)?;
    if b == 0.0 {
        return Err(Error::ZeroDivisionError);
    }
    Ok(Rc::new(RObject::float(a % b)))
}

// Integer#fdiv(n).
fn cm_integer_fdiv(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let a = float_of(vm)?;
    Ok(Rc::new(RObject::float(a / arg_f64(pos_args(args), 0)?)))
}

// Integer#div(n): floored integer quotient.
fn cm_integer_div(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    #[cfg(feature = "bigint")]
    {
        let this = vm.getself()?;
        let positional = pos_args(args);
        let other = positional
            .first()
            .ok_or_else(|| Error::ArgumentError("missing argument at arg 0".into()))?;
        if matches!(this.value, RValue::BigInt(_)) || matches!(other.value, RValue::BigInt(_)) {
            let a = int_big_of(&this)
                .ok_or_else(|| Error::RuntimeError("receiver is not an Integer".into()))?;
            let b = int_big_of(other).ok_or(Error::TypeMismatch)?;
            if b.is_zero() {
                return Err(Error::ZeroDivisionError);
            }
            let (q, _) = crate::yamrb::bigint::floored_div_rem(&a, &b);
            return Ok(crate::yamrb::bigint::result(q));
        }
    }

    let b = arg_i64(pos_args(args), 0)?;
    if b == 0 {
        return Err(Error::ZeroDivisionError);
    }
    Ok(RObject::integer_rc(int_of(vm)?.div_euclid(b)))
}

// Integer#pow(e, mod = nil): modular exponentiation when mod is given.
#[cfg(feature = "bigint")]
fn cm_integer_pow(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let base = int_big_of(&this)
        .ok_or_else(|| Error::RuntimeError("receiver is not an Integer".into()))?;
    let positional = pos_args(args);
    let exp_obj = positional
        .first()
        .ok_or_else(|| Error::ArgumentError("missing argument at arg 0".into()))?;
    let exp = int_big_of(exp_obj).ok_or(Error::TypeMismatch)?;
    if exp < BigInt::from(0) {
        return Err(Error::ArgumentError("negative exponent".into()));
    }
    let exp = exp
        .to_u32()
        .ok_or_else(|| Error::RangeError("exponent too large".into()))?;

    if positional.len() > 1 {
        let modulus = int_big_of(&positional[1]).ok_or(Error::TypeMismatch)?;
        if modulus.is_zero() {
            return Err(Error::ZeroDivisionError);
        }
        let mut result = BigInt::from(1);
        let mut b = base % &modulus;
        let mut e = exp;
        while e > 0 {
            if e % 2 == 1 {
                result = result * &b % &modulus;
            }
            b = &b * &b % &modulus;
            e /= 2;
        }
        return Ok(crate::yamrb::bigint::result(result));
    }

    Ok(crate::yamrb::bigint::result(base.pow(exp)))
}

#[cfg(not(feature = "bigint"))]
fn cm_integer_pow(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let base = int_of(vm)?;
    let positional = pos_args(args);
    let e = arg_i64(positional, 0)?;
    if e < 0 {
        return Err(Error::ArgumentError("negative exponent".into()));
    }
    if positional.len() > 1 {
        let m = arg_i64(positional, 1)?;
        if m == 0 {
            return Err(Error::ZeroDivisionError);
        }
        let mut result: i128 = 1;
        let mut b: i128 = base as i128;
        let mut exp = e;
        let modulus = m as i128;
        while exp > 0 {
            if exp % 2 == 1 {
                result = result * b % modulus;
            }
            b = b * b % modulus;
            exp /= 2;
        }
        return Ok(RObject::integer_rc(result as i64));
    }
    let mut acc: i64 = 1;
    for _ in 0..e {
        acc = acc.saturating_mul(base);
    }
    Ok(RObject::integer_rc(acc))
}

// Integer#digits(base = 10): least significant digit first.
fn cm_integer_digits(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let n = int_of(vm)?;
    if n < 0 {
        return Err(Error::ArgumentError("negative number".into()));
    }
    let base = if args.is_empty() || block_of(args).is_some() {
        10
    } else {
        arg_i64(args, 0)?
    };
    if base <= 1 {
        return Err(Error::ArgumentError("invalid radix".into()));
    }
    let mut out = Vec::new();
    let mut cur = n;
    loop {
        out.push(RObject::integer_rc(cur % base));
        cur /= base;
        if cur == 0 {
            break;
        }
    }
    Ok(RObject::array(out).to_refcount_assigned())
}

// Greatest common divisor over magnitudes (i64::MIN.abs() would overflow).
fn gcd_mag(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn cm_integer_gcd(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let g = gcd_mag(
        int_of(vm)?.unsigned_abs(),
        arg_i64(pos_args(args), 0)?.unsigned_abs(),
    );
    if g > i64::MAX as u64 {
        return Err(Error::RangeError("gcd overflow".into()));
    }
    Ok(RObject::integer_rc(g as i64))
}

fn cm_integer_lcm(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let a = int_of(vm)?.unsigned_abs();
    let b = arg_i64(pos_args(args), 0)?.unsigned_abs();
    let g = gcd_mag(a, b);
    if g == 0 {
        return Ok(RObject::integer_rc(0));
    }
    let l = (a / g) as i128 * b as i128;
    if l > i64::MAX as i128 {
        return Err(Error::RangeError("lcm overflow".into()));
    }
    Ok(RObject::integer_rc(l as i64))
}

// Integer#bit_length.
fn cm_integer_bit_length(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let n = int_of(vm)?;
    let magnitude = if n < 0 { -(n + 1) } else { n };
    let bits = if magnitude == 0 {
        0
    } else {
        64 - (magnitude as u64).leading_zeros() as i64
    };
    Ok(RObject::integer_rc(bits))
}

// Numeric#coerce(other): both sides as floats.
fn cm_numeric_coerce(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let other = arg_f64(pos_args(args), 0)?;
    let me = float_of(vm)?;
    Ok(RObject::array(vec![
        Rc::new(RObject::float(other)),
        Rc::new(RObject::float(me)),
    ])
    .to_refcount_assigned())
}

/// Shared rounding family for Float receivers with an optional digit count.
/// Positive digits return a Float; zero/negative digits return an Integer,
/// matching Ruby (e.g. `15.5.round(-1) == 20`).
fn float_round_mode(vm: &mut VM, args: &[Rc<RObject>], mode: u8) -> Result<Rc<RObject>, Error> {
    let v = float_of(vm)?;
    let digits = if args.is_empty() || block_of(args).is_some() {
        0
    } else {
        arg_i64(args, 0)?
    };
    // Clamp to the f64 powi range; magnitudes beyond it saturate to inf/0.
    let digits = digits.clamp(-308, 308) as i32;
    let round = |scaled: f64| -> f64 {
        match mode {
            0 => {
                // Ruby rounds half away from zero.
                if scaled >= 0.0 {
                    scaled.floor() + if scaled.fract() >= 0.5 { 1.0 } else { 0.0 }
                } else {
                    scaled.ceil() - if (-scaled).fract() >= 0.5 { 1.0 } else { 0.0 }
                }
            }
            1 => scaled.floor(),
            2 => scaled.ceil(),
            _ => scaled.trunc(),
        }
    };
    if digits <= 0 {
        let factor = 10f64.powi(-digits);
        let shifted = round(v / factor);
        Ok(RObject::integer_rc((shifted * factor) as i64))
    } else {
        let factor = 10f64.powi(digits);
        let shifted = round(v * factor);
        Ok(Rc::new(RObject::float(shifted / factor)))
    }
}

fn cm_float_round(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    float_round_mode(vm, args, 0)
}

fn cm_float_floor(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    float_round_mode(vm, args, 1)
}

fn cm_float_ceil(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    float_round_mode(vm, args, 2)
}

fn cm_float_truncate(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    float_round_mode(vm, args, 3)
}

// Integer#round(n = 0): n <= 0 keeps integers; n > 0 returns self unchanged.
fn cm_integer_round(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let digits = if args.is_empty() || block_of(args).is_some() {
        0
    } else {
        arg_i64(args, 0)?
    };
    Ok(match digits {
        d if d < 0 => RObject::integer_rc(
            (int_of(vm)? as f64 / 10f64.powi(-d as i32)).round() as i64
                * 10f64.powi(-d as i32) as i64,
        ),
        _ => this,
    })
}

fn register_on(vm: &mut VM, class: &Rc<RClass>, defs: &[(&str, CMethod)]) {
    for (name, func) in defs {
        native!(mrb_define_cmethod, vm, class, name, *func);
    }
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    let integer = class_rc(vm, "Integer")?;
    register_on(
        vm,
        &integer,
        &[
            ("upto", cm_integer_upto),
            ("downto", cm_integer_downto),
            ("step", cm_numeric_step),
            ("even?", cm_integer_even),
            ("odd?", cm_integer_odd),
            ("zero?", cm_integer_zero),
            ("positive?", cm_integer_positive),
            ("negative?", cm_integer_negative),
            ("succ", cm_integer_succ),
            ("pred", cm_integer_pred),
            ("divmod", cm_integer_divmod),
            ("modulo", cm_integer_mod),
            ("fdiv", cm_integer_fdiv),
            ("div", cm_integer_div),
            ("pow", cm_integer_pow),
            ("digits", cm_integer_digits),
            ("gcd", cm_integer_gcd),
            ("lcm", cm_integer_lcm),
            ("bit_length", cm_integer_bit_length),
            ("coerce", cm_numeric_coerce),
            ("round", cm_integer_round),
        ],
    );

    let float = class_rc(vm, "Float")?;
    register_on(
        vm,
        &float,
        &[
            ("step", cm_numeric_step),
            ("coerce", cm_numeric_coerce),
            ("zero?", cm_integer_zero),
            ("positive?", cm_integer_positive),
            ("negative?", cm_integer_negative),
            ("%", cm_float_mod),
            ("modulo", cm_float_mod),
            ("divmod", cm_float_divmod),
            ("remainder", cm_float_remainder),
            ("round", cm_float_round),
            ("floor", cm_float_floor),
            ("ceil", cm_float_ceil),
            ("truncate", cm_float_truncate),
        ],
    );
    Ok(())
}
