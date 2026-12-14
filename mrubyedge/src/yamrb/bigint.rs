use std::rc::Rc;

use num_bigint::{BigInt, Sign};
use num_traits::{Num, ToPrimitive};

use crate::Error;
use crate::yamrb::value::RObject;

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
