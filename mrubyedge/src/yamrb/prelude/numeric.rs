use std::cmp::Ordering;
use std::rc::Rc;

use crate::Error;
use crate::yamrb::{
    helpers::{mrb_call_block_breakable, mrb_define_cmethod, mrb_define_cmethod_fast},
    value::{FastOp, RClass, RObject, RValue},
    vm::VM,
};

type Value = Rc<RObject>;
type ResultValue = Result<Value, Error>;

pub(crate) fn arg(args: &[Value]) -> Result<&RObject, Error> {
    match args {
        [value] => Ok(value),
        _ => Err(Error::ArgumentError(format!(
            "wrong number of arguments (given {}, expected 1)",
            args.len()
        ))),
    }
}

pub(crate) fn checked_integer(value: Option<i64>) -> ResultValue {
    value
        .map(|i| RObject::integer_rc(i).with_assigned_object_id())
        .ok_or_else(|| Error::RangeError("integer overflow".into()))
}

pub(crate) fn as_float(value: &RObject) -> Result<f64, Error> {
    match value.value {
        RValue::Integer(i) => Ok(i as f64),
        RValue::Float(f) => Ok(f),
        _ => Err(Error::TypeMismatch),
    }
}

pub(crate) fn as_integer(value: &RObject) -> Result<i64, Error> {
    match value.value {
        RValue::Integer(i) => Ok(i),
        RValue::Float(f) if f >= i64::MIN as f64 && f < -(i64::MIN as f64) => Ok(f as i64),
        RValue::Float(_) => Err(Error::RangeError("float out of integer range".into())),
        _ => Err(Error::TypeMismatch),
    }
}

pub(crate) fn float_value(f: f64) -> Value {
    RObject::float(f).to_refcount_assigned()
}

fn compare_integer_float(i: i64, f: f64) -> Option<Ordering> {
    if f.is_nan() {
        return None;
    }
    if f >= -(i64::MIN as f64) {
        return Some(Ordering::Less);
    }
    if f < i64::MIN as f64 {
        return Some(Ordering::Greater);
    }
    // Conversion to Integer is exact for the integer part. Converting the
    // Integer to Float here would round away differences above 2**53.
    Some(
        i.cmp(&(f as i64))
            .then_with(|| 0.0_f64.partial_cmp(&f.fract()).unwrap()),
    )
}

pub(crate) fn compare(a: &RValue, b: &RValue) -> Option<Ordering> {
    match (a, b) {
        (RValue::Integer(i), RValue::Integer(j)) => Some(i.cmp(j)),
        (RValue::Float(x), RValue::Float(y)) => x.partial_cmp(y),
        (RValue::Integer(i), RValue::Float(f)) => compare_integer_float(*i, *f),
        (RValue::Float(f), RValue::Integer(i)) => {
            compare_integer_float(*i, *f).map(Ordering::reverse)
        }
        _ => None,
    }
}

pub(crate) fn spaceship(a: &RValue, b: &RValue) -> Value {
    compare(a, b).map_or_else(RObject::nil_rc, |ord| RObject::integer_rc(ord as i64))
}
