extern crate mrubyedge;

mod helpers;
use helpers::*;

#[cfg(feature = "bigint")]
mod enabled {
    use super::*;
    use std::rc::Rc;

    use num_bigint::BigInt;
    use num_traits::Num;

    use mrubyedge::yamrb::value::{RObject, RValue};

    fn run(code: &'static str) -> Rc<RObject> {
        let binary = mrbc_compile("bigint", code);
        let mut rite = mrubyedge::rite::load(&binary).unwrap();
        let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
        vm.run().unwrap()
    }

    fn run_bigint(code: &'static str) -> BigInt {
        match &run(code).value {
            RValue::BigInt(b) => b.as_ref().clone(),
            other => panic!("expected bigint, got {:?}", other),
        }
    }

    fn value_to_bigint(v: &RValue) -> BigInt {
        match v {
            RValue::Integer(n) => BigInt::from(*n),
            RValue::BigInt(b) => b.as_ref().clone(),
            other => panic!("expected an integer, got {:?}", other),
        }
    }

    fn run_number(code: &'static str) -> BigInt {
        value_to_bigint(&run(code).value)
    }

    fn run_error(code: &'static str) -> mrubyedge::Error {
        let binary = mrbc_compile("bigint_err", code);
        let mut rite = mrubyedge::rite::load(&binary).unwrap();
        let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
        let err = vm.run().unwrap_err();
        *err.downcast::<mrubyedge::Error>().expect("a VM error")
    }

    fn parse(radix: u32, digits: &str) -> BigInt {
        BigInt::from_str_radix(digits, radix).unwrap()
    }

    #[test]
    fn decimal_literal_is_materialized() {
        let got = run_bigint("99999999999999999999999");
        assert_eq!(got, parse(10, "99999999999999999999999"));
    }

    #[test]
    fn signed_literal_keeps_its_sign() {
        assert_eq!(
            run_bigint("-99999999999999999999999"),
            -parse(10, "99999999999999999999999")
        );
    }

    #[test]
    fn radix_literals_use_their_base() {
        assert_eq!(
            run_bigint("0x1fffffffffffffff0000000000"),
            parse(16, "1fffffffffffffff0000000000")
        );
        assert_eq!(
            run_bigint(
                "0b10000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
            ),
            BigInt::from(1) << 100
        );
    }

    #[test]
    fn a_bigint_literal_is_an_integer() {
        let binary = mrbc_compile("bigint_class", "99999999999999999999999.class == Integer");
        let mut rite = mrubyedge::rite::load(&binary).unwrap();
        let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
        let same_class = vm.run().unwrap();
        let same_class: bool = same_class.as_ref().try_into().unwrap();
        assert!(same_class);
    }

    fn run_string(code: &'static str) -> String {
        run(code).as_ref().try_into().unwrap()
    }

    #[test]
    fn to_s_and_inspect_are_decimal() {
        let positive = "99999999999999999999999";
        assert_eq!(run_string("(99999999999999999999999).to_s"), positive);
        assert_eq!(run_string("(99999999999999999999999).inspect"), positive);
        assert_eq!(
            run_string("(-99999999999999999999999).to_s"),
            format!("-{}", positive)
        );
        assert_eq!(
            run_string("(0x1fffffffffffffff0000000000).to_s"),
            parse(16, "1fffffffffffffff0000000000").to_string()
        );
    }

    #[test]
    fn to_i_returns_the_same_integer() {
        let same: bool = run("a = 99999999999999999999999; a.to_i == a")
            .as_ref()
            .try_into()
            .unwrap();
        assert!(same);
    }

    #[test]
    fn to_f_converts_finite_values() {
        let f = match &run("(99999999999999999999999).to_f").value {
            RValue::Float(f) => *f,
            other => panic!("expected float, got {:?}", other),
        };
        assert!(f.is_finite());
        assert_eq!(f, 1e23);
    }

    #[test]
    fn to_f_saturates_instead_of_panicking() {
        let huge: Rc<BigInt> = Rc::new(BigInt::from(1) << 2000usize);
        let f = f64::try_from(
            RObject::bigint(huge.clone())
                .to_refcount_assigned()
                .as_ref(),
        )
        .unwrap();
        assert_eq!(f, f64::INFINITY);
        let f = f64::try_from(
            RObject::bigint(Rc::new(-huge.as_ref()))
                .to_refcount_assigned()
                .as_ref(),
        )
        .unwrap();
        assert_eq!(f, f64::NEG_INFINITY);
    }

