// Tests for the Math module extension.

use super::{as_f64, eval_err, eval_ok, feq, vm};

#[test]
fn sin_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.sin(0)")), 0.0);
    assert!(feq(
        as_f64(&eval_ok(&mut vm, "Math.sin(Math::PI / 2)")),
        1.0
    ));
}

#[test]
fn cos_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.cos(0)")), 1.0);
}

#[test]
fn tan_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.tan(0)")), 0.0);
}

#[test]
fn asin_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.asin(0)")), 0.0);
    assert!(feq(
        as_f64(&eval_ok(&mut vm, "Math.asin(1)")),
        std::f64::consts::FRAC_PI_2
    ));
}

#[test]
fn acos_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.acos(1)")), 0.0);
}

#[test]
fn atan_works() {
    let mut vm = vm();
    assert!(feq(
        as_f64(&eval_ok(&mut vm, "Math.atan(1)")),
        std::f64::consts::FRAC_PI_4
    ));
}

#[test]
fn atan2_works() {
    let mut vm = vm();
    assert!(feq(
        as_f64(&eval_ok(&mut vm, "Math.atan2(1, 1)")),
        std::f64::consts::FRAC_PI_4
    ));
    assert!(feq(
        as_f64(&eval_ok(&mut vm, "Math.atan2(-1, -1)")),
        -3.0 * std::f64::consts::FRAC_PI_4
    ));
}

#[test]
fn sinh_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.sinh(0)")), 0.0);
}

#[test]
fn cosh_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.cosh(0)")), 1.0);
}

#[test]
fn tanh_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.tanh(0)")), 0.0);
}

#[test]
fn sqrt_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.sqrt(4)")), 2.0);
    let msg = eval_err(&mut vm, "Math.sqrt(-1)");
    assert!(msg.contains("RangeError"), "{msg}");
}

#[test]
fn cbrt_works() {
    let mut vm = vm();
    assert!(feq(as_f64(&eval_ok(&mut vm, "Math.cbrt(27)")), 3.0));
}

#[test]
fn exp_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.exp(0)")), 1.0);
}

#[test]
fn log_works() {
    let mut vm = vm();
    assert!(feq(as_f64(&eval_ok(&mut vm, "Math.log(Math::E)")), 1.0));
    assert!(feq(as_f64(&eval_ok(&mut vm, "Math.log(8, 2)")), 3.0));
    let msg = eval_err(&mut vm, "Math.log(-4)");
    assert!(msg.contains("RangeError"), "{msg}");
    let msg = eval_err(&mut vm, "Math.log(8, 1)");
    assert!(msg.contains("RangeError"), "{msg}");
}

#[test]
fn log_of_zero_is_negative_infinity() {
    let mut vm = vm();
    let log = as_f64(&eval_ok(&mut vm, "Math.log(0)"));
    assert!(log.is_infinite() && log < 0.0, "{log}");
}

#[test]
fn log2_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.log2(8)")), 3.0);
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.log2(0)")), f64::NEG_INFINITY);
    let msg = eval_err(&mut vm, "Math.log2(-8)");
    assert!(msg.contains("RangeError"), "{msg}");
}

#[test]
fn log10_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.log10(100)")), 2.0);
    let msg = eval_err(&mut vm, "Math.log10(-100)");
    assert!(msg.contains("RangeError"), "{msg}");
}

#[test]
fn hypot_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.hypot(3, 4)")), 5.0);
}

#[test]
fn pow_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.pow(2, 10)")), 1024.0);
}

#[test]
fn abs_works() {
    let mut vm = vm();
    assert_eq!(as_f64(&eval_ok(&mut vm, "Math.abs(-3.5)")), 3.5);
}

#[test]
fn constants_work() {
    let mut vm = vm();
    assert!(feq(
        as_f64(&eval_ok(&mut vm, "Math::PI")),
        std::f64::consts::PI
    ));
    assert!(feq(
        as_f64(&eval_ok(&mut vm, "Math::E")),
        std::f64::consts::E
    ));
}

#[test]
fn inverse_trig_domain_errors_raise() {
    let cases = ["Math.asin(2)", "Math.acos(-1.5)"];
    for src in cases {
        let msg = eval_err(&mut vm(), src);
        assert!(msg.contains("RangeError"), "{src} => {msg}");
    }
}
