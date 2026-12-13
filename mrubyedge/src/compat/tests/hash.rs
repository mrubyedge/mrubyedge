// Tests for the compat Hash additions.

use super::{as_bool, as_i64, as_str, as_vec, eval_err, eval_ok, vm};

#[test]
fn fetch_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1}
         [h.fetch('a'), h.fetch('z', 9), h.fetch('q') { |k| k.upcase }]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert_eq!(as_i64(&v[1]), 9);
    assert_eq!(as_str(&v[2]), "Q");
    let r = eval_ok(&mut vm, "{'a' => 1}.fetch('q') { |k| break 'gone' }");
    assert_eq!(as_str(&r), "gone");
}

#[test]
fn fetch_missing_raises_key_error() {
    let msg = eval_err(&mut super::vm(), "{'a' => 1}.fetch('zz')");
    assert!(msg.contains("KeyError"), "{msg}");
    assert!(msg.contains("zz"), "{msg}");
    let msg = eval_err(&mut super::vm(), "{}.fetch(:k)");
    assert!(msg.contains("KeyError"), "{msg}");
}

#[test]
fn key_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1}
         [h.key?('a'), h.key?('nope'), h.has_key?('a')]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(as_bool(&v[2]));
}

#[test]
fn member_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "{a: 1}.member?(:a)");
    assert!(as_bool(&r));
    let r = eval_ok(&mut vm, "{a: 1}.member?(:b)");
    assert!(!as_bool(&r));
}

#[test]
fn value_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1}
         [h.value?(1), h.value?(2), h.has_value?(1)]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(as_bool(&v[2]));
}

#[test]
fn dig_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => [1, {'k' => 5}]}
         [h.dig('a', 0), h.dig('a', 1, 'k'), h.dig('zz').nil?, h.dig('a', 9).nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert_eq!(as_i64(&v[1]), 5);
    assert!(as_bool(&v[2]));
    assert!(as_bool(&v[3]));
}

#[test]
fn values_at_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1}
         v = h.values_at('a', 'nope')
         [v[0], v[1].nil?, h.values_at.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert!(as_bool(&v[1]));
    assert_eq!(as_i64(&v[2]), 0);
}

#[test]
fn transform_values_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1, 'b' => 2}
         t = h.transform_values { |x| x * 10 }
         [t['a'], t['b'], h['a'], t.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 10);
    assert_eq!(as_i64(&v[1]), 20);
    assert_eq!(as_i64(&v[2]), 1);
    assert_eq!(as_i64(&v[3]), 2);
    let r = eval_ok(
        &mut vm,
        "{'a' => 1, 'b' => 2}.transform_values { |x| break 'stop' if x == 2; x }",
    );
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "{}.transform_values");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn transform_keys_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1, 'b' => 2}
         t = h.transform_keys { |k| k.upcase }
         [t['A'], t['B'], h['a'], t.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert_eq!(as_i64(&v[1]), 2);
    assert_eq!(as_i64(&v[2]), 1);
    assert_eq!(as_i64(&v[3]), 2);
    let r = eval_ok(&mut vm, "{'a' => 1}.transform_keys { |k| break 'stop' }");
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "{}.transform_keys");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn invert_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "inv = {'a' => 7, 'b' => 8}.invert\n[inv[7], inv[8]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "a");
    assert_eq!(as_str(&v[1]), "b");
}

#[test]
fn store_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {}
         r = h.store('x', 3)
         [h['x'], r]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 3);
    assert_eq!(as_i64(&v[1]), 3);
    let msg = eval_err(&mut super::vm(), "{}.store('x')");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn each_pair_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1, 'b' => 2}
         acc = []
         ret = h.each_pair { |k, v| acc.push(k + v.to_s) }
         [acc.sort.join(','), ret.object_id == h.object_id]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "a1,b2");
    assert!(as_bool(&v[1]));
}

#[test]
fn merge_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = {'x' => 1}
         b = a.merge({'y' => 2})
         c = a.merge!({'x' => 9})
         m = {'x' => 1}.merge({'x' => 10}) { |k, o, n| o + n }
         [b['x'], b['y'], c['x'], m['x'], a['x']]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert_eq!(as_i64(&v[1]), 2);
    assert_eq!(as_i64(&v[2]), 9);
    assert_eq!(as_i64(&v[3]), 11);
    assert_eq!(as_i64(&v[4]), 9);
    let r = eval_ok(
        &mut vm,
        "{'x' => 1}.merge({'x' => 2}) { |k, o, n| break 'stop' }",
    );
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "{}.merge(1)");
    assert!(
        msg.contains("ArgumentError") || msg.contains("TypeMismatch"),
        "{msg}"
    );
}

#[test]
fn merge_bang_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'x' => 1}
         r = h.merge!({'y' => 2})
         [h['y'], r.object_id == h.object_id, h.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 2);
    assert!(as_bool(&v[1]));
    assert_eq!(as_i64(&v[2]), 2);
}

#[test]
fn keep_if_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1, 'bb' => 2, 'c' => 3}
         r = h.keep_if { |k, v| k.size == 1 }
         [r.object_id == h.object_id, r.size, r['bb'].nil?, r['a']]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert_eq!(as_i64(&v[1]), 2);
    assert!(as_bool(&v[2]));
    assert_eq!(as_i64(&v[3]), 1);
    let r = eval_ok(&mut vm, "{a: 1}.keep_if { |k, v| break 'stop' }");
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "{}.keep_if");
    assert!(msg.contains("ArgumentError"), "{msg}");
}
