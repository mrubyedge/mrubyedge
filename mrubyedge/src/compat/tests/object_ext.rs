// Tests for the compat Object/Kernel additions.

use super::{as_bool, as_f64, as_i64, as_str, as_vec, eval_err, eval_ok, vm};

#[test]
fn instance_variable_get_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class P
           def initialize
             @hp = 30
           end
         end
         [P.new.instance_variable_get('@hp'), P.new.instance_variable_get(:@hp), P.new.instance_variable_get('@nope').nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 30);
    assert_eq!(as_i64(&v[1]), 30);
    assert!(as_bool(&v[2]));
}

#[test]
fn instance_variable_set_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "o = Object.new
         o.instance_variable_set(:@score, 99)
         [o.instance_variable_get('@score'), o.instance_variable_set(:x, 5), o.instance_variable_get(:x)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 99);
    assert_eq!(as_i64(&v[1]), 5);
    assert_eq!(as_i64(&v[2]), 5);
    let msg = eval_err(&mut super::vm(), "5.instance_variable_set(:@x, 1)");
    assert!(
        msg.contains("FrozenError") && msg.contains("Integer"),
        "{msg}"
    );
    let msg = eval_err(&mut super::vm(), "true.instance_variable_set(:@x, 1)");
    assert!(
        msg.contains("FrozenError") && msg.contains("TrueClass"),
        "{msg}"
    );
}

#[test]
fn instance_variable_defined_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class P
           def initialize
             @hp = 1
           end
         end
         p = P.new
         [p.instance_variable_defined?(:@hp), p.instance_variable_defined?('@hp'), p.instance_variable_defined?(:@nope)]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(as_bool(&v[1]));
    assert!(!as_bool(&v[2]));
}

#[test]
fn instance_variables_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class P
           def initialize
             @hp = 1
             @mp = 2
           end
         end
         names = P.new.instance_variables.map { |s| s.to_s }.sort
         [names.join(','), Object.new.instance_variables.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "@hp,@mp");
    assert_eq!(as_i64(&v[1]), 0);
}

#[test]
fn tap_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "side = []
         out = [1, 2].tap { |a| side.push(a.size) }
         [side[0], out.size, out[0]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 2);
    assert_eq!(as_i64(&v[1]), 2);
    assert_eq!(as_i64(&v[2]), 1);
    let r = eval_ok(&mut vm, "[1].tap { |a| break 'stop' }");
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "[1].tap");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn then_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[3].then { |a| a[0] * 4 }");
    assert_eq!(as_i64(&r), 12);
    let r = eval_ok(&mut vm, "[1].then { |a| break 'stop' }");
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "[1].then");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn yield_self_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "'ab'.yield_self { |s| s.upcase }");
    assert_eq!(as_str(&r), "AB");
}

#[test]
fn send_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['ab'.send(:upcase), 'ab'.send(:+, 'c'), [1, 2].send(:map) { |x| x * 3 }.join(',')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "AB");
    assert_eq!(as_str(&v[1]), "abc");
    assert_eq!(as_str(&v[2]), "3,6");
}

#[test]
fn __send___works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "'ab'.__send__(:upcase)");
    assert_eq!(as_str(&r), "AB");
    let msg = eval_err(&mut super::vm(), "1.send");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn eql_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[1.eql?(1), 1.eql?(2), 'a'.eql?('a'), 'a'.eql?('b'), [1].eql?([1])]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(as_bool(&v[2]));
    assert!(!as_bool(&v[3]));
    assert!(as_bool(&v[4]));
    let msg = eval_err(&mut super::vm(), "1.eql?");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn hash_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = Object.new
         [a.hash == a.hash, 5.hash == 5.hash, 5.hash != 6.hash, a.hash.is_a?(Integer)]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(as_bool(&v[1]));
    assert!(as_bool(&v[2]));
    assert!(as_bool(&v[3]));
}

#[test]
fn freeze_and_frozen_work() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "o = Object.new
         r = o.freeze
         [r.object_id == o.object_id, o.frozen?, 1.frozen?]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(!as_bool(&v[2]));
}

#[test]
fn print_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "print");
    assert!(r.is_nil());
    let r = eval_ok(&mut vm, "print('x', 1, '\\n')");
    assert!(r.is_nil());
}

#[test]
fn kernel_integer_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[Integer('42'), Integer(' 7 '), Integer(3.9), Integer(7)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 42);
    assert_eq!(as_i64(&v[1]), 7);
    assert_eq!(as_i64(&v[2]), 3);
    assert_eq!(as_i64(&v[3]), 7);
    let msg = eval_err(&mut super::vm(), "Integer('zz')");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let msg = eval_err(&mut super::vm(), "Integer()");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn kernel_float_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[Float('2.5'), Float(3), Float(1.5)]");
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), 2.5);
    assert_eq!(as_f64(&v[1]), 3.0);
    assert_eq!(as_f64(&v[2]), 1.5);
    let msg = eval_err(&mut super::vm(), "Float('zz')");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn kernel_string_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[String(77), String('a'), String(nil)]");
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "77");
    assert_eq!(as_str(&v[1]), "a");
    assert_eq!(as_str(&v[2]), "");
    let msg = eval_err(&mut super::vm(), "String()");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn class_less_than_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class A; end
         class B < A; end
         [B.send(:<, A), A.send(:<, B), B.send(:<, B)]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(!as_bool(&v[2]));
}

#[test]
fn class_less_equal_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class A; end
         class B < A; end
         [B.send(:<=, A), B.send(:<=, B), A.send(:<=, B)]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(as_bool(&v[1]));
    assert!(!as_bool(&v[2]));
}

#[test]
fn class_greater_than_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class A; end
         class B < A; end
         [A.send(:>, B), B.send(:>, A)]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
}

#[test]
fn class_greater_equal_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class A; end
         class B < A; end
         [A.send(:>=, B), A.send(:>=, A), B.send(:>=, A)]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(as_bool(&v[1]));
    assert!(!as_bool(&v[2]));
    let msg = eval_err(&mut super::vm(), "Object.send(:<, 1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn class_name_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "class Named; end\nNamed.name");
    assert_eq!(as_str(&r), "Named");
    let r = eval_ok(&mut vm, "Integer.name");
    assert_eq!(as_str(&r), "Integer");
}

#[test]
fn class_spaceship_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class A; end
         class B < A; end
         (B <=> A) + (A <=> B) * 10 + (B <=> B) * 100",
    );
    assert_eq!(as_i64(&r), -1 + 10 + 0);
}
