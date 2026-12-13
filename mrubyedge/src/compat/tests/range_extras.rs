// Tests for the compat Range additions.

use super::{as_bool, as_i64, as_str, as_vec, eval_err, eval_ok, vm};

#[test]
fn begin_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "(2..7).begin");
    assert_eq!(as_i64(&r), 2);
}

#[test]
fn first_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "r = (10..20)
         f = r.first(3)
         [r.first, f[0], f[2], f.size, (1...3).first, r.first(0).size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 10);
    assert_eq!(as_i64(&v[1]), 10);
    assert_eq!(as_i64(&v[2]), 12);
    assert_eq!(as_i64(&v[3]), 3);
    assert_eq!(as_i64(&v[4]), 1);
    assert_eq!(as_i64(&v[5]), 0);
    let msg = eval_err(&mut super::vm(), "(1..3).first(-1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn end_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "(2..7).end");
    assert_eq!(as_i64(&r), 7);
}

#[test]
fn last_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "e = (1...5).last(3)
         c = (5..10).last(100)
         [e.join(','), c.join(','), (1...5).last, (1..3).last(0).size, (5..1).last(2).size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "2,3,4");
    assert_eq!(as_str(&v[1]), "5,6,7,8,9,10");
    assert_eq!(as_i64(&v[2]), 5);
    assert_eq!(as_i64(&v[3]), 0);
    assert_eq!(as_i64(&v[4]), 0);
    let msg = eval_err(&mut super::vm(), "(1..3).last(-1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn exclude_end_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[(1..3).exclude_end?, (1...3).exclude_end?]");
    let v = as_vec(&r);
    assert!(!as_bool(&v[0]));
    assert!(as_bool(&v[1]));
}

#[test]
fn cover_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[(1...5).cover?(5), (1..5).cover?(5), (1..5).cover?(0), (1..5).cover?(3), (1.5..2.5).cover?(2.0), (1..5).cover?('x')]",
    );
    let v = as_vec(&r);
    assert!(!as_bool(&v[0]));
    assert!(as_bool(&v[1]));
    assert!(!as_bool(&v[2]));
    assert!(as_bool(&v[3]));
    assert!(as_bool(&v[4]));
    assert!(!as_bool(&v[5]));
    let msg = eval_err(&mut super::vm(), "(1..2).cover?");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn triple_equal_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "classify = lambda do |n|
           case n
           when 1..3 then 'low'
           when 4..6 then 'mid'
           else 'high'
           end
         end
         [classify.call(2), classify.call(5), classify.call(9), (1..5) === 3, (1...3) === 3]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "low");
    assert_eq!(as_str(&v[1]), "mid");
    assert_eq!(as_str(&v[2]), "high");
    assert!(as_bool(&v[3]));
    assert!(!as_bool(&v[4]));
}

#[test]
fn size_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[(2..7).size, (2...7).size, (5..1).size, (0..10).size(3)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 6);
    assert_eq!(as_i64(&v[1]), 5);
    assert_eq!(as_i64(&v[2]), 0);
    assert_eq!(as_i64(&v[3]), 4);
    let msg = eval_err(&mut super::vm(), "(0..10).size(0)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn step_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "out = []
         (0..10).step(3) { |i| out.push(i) }
         e = []
         (0...4).step(2) { |i| e.push(i) }
         out.join(',') + '|' + e.join(',')",
    );
    assert_eq!(as_str(&r), "0,3,6,9|0,2");
    let r = eval_ok(&mut vm, "(0..10).step(3) { |i| break i if i == 6 }");
    assert_eq!(as_i64(&r), 6);
    let msg = eval_err(&mut super::vm(), "(0..3).step(0) { |i| }");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let msg = eval_err(&mut super::vm(), "(0..3).step");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let r = eval_ok(
        &mut vm,
        "out = []
         a = (2 ** 62 - 1) * 2 + 1
         (a..a).step(2) { |i| out.push(i) }
         out.size",
    );
    assert_eq!(as_i64(&r), 1);
}
