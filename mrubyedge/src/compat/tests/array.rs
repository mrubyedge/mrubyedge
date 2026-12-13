// Tests for the compat Array additions.

use super::{as_bool, as_i64, as_str, as_vec, eval_err, eval_ok, vm};

#[test]
fn index_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [10, 20, 30]
         [a.index(20), a.index(99).nil?, a.index { |x| x > 15 }, a.index { |x| false }.nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert!(as_bool(&v[1]));
    assert_eq!(as_i64(&v[2]), 1);
    assert!(as_bool(&v[3]));
    assert_eq!(as_str(&eval_ok(&mut vm, "[].index(1).inspect")), "nil");
    let msg = eval_err(&mut vm, "[1].index");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn find_index_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[1, 2, 3].find_index(3).to_s");
    assert_eq!(as_str(&r), "2");
    let r = eval_ok(&mut vm, "[1, 2, 3].find_index { |x| x.even? }");
    assert_eq!(as_i64(&r), 1);
}

#[test]
fn rindex_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [5, 1, 5, 2]
         [a.rindex(5), a.rindex { |x| x < 3 }, a.rindex(9).nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 2);
    assert_eq!(as_i64(&v[1]), 3);
    assert!(as_bool(&v[2]));
    let msg = eval_err(&mut vm, "[1].rindex");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn take_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [1, 2, 3, 4]
         [a.take(2)[0], a.take(2).size, a.take(9).size, a.take(0).size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 1);
    assert_eq!(as_i64(&v[1]), 2);
    assert_eq!(as_i64(&v[2]), 4);
    assert_eq!(as_i64(&v[3]), 0);
    let msg = eval_err(&mut vm, "[1].take(-1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn drop_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [1, 2, 3, 4]
         [a.drop(2)[0], a.drop(2).size, a.drop(9).size, a.drop(0).size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 3);
    assert_eq!(as_i64(&v[1]), 2);
    assert_eq!(as_i64(&v[2]), 0);
    assert_eq!(as_i64(&v[3]), 4);
    let msg = eval_err(&mut vm, "[1].drop(-1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn values_at_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [10, 20, 30]
         v = a.values_at(0, 2, -1, 9)
         [v[0], v[1], v[2], v[3].nil?]",
    );
    let got = as_vec(&r);
    assert_eq!(as_i64(&got[0]), 10);
    assert_eq!(as_i64(&got[1]), 30);
    assert_eq!(as_i64(&got[2]), 30);
    assert!(as_bool(&got[3]));
    assert_eq!(as_vec(&eval_ok(&mut vm, "[1].values_at")).len(), 0);
}

#[test]
fn dig_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "n = [[1, [2, 3]], []]
         [n.dig(0, 1, 1), n.dig(5).nil?, n.dig(0, 5).nil?, n.dig(1, 7).nil?, n.dig(-2, 0)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 3);
    assert!(as_bool(&v[1]));
    assert!(as_bool(&v[2]));
    assert!(as_bool(&v[3]));
    assert_eq!(as_i64(&v[4]), 1);
}

#[test]
fn index_block_break_returns_value() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].index { |x| break 'stop' if x == 2; false }",
    );
    assert_eq!(as_str(&r), "stop");
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].rindex { |x| break 'back' if x == 2; false }",
    );
    assert_eq!(as_str(&r), "back");
}

#[test]
fn reverse_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [1, 2, 3]\nb = a.reverse\n[b.join(','), a.join(',')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "3,2,1");
    assert_eq!(as_str(&v[1]), "1,2,3");
}

#[test]
fn rotate_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [1, 2, 3, 4]
         [a.rotate.join(','), a.rotate(2).join(','), a.rotate(-1).join(','), a.rotate(9).join(','), [].rotate.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "2,3,4,1");
    assert_eq!(as_str(&v[1]), "3,4,1,2");
    assert_eq!(as_str(&v[2]), "4,1,2,3");
    assert_eq!(as_str(&v[3]), "2,3,4,1");
    assert_eq!(as_i64(&v[4]), 0);
}

#[test]
fn reject_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [1, 2, 3, 4, 5, 6]
         b = a.reject { |x| x % 2 == 0 }
         c = a.reject { |x| false }
         [b.join(','), c.size, a.size]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "1,3,5");
    assert_eq!(as_i64(&v[1]), 6);
    assert_eq!(as_i64(&v[2]), 6);
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].reject { |x| break 'stop' if x == 2; false }",
    );
    assert_eq!(as_str(&r), "stop");
    let msg = eval_err(&mut super::vm(), "[1].reject");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn product_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "p = [1, 2].product([3, 4])
         solo = [7].product
         [p.size, p[0].join(','), p[3].join(','), solo.size, solo[0][0]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 4);
    assert_eq!(as_str(&v[1]), "1,3");
    assert_eq!(as_str(&v[2]), "2,4");
    assert_eq!(as_i64(&v[3]), 1);
    assert_eq!(as_i64(&v[4]), 7);
    let msg = eval_err(&mut vm, "[1].product(2)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn zip_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "z = [1, 2].zip([3, 4], [5])
         [z.size, z[0][0], z[0][1], z[0][2], z[1][1], z[1][2].nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 2);
    assert_eq!(as_i64(&v[1]), 1);
    assert_eq!(as_i64(&v[2]), 3);
    assert_eq!(as_i64(&v[3]), 5);
    assert_eq!(as_i64(&v[4]), 4);
    assert!(as_bool(&v[5]));
}

#[test]
fn spaceship_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[([1, 2] <=> [1, 3]), ([1, 3] <=> [1, 2]), ([1, 2] <=> [1, 2]),
          ([1] <=> [1, 2]), ([1, 2] <=> [1]), ([1, 2] <=> 5).nil?,
          ([1, 2] <=> 'x').nil?, ([1] <=> [nil]).nil?]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), -1);
    assert_eq!(as_i64(&v[1]), 1);
    assert_eq!(as_i64(&v[2]), 0);
    assert_eq!(as_i64(&v[3]), -1);
    assert_eq!(as_i64(&v[4]), 1);
    assert!(as_bool(&v[5]));
    assert!(as_bool(&v[6]));
    assert!(as_bool(&v[7]), "incomparable elements yield nil");
}

#[test]
fn sort_by_accepts_array_keys() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "data = [[3, 2], [1, 9], [3, 1], [2, 5]]
         data.sort_by { |d| [d[0], d[1]] }.map { |d| d.join(',') }",
    );
    let got: Vec<String> = as_vec(&r).iter().map(as_str).collect();
    assert_eq!(got, vec!["1,9", "2,5", "3,1", "3,2"]);
}
