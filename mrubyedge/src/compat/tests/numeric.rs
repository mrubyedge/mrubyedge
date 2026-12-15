// Tests for the compat Integer/Float additions.

use super::{as_bool, as_f64, as_i64, as_str, as_vec, eval_err, eval_ok, vm};

#[test]
fn upto_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "u = []\n1.upto(4) { |i| u.push(i) }\nu.join(',')");
    assert_eq!(as_str(&r), "1,2,3,4");
    let msg = eval_err(&mut vm, "1.upto(2)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn downto_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "d = []\n3.downto(1) { |i| d.push(i) }\n0.downto(0) { |i| d.push(i) }\nd.join(',')",
    );
    assert_eq!(as_str(&r), "3,2,1,0");
    let msg = eval_err(&mut vm, "3.downto(1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn step_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "s = []\n1.step(7, 3) { |i| s.push(i) }\nb = []\n10.step(4, -2) { |i| b.push(i) }\nf = []\n1.0.step(2.0, 0.5) { |i| f.push(i) }\n[s.join(','), b.join(','), f.size, f[0]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "1,4,7");
    assert_eq!(as_str(&v[1]), "10,8,6,4");
    assert_eq!(as_i64(&v[2]), 3);
    assert_eq!(as_f64(&v[3]), 1.0);
    let msg = eval_err(&mut vm, "1.step(3, 0) { |i| }");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let msg = eval_err(&mut vm, "1.step(3)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn even_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[4.even?, 3.even?]");
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
}

#[test]
fn odd_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[3.odd?, 4.odd?]");
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
}

#[test]
fn zero_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[0.zero?, 1.zero?, 0.0.zero?]");
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(as_bool(&v[2]));
}

#[test]
fn positive_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[1.positive?, 0.positive?, 1.5.positive?]");
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(as_bool(&v[2]));
}

#[test]
fn negative_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[-1.negative?, 0.negative?, -1.5.negative?]");
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(as_bool(&v[2]));
}

#[test]
fn succ_and_pred_work() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[5.succ, 5.pred, 0.pred]");
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 6);
    assert_eq!(as_i64(&v[1]), 4);
    assert_eq!(as_i64(&v[2]), -1);
    #[cfg(not(feature = "bigint"))]
    {
        let msg = eval_err(&mut vm, "((2 ** 62 - 1) * 2 + 1).succ");
        assert!(msg.contains("RangeError"), "{msg}");
        let msg = eval_err(&mut vm, "((-2) * (2 ** 62)).pred");
        assert!(msg.contains("RangeError"), "{msg}");
    }
}

#[test]
fn divmod_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "p = -7.divmod(2)\nn = 7.divmod(-2)\n[p[0], p[1], n[0], n[1]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), -4);
    assert_eq!(as_i64(&v[1]), 1);
    assert_eq!(as_i64(&v[2]), -4);
    assert_eq!(as_i64(&v[3]), -1);
    let msg = eval_err(&mut vm, "7.divmod(0)");
    assert!(msg.contains("ZeroDivisionError"), "{msg}");
}

#[test]
fn modulo_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[-7.modulo(2), 7.modulo(-3), 7.modulo(2.5), 4.5.modulo(2)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert_eq!(as_i64(&v[1]), -2);
    assert_eq!(as_f64(&v[2]), 2.0);
    assert_eq!(as_f64(&v[3]), 0.5);
    let msg = eval_err(&mut vm, "7.modulo(0)");
    assert!(msg.contains("ZeroDivisionError"), "{msg}");
    let msg = eval_err(&mut vm, "5.modulo");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn fdiv_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[-7.fdiv(2), 7.fdiv(2)]");
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), -3.5);
    assert_eq!(as_f64(&v[1]), 3.5);
}

#[test]
fn div_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[-7.div(2), 7.div(2)]");
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), -4);
    assert_eq!(as_i64(&v[1]), 3);
    let msg = eval_err(&mut vm, "7.div(0)");
    assert!(msg.contains("ZeroDivisionError"), "{msg}");
}

#[test]
fn pow_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[2.pow(10), 2.pow(10, 1000), 3.pow(0)]");
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1024);
    assert_eq!(as_i64(&v[1]), 24);
    assert_eq!(as_i64(&v[2]), 1);
    let msg = eval_err(&mut vm, "2.pow(-1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let msg = eval_err(&mut vm, "2.pow(2, 0)");
    assert!(msg.contains("ZeroDivisionError"), "{msg}");
}

#[test]
fn modular_pow_keeps_exponent_bits_above_u32() {
    let r = eval_ok(&mut vm(), "[2.pow(2 ** 33, 5), 2.pow(2 ** 33, 7)]");
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert_eq!(as_i64(&v[1]), 4);
}

#[test]
fn digits_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "d = 123.digits\nh = 255.digits(16)\n[d.join(','), h[0], h[1], 0.digits.join(',')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "3,2,1");
    assert_eq!(as_i64(&v[1]), 15);
    assert_eq!(as_i64(&v[2]), 15);
    assert_eq!(as_str(&v[3]), "0");
    let msg = eval_err(&mut vm, "(-1).digits");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let msg = eval_err(&mut vm, "10.digits(1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn gcd_and_lcm_work() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[12.gcd(18), 0.gcd(5), 4.lcm(6), 0.lcm(5)]");
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 6);
    assert_eq!(as_i64(&v[1]), 5);
    assert_eq!(as_i64(&v[2]), 12);
    assert_eq!(as_i64(&v[3]), 0);
}

#[test]
fn bit_length_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[255.bit_length, 0.bit_length, 1.bit_length, (-1).bit_length]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 8);
    assert_eq!(as_i64(&v[1]), 0);
    assert_eq!(as_i64(&v[2]), 1);
    assert_eq!(as_i64(&v[3]), 0);
}

