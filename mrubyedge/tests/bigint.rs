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
}

#[cfg(not(feature = "bigint"))]
mod disabled {
    use super::*;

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
    fn open_defers_the_load_error_to_run() {
        let binary = mrbc_compile("bigint_off_run", "99999999999999999999999");
        let mut rite = mrubyedge::rite::load(&binary).unwrap();
        let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
        let err = vm.run().unwrap_err();
        assert!(err.to_string().contains("bigint"));
    }
}
