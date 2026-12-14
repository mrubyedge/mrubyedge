// Tests for the compat Enumerable additions.

use super::{as_bool, as_i64, as_str, as_vec, eval_err, eval_ok, vm};

#[test]
fn reject_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [1, 2, 3, 4]
         a.reject { |x| x.even? }.join(',')",
    );
    assert_eq!(as_str(&r), "1,3");
    let r = eval_ok(&mut vm, "(1..5).reject { |x| x > 3 }.join(',')");
    assert_eq!(as_str(&r), "1,2,3");
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].reject { |x| break 'stop' if x == 2; false }",
    );
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "[1].reject");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn filter_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "(1..10).filter { |x| x.even? }.join(',')");
    assert_eq!(as_str(&r), "2,4,6,8,10");
}

#[test]
fn none_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[2, 4].none? { |x| x.odd? }");
    assert!(as_bool(&r));
    let r = eval_ok(&mut vm, "[2, 5].none? { |x| x.odd? }");
    assert!(!as_bool(&r));
    let r = eval_ok(&mut vm, "[].none? { |x| true }");
    assert!(as_bool(&r));
    let r = eval_ok(&mut vm, "[1, 2].none? { |x| break 'stop' if x == 2; true }");
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "[1].none?");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn one_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[2, 4, 5].one? { |x| x.odd? }");
    assert!(as_bool(&r));
    let r = eval_ok(&mut vm, "[2, 3, 5].one? { |x| x.odd? }");
    assert!(!as_bool(&r));
    let r = eval_ok(&mut vm, "[2, 4].one? { |x| x.odd? }");
    assert!(!as_bool(&r));
    let r = eval_ok(&mut vm, "[1, 2].one? { |x| break 'stop' if x == 2; true }");
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn flat_map_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[1, 2].flat_map { |x| [x, -x] }.join(',')");
    assert_eq!(as_str(&r), "1,-1,2,-2");
    let r = eval_ok(&mut vm, "[1, 2].flat_map { |x| x * 2 }.join(',')");
    assert_eq!(as_str(&r), "2,4");
    let r = eval_ok(
        &mut vm,
        "[1, 2].flat_map { |x| break 'stop' if x == 2; [x] }",
    );
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn filter_map_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3, 4].filter_map { |x| x * 3 if x > 2 }.join(',')",
    );
    assert_eq!(as_str(&r), "9,12");
    let r = eval_ok(
        &mut vm,
        "[1, 2].filter_map { |x| break 'stop' if x == 2; x }",
    );
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn group_by_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "g = (1..6).group_by { |x| x % 2 }
         [g[0].size, g[1][0], g[1][2]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 3);
    assert_eq!(as_i64(&v[1]), 1);
    assert_eq!(as_i64(&v[2]), 5);
    let r = eval_ok(&mut vm, "[1, 2].group_by { |x| break 'stop' if x == 2; x }");
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn max_by_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "w = ['gold', 'silver', 'bronze']
         w.max_by { |x| x.size }",
    );
    assert_eq!(as_str(&r), "silver");
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].max_by { |x| break 'stop' if x == 2; x }",
    );
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn min_by_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "w = ['gold', 'silver', 'bronze']
         w.min_by { |x| x.size }",
    );
    assert_eq!(as_str(&r), "gold");
    let r = eval_ok(&mut vm, "[].min_by { |x| x }.nil?");
    assert!(as_bool(&r));
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].min_by { |x| break 'stop' if x == 2; x }",
    );
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn partition_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "p = [2, 4, 5].partition { |x| x.even? }
         [p[0].join(','), p[1].join(','), p.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "2,4");
    assert_eq!(as_str(&v[1]), "5");
    assert_eq!(as_i64(&v[2]), 2);
    let r = eval_ok(
        &mut vm,
        "[1, 2].partition { |x| break 'stop' if x == 2; true }",
    );
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn each_slice_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "sl = []
         ret = (1..6).each_slice(2) { |s| sl.push(s.join(',')) }
         [sl.join('|'), ret == (1..6)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "1,2|3,4|5,6");
    assert!(as_bool(&v[1]));
    let r = eval_ok(&mut vm, "(1..3).each_slice(5) { |s| break s.size }");
    assert_eq!(as_i64(&r), 3);
    let msg = eval_err(&mut super::vm(), "[1].each_slice(0) { |s| }");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let msg = eval_err(&mut super::vm(), "[1].each_slice { |s| }");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn each_cons_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "cs = []
         (1..4).each_cons(2) { |s| cs.push(s.join(',')) }
         cs.join('|')",
    );
    assert_eq!(as_str(&r), "1,2|2,3|3,4");
    let r = eval_ok(&mut vm, "[1].each_cons(2) { |s| s.size }");
    assert_eq!(as_vec(&r).len(), 1);
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].each_cons(2) { |s| break s[0] if s[1] == 3 }",
    );
    assert_eq!(as_i64(&r), 2);
    let msg = eval_err(&mut super::vm(), "[1].each_cons(-1) { |s| }");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn tally_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "t = ['a', 'b', 'a'].tally
         [t['a'], t['b'], t.size, [].tally.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 2);
    assert_eq!(as_i64(&v[1]), 1);
    assert_eq!(as_i64(&v[2]), 2);
    assert_eq!(as_i64(&v[3]), 0);
}

#[test]
fn take_while_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "rng = (1..10)
         [rng.take_while { |x| x < 4 }.join(','), [1, 2, 3].take_while { |x| x < 2 }.join(',')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "1,2,3");
    assert_eq!(as_str(&v[1]), "1");
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].take_while { |x| break 'stop' if x == 2; true }",
    );
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn drop_while_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "rng = (1..10)
         [rng.drop_while { |x| x < 4 }.join(','), [1, 2, 3].drop_while { |x| false }.join(',')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "4,5,6,7,8,9,10");
    assert_eq!(as_str(&v[1]), "1,2,3");
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].drop_while { |x| break 'stop' if x == 2; true }",
    );
    assert_eq!(as_str(&r), "stop");
}

#[test]
fn hash_yields_pairs() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "h = {'a' => 1, 'bb' => 2}
         mx = h.max_by { |k, v| v }
         rj = h.reject { |k, v| v == 1 }
         [mx[0], mx[1], rj.size, h.partition { |k, v| v == 1 }[0].size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "bb");
    assert_eq!(as_i64(&v[1]), 2);
    assert_eq!(as_i64(&v[2]), 1);
    assert_eq!(as_i64(&v[3]), 1);
}

#[test]
fn custom_to_a_receiver_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class Bag
           include Enumerable
           def to_a
             [3, 1, 2]
           end
         end
         Bag.new.reject { |x| x == 1 }.join(',')",
    );
    assert_eq!(as_str(&r), "3,2");
}
