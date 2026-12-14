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
