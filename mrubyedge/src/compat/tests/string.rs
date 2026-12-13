// Tests for the compat String additions.

use super::{as_bool, as_i64, as_str, as_vec, eval_ok, vm};

#[test]
fn reverse_works() {
    let mut vm = vm();
    assert_eq!(as_str(&eval_ok(&mut vm, "'abc'.reverse")), "cba");
    assert_eq!(as_str(&eval_ok(&mut vm, "'héllo'.reverse")), "olléh");
    assert_eq!(as_str(&eval_ok(&mut vm, "''.reverse")), "");
}

#[test]
fn capitalize_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['hELLO'.capitalize, ''.capitalize, 'a'.capitalize]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "Hello");
    assert_eq!(as_str(&v[1]), "");
    assert_eq!(as_str(&v[2]), "A");
}

#[test]
fn swapcase_works() {
    let mut vm = vm();
    assert_eq!(as_str(&eval_ok(&mut vm, "'hELLO'.swapcase")), "Hello");
    assert_eq!(as_str(&eval_ok(&mut vm, "'AbC'.swapcase")), "aBc");
}

#[test]
fn chop_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "['hi!'.chop, \"x\\r\\n\".chop, 'a'.chop, ''.chop]");
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "hi");
    assert_eq!(as_str(&v[1]), "x");
    assert_eq!(as_str(&v[2]), "");
    assert_eq!(as_str(&v[3]), "");
}

#[test]
fn casecmp_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['abc'.casecmp('ABC'), 'abc'.casecmp('abd'), 'zz'.casecmp('aa'), 'a'.casecmp(1).nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 0);
    assert_eq!(as_i64(&v[1]), -1);
    assert_eq!(as_i64(&v[2]), 1);
    assert!(as_bool(&v[3]));
}

#[test]
fn casecmp_p_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['abc'.casecmp?('ABC'), 'abc'.casecmp?('ABD'), 'a'.casecmp?(1).nil?]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(as_bool(&v[2]));
}

#[test]
fn succ_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['az'.succ, 'z'.succ, 'Z'.succ, '9'.succ, 'a9'.succ, ''.succ]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "ba");
    assert_eq!(as_str(&v[1]), "aa");
    assert_eq!(as_str(&v[2]), "AA");
    assert_eq!(as_str(&v[3]), "10");
    assert_eq!(as_str(&v[4]), "b0");
    assert_eq!(as_str(&v[5]), "");
}
