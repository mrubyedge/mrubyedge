use std::rc::Rc;

use num_bigint::BigInt;
use num_traits::Num;

use crate::Error;
use crate::yamrb::value::RObject;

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
