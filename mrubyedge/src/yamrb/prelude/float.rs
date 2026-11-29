use super::numeric;
use super::numeric::arg;
use super::numeric::as_float;
use super::numeric::as_integer;
use super::numeric::checked_integer;
use super::numeric::float_value;
use std::rc::Rc;

use crate::Error;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_define_cmethod_fast};

use crate::yamrb::{
    value::{FastOp, RObject},
    vm::VM,
};

pub(crate) fn initialize_float(vm: &mut VM) {
    let float_class =
        vm.define_standard_class_with_superclass("Float", vm.get_class_by_name("Numeric"));
    mrb_define_cmethod(vm, float_class.clone(), "to_i", Box::new(mrb_float_to_i));
    mrb_define_cmethod(vm, float_class.clone(), "to_f", Box::new(mrb_float_to_f));
    mrb_define_cmethod(vm, float_class.clone(), "+", Box::new(mrb_float_add));
    mrb_define_cmethod(vm, float_class.clone(), "-", Box::new(mrb_float_sub));
    mrb_define_cmethod(vm, float_class.clone(), "*", Box::new(mrb_float_mul));
    mrb_define_cmethod(vm, float_class.clone(), "/", Box::new(mrb_float_div));
    mrb_define_cmethod(vm, float_class.clone(), "+@", Box::new(mrb_float_positive));
    mrb_define_cmethod(vm, float_class.clone(), "-@", Box::new(mrb_float_negative));
    mrb_define_cmethod_fast(
        vm,
        float_class.clone(),
        "**",
        FastOp::FloatPow,
        Box::new(mrb_float_power),
    );
    mrb_define_cmethod(vm, float_class.clone(), "abs", Box::new(mrb_float_abs));
    mrb_define_cmethod(
        vm,
        float_class.clone(),
        "finite?",
        Box::new(mrb_float_finite),
    );
    mrb_define_cmethod(
        vm,
        float_class.clone(),
        "infinite?",
        Box::new(mrb_float_infinite),
    );
    mrb_define_cmethod(vm, float_class.clone(), "nan?", Box::new(mrb_float_nan));
    mrb_define_cmethod(
        vm,
        float_class.clone(),
        "inspect",
        Box::new(mrb_float_inspect),
    );
    mrb_define_cmethod(vm, float_class.clone(), "to_s", Box::new(mrb_float_inspect));
    mrb_define_cmethod(vm, float_class.clone(), "clamp", Box::new(mrb_float_clamp));
    vm.define_standard_class_with_superclass(
        "FloatDomainError",
        vm.get_class_by_name("RangeError"),
    );
    numeric::define_operators(vm, &float_class);
    for name in ["ceil", "floor", "truncate", "round"] {
        mrb_define_cmethod(
            vm,
            float_class.clone(),
            name,
            Box::new(move |vm, args| round_float(vm, args, name)),
        );
    }
    mrb_define_cmethod(vm, float_class.clone(), "quo", Box::new(mrb_float_div));
    mrb_define_cmethod(
        vm,
        float_class.clone(),
        "%",
        Box::new(|vm, args| {
            Ok(float_value(numeric::float_mod(
                as_float(&*vm.getself()?)?,
                as_float(arg(args)?)?,
            )?))
        }),
    );
    mrb_define_cmethod(
        vm,
        float_class.clone(),
        "divmod",
        Box::new(|vm, args| divmod(&*vm.getself()?, arg(args)?)),
    );
    let mut const_table = float_class.consts.borrow_mut();
    const_table.insert(
        "INFINITY".to_string(),
        RObject::float(f64::INFINITY).to_refcount_assigned(),
    );
    const_table.insert(
        "NAN".to_string(),
        RObject::float(f64::NAN).to_refcount_assigned(),
    );
    const_table.insert(
        "EPSILON".to_string(),
        RObject::float(f64::EPSILON).to_refcount_assigned(),
    );
}

pub fn mrb_float_to_i(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => float_to_integer(*f),
        _ => Err(Error::RuntimeError(
            "Float#to_i must be called on a Float".to_string(),
        )),
    }
}

pub fn mrb_float_to_f(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => Ok(RObject::float(*f).to_refcount_assigned()),
        _ => Err(Error::RuntimeError(
            "Float#to_f must be called on a Float".to_string(),
        )),
    }
}

pub fn mrb_float_finite(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => Ok(RObject::boolean_rc(f.is_finite())),
        _ => Err(Error::RuntimeError(
            "Float#finite? must be called on a Float".to_string(),
        )),
    }
}

