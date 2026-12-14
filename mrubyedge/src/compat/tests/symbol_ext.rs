// Tests for the compat Symbol additions.

use super::{as_bool, as_i64, as_str, as_vec, eval_ok, vm};

#[test]
fn length_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[:hello.length, :a.length]");
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 5);
    assert_eq!(as_i64(&v[1]), 1);
}

#[test]
fn size_works() {
    let mut vm = vm();
    assert_eq!(as_i64(&eval_ok(&mut vm, ":hello.size")), 5);
}

#[test]
fn upcase_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[:hello.upcase.to_s, :Hello.upcase.to_s]");
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "HELLO");
    assert_eq!(as_str(&v[1]), "HELLO");
}

#[test]
fn downcase_works() {
    let mut vm = vm();
    assert_eq!(as_str(&eval_ok(&mut vm, ":Hello.downcase.to_s")), "hello");
}

#[test]
fn capitalize_works() {
    let mut vm = vm();
    assert_eq!(as_str(&eval_ok(&mut vm, ":hello.capitalize.to_s")), "Hello");
    assert_eq!(as_str(&eval_ok(&mut vm, ":hELLO.capitalize.to_s")), "Hello");
}

#[test]
fn swapcase_works() {
    let mut vm = vm();
    assert_eq!(as_str(&eval_ok(&mut vm, ":hELLO.swapcase.to_s")), "Hello");
}

#[test]
fn succ_works() {
    let mut vm = vm();
    assert_eq!(as_str(&eval_ok(&mut vm, ":az.succ.to_s")), "ba");
}

#[test]
fn empty_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[:abc.empty?, :\"\".empty?]");
    let v = as_vec(&r);
    assert!(!as_bool(&v[0]));
    assert!(as_bool(&v[1]));
}

#[test]
fn aref_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[:abc[0], :abc[1], :abc[-1], :abc[0, 2], :abc[9].nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "a");
    assert_eq!(as_str(&v[1]), "b");
    assert_eq!(as_str(&v[2]), "c");
    assert_eq!(as_str(&v[3]), "ab");
    assert!(as_bool(&v[4]));
}

#[test]
fn spaceship_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[:abc <=> :abd, :zz <=> :aa, :abc <=> :abc, (:a <=> 'a').nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), -1);
    assert_eq!(as_i64(&v[1]), 1);
    assert_eq!(as_i64(&v[2]), 0);
    assert!(as_bool(&v[3]));
}

#[test]
fn casecmp_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[:abc.casecmp(:ABC), :abc.casecmp(:abd), :a.casecmp('a').nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 0);
    assert_eq!(as_i64(&v[1]), -1);
    assert!(as_bool(&v[2]));
}

#[test]
fn between_works() {
    let mut vm = vm();
    assert!(as_bool(&eval_ok(&mut vm, ":m.between?(:a, :z)")));
    assert!(!as_bool(&eval_ok(&mut vm, ":\"0\".between?(:a, :z)",)));
}
