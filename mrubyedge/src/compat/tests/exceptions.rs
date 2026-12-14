// Tests for the compat Exception additions.

use super::{as_bool, as_i64, as_str, as_vec, eval_ok, vm};

#[test]
fn new_exception_classes_are_standard_errors() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[KeyError.ancestors.include?(StandardError),
          IndexError.ancestors.include?(StandardError),
          StopIteration.ancestors.include?(StandardError),
          IOError.ancestors.include?(StandardError)]",
    );
    let v = as_vec(&r);
    assert_eq!(v.len(), 4);
    for (i, x) in v.iter().enumerate() {
        assert!(as_bool(x), "class {i}");
    }
}

#[test]
fn new_exception_classes_rescue_by_name() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "out = []
         begin
           raise KeyError, 'missing'
         rescue KeyError => e
           out.push(e.message)
         end
         begin
           raise IndexError, 'idx'
         rescue IndexError => e
           out.push(e.message)
         end
         begin
           raise StopIteration, 'stop'
         rescue StopIteration => e
           out.push(e.message)
         end
         begin
           raise IOError, 'io'
         rescue IOError => e
           out.push(e.message)
         end
         out",
    );
    let got: Vec<String> = as_vec(&r).iter().map(as_str).collect();
    assert_eq!(got, vec!["missing", "idx", "stop", "io"]);
}

#[test]
fn exception_initialize_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "e = RuntimeError.new('first')
         e.initialize('second')
         [e.message, StandardError.new('plain').message]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "second");
    assert_eq!(as_str(&v[1]), "plain");
}

#[test]
fn exception_message_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "RuntimeError.new('boom').message");
    assert_eq!(as_str(&r), "boom");
    let r = eval_ok(
        &mut vm,
        "begin
           raise 'raised'
         rescue => e
           e.message
         end",
    );
    assert_eq!(as_str(&r), "raised");
}

#[test]
fn exception_to_s_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "RuntimeError.new('boom').to_s");
    assert_eq!(as_str(&r), "boom");
}

#[test]
fn exception_inspect_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "RuntimeError.new('oops').inspect");
    assert_eq!(as_str(&r), "#<RuntimeError: oops>");
    let r = eval_ok(&mut vm, "KeyError.new('gone').inspect");
    assert_eq!(as_str(&r), "#<KeyError: gone>");
}

#[test]
fn new_uses_default_message_and_stringifies_arguments() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[RuntimeError.new.message, RuntimeError.new(42).message]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "RuntimeError");
    assert_eq!(as_str(&v[1]), "42");
}

#[test]
fn exception_instance_raise_keeps_class_and_message() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class AppError < StandardError; end
         begin
           raise AppError.new('bad input')
         rescue AppError => e
           [e.class == AppError, e.message]
         end",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert_eq!(as_str(&v[1]), "bad input");
}

#[test]
fn exception_new_of_plain_class_still_allocates_instances() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class Thing; def initialize(v); @v = v; end; def v; @v; end; end
         t = Thing.new(3)
         [t.class == Thing, t.v, Object.new.class == Object]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert_eq!(as_i64(&v[1]), 3);
    assert!(as_bool(&v[2]));
}