    #[test]
    fn bigints_work_as_hash_keys() {
        let value: i64 = run(r#"
a = 99999999999999999999999
b = 99999999999999999999999
h = { a => 42 }
h[b]
"#)
        .as_ref()
        .try_into()
        .unwrap();
        assert_eq!(value, 42);

        let value: i64 = run(r#"
h = { -99999999999999999999999 => 7 }
h[-99999999999999999999999]
"#)
        .as_ref()
        .try_into()
        .unwrap();
        assert_eq!(value, 7);
    }

    #[test]
    fn equal_bigints_compare_equal() {
        let eq: bool = run(r#"
a = 99999999999999999999999
b = 99999999999999999999999
a == b
"#)
        .as_ref()
        .try_into()
        .unwrap();
        assert!(eq);
        let big = RObject::bigint(Rc::new(parse(10, "42")));
        assert_eq!(big.as_eq_value(), RObject::integer(42).as_eq_value());
    }

    fn run_int(code: &'static str) -> i64 {
        run(code).as_ref().try_into().unwrap()
    }

    fn run_bool(code: &'static str) -> bool {
        run(code).as_ref().try_into().unwrap()
    }

    #[test]
    fn arithmetic_between_bigints() {
        let a = parse(10, "99999999999999999999999");
        let b = parse(10, "12345678901234567890");
        let binary = mrbc_compile(
            "bigint_ops",
            "a = 99999999999999999999999; b = 12345678901234567890; [a+b, a-b, a*b, a/b]",
        );
        let mut rite = mrubyedge::rite::load(&binary).unwrap();
        let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
        let result = vm.run().unwrap();
        let arr = match &result.value {
            RValue::Array(arr) => arr.borrow().clone(),
            other => panic!("expected array, got {:?}", other),
        };
        let expected = [&a + &b, &a - &b, &a * &b, &a / &b];
        for (got, exp) in arr.iter().zip(expected.iter()) {
            assert_eq!(&value_to_bigint(&got.value), exp);
        }
    }

    #[test]
    fn arithmetic_mixes_bigint_and_integer() {
        assert_eq!(
            run_number("1 + 99999999999999999999999"),
            BigInt::from(1) + parse(10, "99999999999999999999999")
        );
        assert_eq!(
            run_number("99999999999999999999999 - 1"),
            parse(10, "99999999999999999999999") - BigInt::from(1)
        );
        assert_eq!(
            run_number("2 * 99999999999999999999999"),
            BigInt::from(2) * parse(10, "99999999999999999999999")
        );
        assert_eq!(
            run_number("99999999999999999999999 / 3"),
            parse(10, "99999999999999999999999") / BigInt::from(3)
        );
        assert_eq!(
            run_number("99999999999999999999999 / 99999999999999999999999"),
            BigInt::from(1)
        );
    }

    #[test]
    fn integer_overflow_promotes_to_bigint() {
        let cases = [
            ("(2 ** 62) + (2 ** 62)", BigInt::from(2).pow(63)),
            (
                "((0 - (2 ** 62)) - (2 ** 62)) - 1",
                -BigInt::from(2).pow(63) - BigInt::from(1),
            ),
            ("(2 ** 31) * (2 ** 31) * 2", BigInt::from(2).pow(63)),
        ];
        for (code, expected) in cases {
            assert_eq!(run_bigint(code), expected, "code: {code}");
        }
    }

    #[test]
    fn division_of_i64_min_by_minus_one_promotes() {
        assert_eq!(
            run_bigint("x = (-2) * (2 ** 62); x / -1"),
            BigInt::from(1) << 63
        );
    }

    #[test]
    fn bigint_division_truncates_toward_zero() {
        let a = -parse(10, "99999999999999999999999");
        let b = parse(10, "12345678901234567890");
        assert_eq!(
            run_number("-99999999999999999999999 / 12345678901234567890"),
            &a / &b
        );
        assert!(run_bool(
            "(-99999999999999999999999 / 12345678901234567890) * 12345678901234567890 >= -99999999999999999999999"
        ));
    }

    #[test]
    fn bigint_division_by_zero_raises() {
        for code in [
            "99999999999999999999999 / 0",
            "99999999999999999999999 / (99999999999999999999999 - 99999999999999999999999)",
        ] {
            let binary = mrbc_compile("bigint_div0", code);
            let mut rite = mrubyedge::rite::load(&binary).unwrap();
            let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
            let err = vm.run().unwrap_err();
            let err = err.downcast_ref::<mrubyedge::Error>().unwrap();
            assert!(
                matches!(err, mrubyedge::Error::ZeroDivisionError),
                "unexpected error: {:?}",
                err
            );
        }
    }

    #[test]
    fn bigint_modulo_matches_integer_truncation() {
        let a = parse(10, "99999999999999999999999");
        let b = parse(10, "12345678901234567890");
        assert_eq!(
            run_number("99999999999999999999999 % 12345678901234567890"),
            &a % &b
        );
        assert_eq!(
            run_number("-99999999999999999999999 % 12345678901234567890"),
            -&a % &b
        );
        assert_eq!(
            run_number("12345678901234567890 % 99999999999999999999999"),
            &b % &a
        );
        assert_eq!(run_int("5 % 2"), 1);
        assert_eq!(run_int("-5 % 3"), -2);
    }

    #[test]
    fn pow_promotes_when_i64_overflows() {
        assert_eq!(run_bigint("2 ** 100"), BigInt::from(2).pow(100));
        assert_eq!(run_int("2 ** 10"), 1024);
        assert_eq!(
            run_bigint("(99999999999999999999999) ** 2"),
            parse(10, "99999999999999999999999").pow(2)
        );
        let f = match &run("2 ** -1").value {
            RValue::Float(f) => *f,
            other => panic!("expected float, got {:?}", other),
        };
        assert_eq!(f, 0.5);
    }

    #[test]
    fn comparisons_with_bigints() {
        let cases = [
            ("99999999999999999999999 > 99999999999999999999998", true),
            ("99999999999999999999999 < 99999999999999999999998", false),
            ("99999999999999999999999 >= 99999999999999999999999", true),
            ("99999999999999999999999 <= 99999999999999999999998", false),
            ("99999999999999999999999 == 99999999999999999999999", true),
            ("99999999999999999999999 == 1", false),
            ("1 < 99999999999999999999999", true),
            ("99999999999999999999999 > 1", true),
            ("99999999999999999999999 < 9.5", false),
            ("99999999999999999999999 > 9.5", true),
            ("9.5 < 99999999999999999999999", true),
            ("9.5 > 99999999999999999999999", false),
        ];
        for (code, expected) in cases {
            assert_eq!(run_bool(code), expected, "code: {code}");
        }
    }

    #[test]
    fn bigint_float_comparisons_keep_low_bits() {
        for code in [
            "a = 2 ** 100; a == a.to_f",
            "a = 2 ** 100; a.to_f == a",
            "a = 2 ** 100; a.to_f != a + 1",
            "a = 2 ** 100; a + 1 > a.to_f",
            "a = 2 ** 100; a.to_f > a - 1",
            "a = 2 ** 100; -a - 1 < -a.to_f",
            "a = 2 ** 2000; a < a.to_f",
            "a = 2 ** 2000; -a.to_f < -a",
        ] {
            assert!(run_bool(code), "{code}");
        }
        assert!(!run_bool("a = 2 ** 100; a != a.to_f"));
        assert!(!run_bool("a = 2 ** 100; a + 1 == a.to_f"));
        assert_eq!(run_int("a = 2 ** 100; (a + 1) <=> a.to_f"), 1);
        assert_eq!(run_int("a = 2 ** 100; a.to_f <=> (a + 1)"), -1);
    }

    #[test]
    fn bigint_comparisons_with_nan_are_unordered() {
        assert!(matches!(
            run("(2 ** 100) <=> (0.0 / 0.0)").value,
            RValue::Nil
        ));
        assert!(!run_bool("(0.0 / 0.0) >= (2 ** 100)"));
        assert!(!run_bool("(2 ** 100) == (0.0 / 0.0)"));
    }

    #[test]
    fn bigint_case_equality_uses_numeric_values() {
        assert!(run_bool("a = 2 ** 100; a === 2 ** 100"));
        assert!(run_bool("a = 2 ** 100; a === a.to_f"));
        assert_eq!(
            run_int("a = 2 ** 100; case a; when a+1; 0; when a; 1; else; 2; end"),
            1
        );
    }

    #[test]
    fn spaceship_orders_bigints() {
        assert_eq!(
            run_int("99999999999999999999999 <=> 99999999999999999999998"),
            1
        );
        assert_eq!(
            run_int("99999999999999999999999 <=> 99999999999999999999999"),
            0
        );
        assert_eq!(run_int("1 <=> 99999999999999999999999"), -1);
        assert_eq!(run_int("99999999999999999999999 <=> 9.5"), 1);
        assert_eq!(run_int("9.5 <=> 99999999999999999999999"), -1);
    }

    #[test]
    fn unary_minus_and_abs() {
        assert_eq!(
            run_bigint("-99999999999999999999999"),
            -parse(10, "99999999999999999999999")
        );
        assert_eq!(
            run_bigint("(-99999999999999999999999).abs"),
            parse(10, "99999999999999999999999")
        );
    }

    #[test]
    fn abs_promotes_instead_of_panicking_on_i64_min() {
        let result = run("((0 - (2 ** 62)) * 2).abs");
        assert_eq!(value_to_bigint(&result.value), BigInt::from(1) << 63);
        assert!(matches!(result.value, RValue::BigInt(_)));

        let small = run("(-5).abs");
        assert!(matches!(small.value, RValue::Integer(5)));
        assert!(small.is_immediate());

        let big = run("(-99999999999999999999999).abs");
        assert_eq!(
            value_to_bigint(&big.value),
            parse(10, "99999999999999999999999")
        );
    }

    #[test]
    fn small_results_normalize_to_integer() {
        let zero = run("99999999999999999999999 - 99999999999999999999999");
        assert!(matches!(zero.value, RValue::Integer(0)));
        assert!(zero.is_immediate());
        assert_eq!(zero.object_id.get(), 1);

        let seven = run("99999999999999999999999 - 99999999999999999999992");
        assert!(matches!(seven.value, RValue::Integer(7)));
        assert!(seven.is_immediate());
        assert_eq!(seven.object_id.get(), 15);
    }

    #[test]
    fn bigint_exponents_are_bounded() {
        for code in [
            "2 ** (2 ** 100)",
            "(2 ** 100) ** (2 ** 100)",
            "1.5 ** (2 ** 100)",
        ] {
            match run_error(code) {
                mrubyedge::Error::RangeError(msg) => {
                    assert!(
                        msg.contains("exponent too large"),
                        "code: {code}, msg: {msg}"
                    )
                }
                other => panic!("code: {code}, unexpected error: {other:?}"),
            }
        }
    }

    #[test]
    fn float_methods_accept_bigints() {
        let result = run(
            "[1.5.+(99999999999999999999999), 1.5.-(99999999999999999999999), 1.5.*(99999999999999999999999), 1.5./(99999999999999999999999)]",
        );
        let arr = match &result.value {
            RValue::Array(arr) => arr.borrow().clone(),
            other => panic!("expected array, got {:?}", other),
        };
        let floats: Vec<f64> = arr
            .iter()
            .map(|v| match &v.value {
                RValue::Float(f) => *f,
                other => panic!("expected float, got {:?}", other),
            })
            .collect();
        assert!((floats[0] - 1e23).abs() < 1e10);
        assert!((floats[1] + 1e23).abs() < 1e10);
        assert!((floats[2] - 1.5e23).abs() < 1e11);
        assert!(floats[3] > 0.0 && floats[3] < 1e-22);
    }

    #[test]
    fn clamp_handles_bigints() {
        assert_eq!(
            run_number("99999999999999999999999.clamp(1, 10)"),
            BigInt::from(10)
        );
        assert_eq!(
            run_number("5.clamp(-99999999999999999999999, 99999999999999999999999)"),
            BigInt::from(5)
        );
        assert_eq!(
            run_number(
                "99999999999999999999999.clamp(99999999999999999999998, 99999999999999999999999)"
            ),
            parse(10, "99999999999999999999999")
        );

        match run_error(
            "99999999999999999999999.clamp(99999999999999999999999, 99999999999999999999998)",
        ) {
            mrubyedge::Error::ArgumentError(msg) => {
                assert!(msg.contains("min argument"), "{msg}")
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[cfg(feature = "ruby-compat")]
    mod compat {
        use super::*;
        use mrubyedge::compat;

        fn run_compat(code: &'static str) -> Rc<RObject> {
            let binary = mrbc_compile("bigint_compat", code);
            let mut rite = mrubyedge::rite::load(&binary).unwrap();
            let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
            compat::register(&mut vm).unwrap();
            vm.run().unwrap()
        }

        fn run_compat_error(code: &'static str) -> mrubyedge::Error {
            let binary = mrbc_compile("bigint_compat_err", code);
            let mut rite = mrubyedge::rite::load(&binary).unwrap();
            let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
            compat::register(&mut vm).unwrap();
            let err = vm.run().unwrap_err();
            *err.downcast::<mrubyedge::Error>().expect("a VM error")
        }

        fn compat_array(code: &'static str) -> Vec<Rc<RObject>> {
            match &run_compat(code).value {
                RValue::Array(arr) => arr.borrow().clone(),
                other => panic!("expected array, got {:?}", other),
            }
        }

        #[test]
        fn compat_layer_keeps_bigint_semantics() {
            let result = run_compat(
                r#"
a = 99999999999999999999999
b = a - 1
[a % 10, a > b, b < a, a.eql?(a), a.eql?(b), a.between?(b, a), a ** 2 > a, (2 ** 100) % 1000]
"#,
            );
            let arr = match &result.value {
                RValue::Array(arr) => arr.borrow().clone(),
                other => panic!("expected array, got {:?}", other),
            };
            let bools: Vec<bool> = arr[1..7]
                .iter()
                .map(|v| v.as_ref().try_into().unwrap())
                .collect();
            assert_eq!(bools, [true, true, true, false, true, true]);
            assert_eq!(i64::try_from(arr[0].as_ref()).unwrap(), 9);
            assert_eq!(i64::try_from(arr[7].as_ref()).unwrap(), 376);
        }

        #[test]
        fn compat_bigint_comparisons_agree_with_comparable() {
            let values = compat_array(
                "a = 2 ** 100; f = a.to_f; [a == f, a.between?(f, f), (a+1).between?(f, f)]",
            );
            let values: Vec<bool> = values
                .iter()
                .map(|v| v.as_ref().try_into().unwrap())
                .collect();
            assert_eq!(values, [true, true, false]);
        }

        #[test]
        fn compat_layer_keeps_bigint_hash_lookups() {
            let value = run_compat(
                r#"
a = 99999999999999999999999
b = 99999999999999999999999
h = { a => 5 }
h[b]
"#,
            );
            assert_eq!(i64::try_from(value.as_ref()).unwrap(), 5);
        }

        #[test]
        fn compat_predicates_and_succ_pred_accept_bigints() {
            let a = parse(10, "99999999999999999999999");
            let arr = compat_array(
                r#"
a = 99999999999999999999999
[a.even?, a.odd?, (a - 1).even?, a.succ, a.pred]
"#,
            );
            let bools: Vec<bool> = arr[..3]
                .iter()
                .map(|v| v.as_ref().try_into().unwrap())
                .collect();
            assert_eq!(bools, [false, true, true]);
            assert_eq!(value_to_bigint(&arr[3].value), &a + BigInt::from(1));
            assert_eq!(value_to_bigint(&arr[4].value), &a - BigInt::from(1));
        }

        #[test]
        fn compat_succ_and_pred_promote_at_i64_bounds() {
            let result = run_compat(
                r#"
m = (2 ** 62 - 1) * 2 + 1
m.succ
"#,
            );
            assert_eq!(value_to_bigint(&result.value), BigInt::from(1) << 63);

            let result = run_compat("((-2) * (2 ** 62)).pred");
            assert_eq!(
                value_to_bigint(&result.value),
                -(BigInt::from(1) << 63usize) - BigInt::from(1)
            );
        }

        #[test]
        fn compat_divmod_div_and_modulo_accept_bigints() {
            let a = parse(10, "99999999999999999999999");
            let q = &a / BigInt::from(10);
            let arr = compat_array(
                r#"
a = 99999999999999999999999
[a.divmod(10)[0], a.divmod(10)[1], a.div(10), a.modulo(10), (-a).modulo(10), a.divmod(-10)[1]]
"#,
            );
            let expected = [
                q.clone(),
                BigInt::from(9),
                q,
                BigInt::from(9),
                BigInt::from(1),
                BigInt::from(-1),
            ];
            for (got, exp) in arr.iter().zip(expected.iter()) {
                assert_eq!(&value_to_bigint(&got.value), exp);
            }
        }

        #[test]
        fn compat_pow_accepts_bigints() {
            let a = parse(10, "99999999999999999999999");
            let arr = compat_array(
                r#"
[2.pow(100), 2.pow(10, 1000), 3.pow(0), (99999999999999999999999).pow(2)]
"#,
            );
            let expected = [
                BigInt::from(2).pow(100),
                BigInt::from(24),
                BigInt::from(1),
                a.pow(2),
            ];
            for (got, exp) in arr.iter().zip(expected.iter()) {
                assert_eq!(&value_to_bigint(&got.value), exp);
            }

            match run_compat_error("99999999999999999999999.pow(2 ** 100)") {
                mrubyedge::Error::RangeError(msg) => {
                    assert!(msg.contains("exponent too large"), "{msg}")
                }
                other => panic!("unexpected error: {other:?}"),
            }
        }

        #[test]
        fn compat_modular_pow_accepts_bigint_exponents() {
            let arr = compat_array("[2.pow(2 ** 100, 7), 2.pow(2 ** 100 + 1, 7)]");
            assert_eq!(value_to_bigint(&arr[0].value), BigInt::from(2));
            assert_eq!(value_to_bigint(&arr[1].value), BigInt::from(4));
            assert!(matches!(
                run_compat_error("2.pow(2 ** 100, 0)"),
                mrubyedge::Error::ZeroDivisionError
            ));
        }

        #[test]
        fn compat_pow_with_negative_modulus_uses_truncated_remainders() {
            let arr = compat_array("[2.pow(3, -5), (-2).pow(3, -5)]");
            assert_eq!(value_to_bigint(&arr[0].value), BigInt::from(3));
            assert_eq!(value_to_bigint(&arr[1].value), BigInt::from(-3));
        }

        #[test]
        fn compat_huge_iteration_methods_report_range_errors() {
            for code in [
                "a = 99999999999999999999999; a.upto(a + 1) { |i| i }",
                "a = 99999999999999999999999; a.downto(a - 1) { |i| i }",
                "a = 99999999999999999999999; a.times { |i| i }",
            ] {
                match run_compat_error(code) {
                    mrubyedge::Error::RangeError(msg) => {
                        assert!(msg.contains("too large"), "code: {code}, msg: {msg}")
                    }
                    other => panic!("code: {code}, unexpected error: {other:?}"),
                }
            }
        }

        #[test]
        fn compat_integer_and_float_converters_accept_bigints() {
            let arr = compat_array(
                r#"
a = 99999999999999999999999
[Integer(a) == a, Float(2 ** 2000).infinite?]
"#,
            );
            let same: bool = arr[0].as_ref().try_into().unwrap();
            let infinite: bool = arr[1].as_ref().try_into().unwrap();
            assert!(same);
            assert!(infinite);
        }
    }
}

#[cfg(not(feature = "bigint"))]
mod disabled {
    use super::*;

    #[test]
    fn division_of_i64_min_by_minus_one_raises() {
        let binary = mrbc_compile("div_min", "x = (-2) * (2 ** 62); x / -1");
        let mut rite = mrubyedge::rite::load(&binary).unwrap();
        let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
        let err = vm.run().unwrap_err();
        assert!(matches!(
            err.downcast_ref::<mrubyedge::Error>(),
            Some(mrubyedge::Error::RangeError(_))
        ));
    }

    #[test]
    fn a_bigint_literal_requires_the_feature() {
        let binary = mrbc_compile("bigint_off", "99999999999999999999999");
        let mut rite = mrubyedge::rite::load(&binary).unwrap();
        let err = match mrubyedge::yamrb::vm::VM::try_open(&mut rite) {
            Ok(_) => panic!("big integer literal loaded without the feature"),
            Err(err) => err,
        };
        assert!(
            format!("{:?}", err).contains("bigint"),
            "unexpected error: {:?}",
            err
        );
    }

    #[test]
    fn open_reports_the_load_error_on_every_run() {
        let binary = mrbc_compile("bigint_off_run", "99999999999999999999999");
        let mut rite = mrubyedge::rite::load(&binary).unwrap();
        let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
        for _ in 0..2 {
            assert!(matches!(vm.run(), Err(err) if err.to_string().contains("bigint")));
        }
    }
}
