use std::cmp::Ordering;
use std::rc::Rc;

use num_bigint::{BigInt, Sign};
#[cfg(all(feature = "bigint", feature = "ruby-compat"))]
use num_traits::Zero;
use num_traits::{FromPrimitive, Num, ToPrimitive};

use crate::Error;
use crate::yamrb::value::{RObject, RValue};

/// Converts a BigInt to f64, saturating at the signed infinity when the
/// magnitude overflows (never NaN, never panic).
pub(crate) fn to_f64(b: &BigInt) -> f64 {
    b.to_f64().unwrap_or_else(|| {
        if b.sign() == Sign::Minus {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        }
    })
}

/// Builds the Integer-class object for a big integer result, keeping values
/// that fit `i64` in the plain Integer representation.
pub(crate) fn result(n: BigInt) -> Rc<RObject> {
    match n.to_i64() {
        Some(i) => RObject::integer_rc(i),
        None => RObject::bigint(Rc::new(n)).to_refcount_assigned(),
    }
}

/// The operand as a BigInt when it is an Integer or BigInt.
#[cfg(all(feature = "bigint", feature = "ruby-compat"))]
pub(crate) fn as_bigint(v: &RValue) -> Option<BigInt> {
    match v {
        RValue::Integer(n) => Some(BigInt::from(*n)),
        RValue::BigInt(b) => Some(b.as_ref().clone()),
        _ => None,
    }
}

/// Floored division and modulo, matching Ruby's `divmod`/`modulo` semantics.
#[cfg(all(feature = "bigint", feature = "ruby-compat"))]
pub(crate) fn floored_div_rem(a: &BigInt, b: &BigInt) -> (BigInt, BigInt) {
    let q = a / b;
    let r = a - &q * b;
    if !r.is_zero() && (r.sign() == Sign::Minus) != (b.sign() == Sign::Minus) {
        (q - BigInt::from(1), r + b)
    } else {
        (q, r)
    }
}

pub(crate) fn add_i64(l: i64, r: i64) -> Rc<RObject> {
    match l.checked_add(r) {
        Some(n) => RObject::integer_rc(n),
        None => result(BigInt::from(l) + BigInt::from(r)),
    }
}

pub(crate) fn sub_i64(l: i64, r: i64) -> Rc<RObject> {
    match l.checked_sub(r) {
        Some(n) => RObject::integer_rc(n),
        None => result(BigInt::from(l) - BigInt::from(r)),
    }
}

pub(crate) fn mul_i64(l: i64, r: i64) -> Rc<RObject> {
    match l.checked_mul(r) {
        Some(n) => RObject::integer_rc(n),
        None => result(BigInt::from(l) * BigInt::from(r)),
    }
}

pub(crate) fn neg_i64(n: i64) -> Rc<RObject> {
    match n.checked_neg() {
        Some(v) => RObject::integer_rc(v),
        None => result(-BigInt::from(n)),
    }
}

pub(crate) fn abs_i64(n: i64) -> Rc<RObject> {
    match n.checked_abs() {
        Some(v) => RObject::integer_rc(v),
        None => result(-BigInt::from(n)),
    }
}

// Compare the float's integer part exactly, then break ties with its fraction.
// Converting the integer to f64 would lose low bits or overflow to infinity.
pub(crate) fn compare_float(n: &BigInt, f: f64) -> Option<Ordering> {
    if !f.is_finite() {
        // Every integer is finite. NaN remains unordered.
        return 0.0_f64.partial_cmp(&f);
    }
    match n.cmp(&BigInt::from_f64(f)?) {
        Ordering::Equal => 0.0_f64.partial_cmp(&f.fract()),
        ord => Some(ord),
    }
}

/// Ordering for numeric pairs. `None` for non-numeric operands or NaN floats.
pub(crate) fn compare(l: &RValue, r: &RValue) -> Option<Ordering> {
    match (l, r) {
        (RValue::Integer(a), RValue::Integer(b)) => Some(a.cmp(b)),
        (RValue::Float(a), RValue::Float(b)) => a.partial_cmp(b),
        (RValue::Integer(a), RValue::Float(b)) => (*a as f64).partial_cmp(b),
        (RValue::Float(a), RValue::Integer(b)) => a.partial_cmp(&(*b as f64)),
        (RValue::BigInt(a), RValue::BigInt(b)) => Some(a.as_ref().cmp(b.as_ref())),
        (RValue::BigInt(a), RValue::Integer(b)) => Some(a.as_ref().cmp(&BigInt::from(*b))),
        (RValue::Integer(a), RValue::BigInt(b)) => Some(BigInt::from(*a).cmp(b.as_ref())),
        (RValue::BigInt(a), RValue::Float(b)) => compare_float(a, *b),
        (RValue::Float(a), RValue::BigInt(b)) => compare_float(b, *a).map(Ordering::reverse),
        _ => None,
    }
}

/// Decodes an IREP_TT_BIGINT payload: `[base:i8][digits]`. A negative base
/// marks a negative number; digits are unsigned in the literal's radix.
pub(crate) fn parse_pool(bytes: &[u8]) -> Result<BigInt, Error> {
    let (base, digits) = bytes
        .split_first()
        .ok_or_else(|| Error::Internal("truncated big integer literal".to_string()))?;
    let base = *base as i8;
    let radix = base.unsigned_abs() as u32;
    if !(2..=36).contains(&radix) {
        return Err(Error::Internal(format!(
            "invalid big integer radix: {}",
            radix
        )));
    }
    let digits = std::str::from_utf8(digits)
        .map_err(|_| Error::Internal("invalid big integer digits".to_string()))?;
    let mut n = BigInt::from_str_radix(digits, radix)
        .map_err(|_| Error::Internal("invalid big integer literal".to_string()))?;
    if base < 0 {
        n = -n;
    }
    Ok(n)
}
