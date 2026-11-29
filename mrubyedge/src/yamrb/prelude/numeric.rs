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

pub(crate) fn initialize_numeric(vm: &mut VM) {
    let comparable = vm.define_module("Comparable", None);
    let numeric = vm.define_standard_class("Numeric");
    super::module::mrb_include_module(&numeric, comparable).unwrap();
    mrb_define_cmethod(vm, numeric, "step", Box::new(step));
}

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

pub(crate) fn integer_mod(a: i64, b: i64) -> Result<i64, Error> {
    if b == 0 {
        return Err(Error::ZeroDivisionError);
    }
    let r = a.wrapping_rem(b);
    Ok(if r != 0 && (r < 0) != (b < 0) {
        r + b
    } else {
        r
    })
}

pub(crate) fn integer_pow(base: i64, exponent: i64) -> ResultValue {
    if exponent < 0 {
        return Ok(float_value((base as f64).powf(exponent as f64)));
    }
    if exponent > u32::MAX as i64 {
        let value = match base {
            0 => Some(0),
            1 => Some(1),
            -1 => Some(if exponent % 2 == 0 { 1 } else { -1 }),
            _ => None,
        };
        return checked_integer(value);
    }
    checked_integer(base.checked_pow(exponent as u32))
}

pub(crate) fn float_mod(a: f64, b: f64) -> Result<f64, Error> {
    if b == 0.0 {
        return Err(Error::ZeroDivisionError);
    }
    let r = a % b;
    Ok(if r != 0.0 && r.signum() != b.signum() {
        r + b
    } else {
        r
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumericOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Lt,
    Le,
    Gt,
    Ge,
}

impl NumericOp {
    pub(crate) fn name(self) -> &'static str {
        use NumericOp::*;
        match self {
            Add => "+",
            Sub => "-",
            Mul => "*",
            Div => "/",
            Eq => "==",
            Lt => "<",
            Le => "<=",
            Gt => ">",
            Ge => ">=",
        }
    }

    pub(crate) fn apply(self, left: &RObject, right: &RObject) -> ResultValue {
        use NumericOp::*;
        if let (RValue::Integer(a), RValue::Integer(b)) = (&left.value, &right.value) {
            match self {
                Add => return checked_integer(a.checked_add(*b)),
                Sub => return checked_integer(a.checked_sub(*b)),
                Mul => return checked_integer(a.checked_mul(*b)),
                Div => {
                    if *b == 0 {
                        return Err(Error::ZeroDivisionError);
                    }
                    return checked_integer(a.checked_div(*b).map(|q| {
                        if a % b != 0 && (*a < 0) != (*b < 0) {
                            q - 1
                        } else {
                            q
                        }
                    }));
                }
                _ => {}
            }
        }
        match self {
            Eq => Ok(RObject::boolean_rc(
                compare(&left.value, &right.value) == Some(Ordering::Equal),
            )),
            Lt | Le | Gt | Ge => {
                if !matches!(right.value, RValue::Integer(_) | RValue::Float(_)) {
                    return Err(Error::ArgumentError("comparison failed".into()));
                }
                let ord = compare(&left.value, &right.value);
                let answer = match self {
                    Lt => ord.is_some_and(Ordering::is_lt),
                    Le => ord.is_some_and(Ordering::is_le),
                    Gt => ord.is_some_and(Ordering::is_gt),
                    Ge => ord.is_some_and(Ordering::is_ge),
                    _ => unreachable!(),
                };
                Ok(RObject::boolean_rc(answer))
            }
            Add | Sub | Mul | Div => {
                let a = as_float(left)?;
                let b = as_float(right)?;
                Ok(float_value(match self {
                    Add => a + b,
                    Sub => a - b,
                    Mul => a * b,
                    Div => a / b,
                    _ => unreachable!(),
                }))
            }
        }
    }
}

pub(crate) fn define_operators(vm: &mut VM, klass: &Rc<RClass>) {
    use NumericOp::*;
    for op in [Add, Sub, Mul, Div, Eq, Lt, Le, Gt, Ge] {
        mrb_define_cmethod_fast(
            vm,
            klass.clone(),
            op.name(),
            FastOp::Operator(op),
            Box::new(move |vm, args| op.apply(&*vm.getself()?, arg(args)?)),
        );
    }
    mrb_define_cmethod_fast(
        vm,
        klass.clone(),
        "<=>",
        FastOp::NumCmp,
        Box::new(|vm, args| Ok(spaceship(&vm.getself()?.value, &arg(args)?.value))),
    );
    mrb_define_cmethod(
        vm,
        klass.clone(),
        "eql?",
        Box::new(|vm, args| {
            let left = vm.getself()?;
            let right = arg(args)?;
            Ok(RObject::boolean_rc(
                std::mem::discriminant(&left.value) == std::mem::discriminant(&right.value)
                    && compare(&left.value, &right.value) == Some(Ordering::Equal),
            ))
        }),
    );
}

fn step(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let Some((block, args)) = args.split_last() else {
        return Err(Error::ArgumentError("expected block".into()));
    };
    if !matches!(block.value, RValue::Proc(_)) || args.len() > 2 {
        return Err(Error::ArgumentError("invalid arguments for step".into()));
    }
    let end = args.first().filter(|v| !v.is_nil());
    let one = RObject::integer_rc(1);
    let step = args.get(1).unwrap_or(&one);
    if let (RValue::Integer(start), RValue::Integer(step)) = (&this.value, &step.value) {
        if *step == 0 {
            return Err(Error::ArgumentError("step can't be 0".into()));
        }
        let mut current = *start;
        loop {
            let value = RObject::integer_rc(current);
            if let Some(limit) = end {
                let ordering = compare(&value.value, &limit.value)
                    .ok_or_else(|| Error::ArgumentError("comparison failed".into()))?;
                if (*step > 0 && ordering.is_gt()) || (*step < 0 && ordering.is_lt()) {
                    break;
                }
            }
            if let Some(v) = mrb_call_block_breakable(vm, block.clone(), None, &[value])? {
                return Ok(v);
            }
            let Some(next) = current.checked_add(*step) else {
                break;
            };
            current = next;
        }
    } else {
        let first = as_float(&this)?;
        let delta = as_float(step)?;
        if delta == 0.0 {
            return Err(Error::ArgumentError("step can't be 0".into()));
        }
        let limit = end.map(|v| as_float(v)).transpose()?;
        let mut current = first;
        let mut k = 0_u64;
        loop {
            if limit.is_some_and(|limit| {
                if delta > 0.0 {
                    current > limit
                } else {
                    current < limit
                }
            }) {
                break;
            }
            if let Some(v) =
                mrb_call_block_breakable(vm, block.clone(), None, &[float_value(current)])?
            {
                return Ok(v);
            }
            if delta.is_infinite() || Some(current) == limit {
                break;
            }
            k += 1;
            current = first + (k as f64) * delta;
        }
    }
    Ok(this)
}