pub fn mrb_float_infinite(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => Ok(if f.is_infinite() {
            RObject::integer_rc(f.signum() as i64)
        } else {
            RObject::nil_rc()
        }),
        _ => Err(Error::RuntimeError(
            "Float#infinite? must be called on a Float".to_string(),
        )),
    }
}

pub fn mrb_float_nan(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => Ok(RObject::boolean_rc(f.is_nan())),
        _ => Err(Error::RuntimeError(
            "Float#nan? must be called on a Float".to_string(),
        )),
    }
}

pub fn mrb_float_inspect(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => {
            let s = float_text(*f);
            Ok(RObject::string(s).to_refcount_assigned())
        }
        _ => Err(Error::RuntimeError(
            "Float#inspect must be called on a Float".to_string(),
        )),
    }
}

pub fn mrb_float_clamp(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    if args.len() < 2 {
        return Err(Error::ArgumentError(format!(
            "wrong number of arguments (given {}, expected 2)",
            args.len()
        )));
    }

    let this = vm.getself()?;
    let this_float = match &this.value {
        crate::yamrb::value::RValue::Float(f) => *f,
        _ => {
            return Err(Error::RuntimeError(
                "Float#clamp must be called on a Float".to_string(),
            ));
        }
    };

    // Convert min and max to f64
    let min = match &args[0].value {
        crate::yamrb::value::RValue::Float(f) => *f,
        crate::yamrb::value::RValue::Integer(i) => *i as f64,
        _ => return Err(Error::TypeMismatch),
    };

    let max = match &args[1].value {
        crate::yamrb::value::RValue::Float(f) => *f,
        crate::yamrb::value::RValue::Integer(i) => *i as f64,
        _ => return Err(Error::TypeMismatch),
    };

    if min > max {
        return Err(Error::ArgumentError(
            "min argument must be smaller than max argument".to_string(),
        ));
    }

    let result = if this_float < min {
        min
    } else if this_float > max {
        max
    } else {
        this_float
    };

    Ok(RObject::float(result).to_refcount_assigned())
}

pub fn mrb_float_add(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    if args.is_empty() {
        return Err(Error::ArgumentError(
            "wrong number of arguments (given 0, expected 1)".to_string(),
        ));
    }

    let this = vm.getself()?;
    let this_float = match &this.value {
        crate::yamrb::value::RValue::Float(f) => *f,
        _ => {
            return Err(Error::RuntimeError(
                "Float#+ must be called on a Float".to_string(),
            ));
        }
    };

    let other = match &args[0].value {
        crate::yamrb::value::RValue::Float(f) => *f,
        crate::yamrb::value::RValue::Integer(i) => *i as f64,
        _ => return Err(Error::TypeMismatch),
    };

    Ok(RObject::float(this_float + other).to_refcount_assigned())
}

pub fn mrb_float_sub(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    if args.is_empty() {
        return Err(Error::ArgumentError(
            "wrong number of arguments (given 0, expected 1)".to_string(),
        ));
    }

    let this = vm.getself()?;
    let this_float = match &this.value {
        crate::yamrb::value::RValue::Float(f) => *f,
        _ => {
            return Err(Error::RuntimeError(
                "Float#- must be called on a Float".to_string(),
            ));
        }
    };

    let other = match &args[0].value {
        crate::yamrb::value::RValue::Float(f) => *f,
        crate::yamrb::value::RValue::Integer(i) => *i as f64,
        _ => return Err(Error::TypeMismatch),
    };

    Ok(RObject::float(this_float - other).to_refcount_assigned())
}

pub fn mrb_float_mul(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    if args.is_empty() {
        return Err(Error::ArgumentError(
            "wrong number of arguments (given 0, expected 1)".to_string(),
        ));
    }

    let this = vm.getself()?;
    let this_float = match &this.value {
        crate::yamrb::value::RValue::Float(f) => *f,
        _ => {
            return Err(Error::RuntimeError(
                "Float#* must be called on a Float".to_string(),
            ));
        }
    };

    let other = match &args[0].value {
        crate::yamrb::value::RValue::Float(f) => *f,
        crate::yamrb::value::RValue::Integer(i) => *i as f64,
        _ => return Err(Error::TypeMismatch),
    };

    Ok(RObject::float(this_float * other).to_refcount_assigned())
}

