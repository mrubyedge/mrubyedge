// Tests for the compat Proc additions.

use super::{as_bool, as_i64, as_str, as_vec, eval_ok, vm};

#[test]
fn triple_equal_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "doubler = ->(x) { x * 2 }
         [doubler === 21, doubler.call(5)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 42);
    assert_eq!(as_i64(&v[1]), 10);
}

#[test]
fn to_proc_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "p = proc { |x| x + 1 }
         [p.to_proc.object_id == p.object_id, p.to_proc.call(1)]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert_eq!(as_i64(&v[1]), 2);
}

#[test]
fn arity_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "proc { |x| x }.arity");
    assert_eq!(as_i64(&r), -1);
    let r = eval_ok(&mut vm, ":upcase.to_proc.arity");
    assert_eq!(as_i64(&r), -1);
    let r = eval_ok(&mut vm, "proc { |x| x }.to_proc.call('a')");
    assert_eq!(as_str(&r), "a");
}
