use std::cmp::Ordering;
use std::rc::Rc;

use num_bigint::{BigInt, Sign};
use num_traits::{Num, ToPrimitive};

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

/// Builds an Integer-class object that carries a big integer.
pub(crate) fn result(n: BigInt) -> Rc<RObject> {
    RObject::bigint(Rc::new(n)).to_refcount_assigned()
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

/// Ordering for numeric pairs that involve a big integer. `None` for
/// non-numeric operands or NaN floats.
pub(crate) fn compare(l: &RValue, r: &RValue) -> Option<Ordering> {
    match (l, r) {
        (RValue::BigInt(a), RValue::BigInt(b)) => Some(a.as_ref().cmp(b.as_ref())),
        (RValue::BigInt(a), RValue::Integer(b)) => Some(a.as_ref().cmp(&BigInt::from(*b))),
        (RValue::Integer(a), RValue::BigInt(b)) => Some(BigInt::from(*a).cmp(b.as_ref())),
        (RValue::BigInt(a), RValue::Float(b)) => to_f64(a).partial_cmp(b),
        (RValue::Float(a), RValue::BigInt(b)) => a.partial_cmp(&to_f64(b)),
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