pub fn mrb_float_div(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    if args.is_empty() {
        return Err(Error::ArgumentError(
            "wrong number of arguments (given 0, expected 1)".to_string(),
        ));
    }

    let this = vm.getself()?;
    let this_float = match &this.value {
        crate::yamrb::value::RValue::Float(f) => *f,
        _ => {
            return Err(Error::RuntimeError(
                "Float#/ must be called on a Float".to_string(),
            ));
        }
    };

    let other = match &args[0].value {
        crate::yamrb::value::RValue::Float(f) => *f,
        crate::yamrb::value::RValue::Integer(i) => *i as f64,
        _ => return Err(Error::TypeMismatch),
    };

    Ok(RObject::float(this_float / other).to_refcount_assigned())
}

pub fn mrb_float_positive(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => Ok(RObject::float(*f).to_refcount_assigned()),
        _ => Err(Error::RuntimeError(
            "Float#+@ must be called on a Float".to_string(),
        )),
    }
}

pub fn mrb_float_negative(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => Ok(RObject::float(-*f).to_refcount_assigned()),
        _ => Err(Error::RuntimeError(
            "Float#-@ must be called on a Float".to_string(),
        )),
    }
}

pub fn mrb_float_power(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    if args.is_empty() {
        return Err(Error::ArgumentError(
            "wrong number of arguments (given 0, expected 1)".to_string(),
        ));
    }

    let this = vm.getself()?;
    let this_float = match &this.value {
        crate::yamrb::value::RValue::Float(f) => *f,
        _ => {
            return Err(Error::RuntimeError(
                "Float#** must be called on a Float".to_string(),
            ));
        }
    };

    let other = match &args[0].value {
        crate::yamrb::value::RValue::Float(f) => *f,
        crate::yamrb::value::RValue::Integer(i) => *i as f64,
        _ => return Err(Error::TypeMismatch),
    };

    Ok(RObject::float(this_float.powf(other)).to_refcount_assigned())
}

pub fn mrb_float_abs(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    match &this.value {
        crate::yamrb::value::RValue::Float(f) => Ok(RObject::float(f.abs()).to_refcount_assigned()),
        _ => Err(Error::RuntimeError(
            "Float#abs must be called on a Float".to_string(),
        )),
    }
}

fn float_to_integer(f: f64) -> Result<Rc<RObject>, Error> {
    if !f.is_finite() {
        return Err(Error::TaggedError("FloatDomainError".into(), float_text(f)));
    }
    checked_integer((f >= i64::MIN as f64 && f < -(i64::MIN as f64)).then_some(f as i64))
}

pub(super) fn divmod(left: &RObject, right: &RObject) -> Result<Rc<RObject>, Error> {
    let a = as_float(left)?;
    let b = as_float(right)?;
    let rem = numeric::float_mod(a, b)?;
    let div = float_to_integer((a / b).floor())?;
    Ok(RObject::array(vec![div, float_value(rem)]).to_refcount_assigned())
}

pub(crate) fn float_text(f: f64) -> String {
    if f.is_nan() {
        return "NaN".into();
    }
    if f.is_infinite() {
        return if f > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if f == 0.0 {
        return if f.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    let magnitude = f.abs();
    if !(1e-4..1e15).contains(&magnitude) {
        let scientific = format!("{f:e}");
        let (mantissa, exponent) = scientific.split_once('e').unwrap();
        let exponent: i32 = exponent.parse().unwrap();
        return format!(
            "{}{}e{exponent:+03}",
            mantissa,
            if mantissa.contains('.') { "" } else { ".0" }
        );
    }
    let s = f.to_string();
    if s.contains('.') { s } else { format!("{s}.0") }
}

fn round_float(vm: &mut VM, args: &[Rc<RObject>], mode: &str) -> Result<Rc<RObject>, Error> {
    let f = as_float(&*vm.getself()?)?;
    let precision = match args {
        [] => 0,
        [p] => as_integer(p)?,
        _ => return Err(Error::ArgumentError("expected 0..1 arguments".into())),
    };
    if !f.is_finite() {
        return if precision > 0 {
            Ok(float_value(f))
        } else {
            float_to_integer(f)
        };
    }
    let rounded = |v: f64| match mode {
        "ceil" => v.ceil(),
        "floor" => v.floor(),
        "round" => v.round(),
        _ => v.trunc(),
    };
    if precision > 0 {
        let scale = 10.0_f64.powi(precision.min(309) as i32);
        let scaled = f * scale;
        return Ok(float_value(if scaled.is_finite() {
            rounded(scaled) / scale
        } else {
            f
        }));
    }
    let scale = 10.0_f64.powi(precision.unsigned_abs().min(309) as i32);
    let n = rounded(f / scale);
    float_to_integer(if n == 0.0 { n } else { n * scale })
}