#[test]
fn coerce_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "ci = 3.coerce(2.5)\ncf = 3.5.coerce(2)\n[ci[0], ci[1], cf[0], cf[1]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), 2.5);
    assert_eq!(as_f64(&v[1]), 3.0);
    assert_eq!(as_f64(&v[2]), 2.0);
    assert_eq!(as_f64(&v[3]), 3.5);
}

#[test]
fn integer_round_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[5.round, 5.round(2), 1234.round(-2), 15.round(-1)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 5);
    assert_eq!(as_i64(&v[1]), 5);
    assert_eq!(as_i64(&v[2]), 1200);
    assert_eq!(as_i64(&v[3]), 20);
}

#[test]
fn float_percent_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[5.0 % 3.0, -5.0 % 3.0, 5.0 % -3.0, (-1.5) % 1.0]");
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), 2.0);
    assert_eq!(as_f64(&v[1]), 1.0);
    assert_eq!(as_f64(&v[2]), -1.0);
    assert_eq!(as_f64(&v[3]), 0.5);
    let msg = eval_err(&mut vm, "1.0 % 0.0");
    assert!(msg.contains("ZeroDivisionError"), "{msg}");
}

#[test]
fn float_modulo_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "(7.5).modulo(2.0)");
    assert_eq!(as_f64(&r), 1.5);
    let msg = eval_err(&mut vm, "1.0.modulo(0.0)");
    assert!(msg.contains("ZeroDivisionError"), "{msg}");
}

#[test]
fn float_divmod_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "d = 5.0.divmod(3.0)\n[d[0], d[1], (-5.0).divmod(3.0)[0]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), 1.0);
    assert_eq!(as_f64(&v[1]), 2.0);
    assert_eq!(as_f64(&v[2]), -2.0);
    let msg = eval_err(&mut vm, "1.0.divmod(0.0)");
    assert!(msg.contains("ZeroDivisionError"), "{msg}");
}

#[test]
fn float_remainder_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[7.0.remainder(2.0), (-5.5).remainder(2.0)]");
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), 1.0);
    assert_eq!(as_f64(&v[1]), -1.5);
    let msg = eval_err(&mut vm, "1.0.remainder(0.0)");
    assert!(msg.contains("ZeroDivisionError"), "{msg}");
}

#[test]
fn float_rounding_family_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[3.7.round, 3.2.round, (-3.7).round, 2.5.round, (-2.5).round, 3.14159.round(2), 15.5.round(-1)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 4);
    assert_eq!(as_i64(&v[1]), 3);
    assert_eq!(as_i64(&v[2]), -4);
    assert_eq!(as_i64(&v[3]), 3);
    assert_eq!(as_i64(&v[4]), -3);
    assert_eq!(as_f64(&v[5]), 3.14);
    assert_eq!(as_i64(&v[6]), 20);
}

#[test]
fn float_floor_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[3.9.floor, (-3.1).floor, 1234.5.floor(-2)]");
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), 3.0);
    assert_eq!(as_f64(&v[1]), -4.0);
    assert_eq!(as_i64(&v[2]), 1200);
}

#[test]
fn float_ceil_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[3.1.ceil, (-3.9).ceil, 1234.5.ceil(-2)]");
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), 4.0);
    assert_eq!(as_f64(&v[1]), -3.0);
    assert_eq!(as_i64(&v[2]), 1300);
}

#[test]
fn float_truncate_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[3.9.truncate, (-3.9).truncate, 1234.5.truncate(-2)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 3);
    assert_eq!(as_i64(&v[1]), -3);
    assert_eq!(as_i64(&v[2]), 1200);
}

#[test]
fn iterators_stop_on_break() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[1.upto(5) { |i| break i * 10 if i == 2 },
          5.downto(1) { |i| break 'down' if i == 4 },
          1.step(9, 2) { |i| break i if i == 5 }]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 20);
    assert_eq!(as_str(&v[1]), "down");
    assert_eq!(as_i64(&v[2]), 5);
}

#[test]
fn integer_modulo_handles_i64_min() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "m = (-2) * (2 ** 62)\n[m.modulo(-1), m.gcd(1), m.even?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 0);
    assert_eq!(as_i64(&v[1]), 1);
    assert!(as_bool(&v[2]));
}

#[test]
fn integer_divmod_does_not_overflow() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = (-2) * (2 ** 62)
b = (2 ** 62 - 1) * 2 + 1
d1 = a.divmod(b)
d2 = 1.divmod(a)
[d1[0], d1[1], d2[0], d2[1]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), -2);
    assert_eq!(as_i64(&v[1]), 9223372036854775806);
    assert_eq!(as_i64(&v[2]), -1);
    assert_eq!(as_i64(&v[3]), -9223372036854775807);
}

#[test]
#[cfg(not(feature = "bigint"))]
fn integer_division_overflow_raises() {
    for code in [
        "((-2) * (2 ** 62)).divmod(-1)",
        "((-2) * (2 ** 62)).div(-1)",
    ] {
        let msg = eval_err(&mut vm(), code);
        assert!(msg.contains("RangeError"), "{msg}");
    }
}

#[test]
#[cfg(feature = "bigint")]
fn integer_division_overflow_promotes() {
    let r = eval_ok(
        &mut vm(),
        "m = (-2) * (2 ** 62)
d = m.divmod(-1)
[m.div(-1).to_s, d[0].to_s, d[1]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "9223372036854775808");
    assert_eq!(as_str(&v[1]), "9223372036854775808");
    assert_eq!(as_i64(&v[2]), 0);
}
