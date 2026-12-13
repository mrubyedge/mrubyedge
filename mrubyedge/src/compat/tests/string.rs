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

#[test]
fn gsub_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['hello world'.gsub('o', '0'), 'banana'.gsub('na', 'NA'), 'same'.gsub('zz', 'q')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "hell0 w0rld");
    assert_eq!(as_str(&v[1]), "baNANA");
    assert_eq!(as_str(&v[2]), "same");
    let r = eval_ok(
        &mut vm,
        "['aaa'.gsub('a') { |m| m.upcase }, 'xy'.gsub('z') { 'never' }]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "AAA");
    assert_eq!(as_str(&v[1]), "xy");
}

#[test]
fn gsub_edge_cases() {
    let msg = super::eval_err(&mut vm(), "'a'.gsub('', 'b')");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let msg = super::eval_err(&mut vm(), "'a'.gsub('a')");
    assert!(msg.contains("ArgumentError"), "{msg}");
    let mut vm = vm();
    let r = eval_ok(&mut vm, "'aaa'.gsub('a') { |m| break m + '!' }");
    assert_eq!(as_str(&r), "a!");
}

#[test]
fn sub_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['hello'.sub('l', 'L'), 'same'.sub('zz', 'q'), 'ab'.sub('b') { |m| m.upcase }]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "heLlo");
    assert_eq!(as_str(&v[1]), "same");
    assert_eq!(as_str(&v[2]), "aB");
    let msg = super::eval_err(&mut vm, "'a'.sub('a')");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn tr_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['hello'.tr('el', 'ip'), 'a-b-c'.tr('a-c', 'xyz'), 'hello'.tr('l', '')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "hippo");
    assert_eq!(as_str(&v[1]), "x-y-z");
    assert_eq!(as_str(&v[2]), "heo");
}

#[test]
fn delete_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['hello'.delete('l'), 'hello'.delete('el'), 'abc'.delete('z')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "heo");
    assert_eq!(as_str(&v[1]), "ho");
    assert_eq!(as_str(&v[2]), "abc");
}

#[test]
fn squeeze_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['bookkeeper'.squeeze, 'aaabbc'.squeeze('a'), 'abc'.squeeze, 'aabbaa'.squeeze('b')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "bokeper");
    assert_eq!(as_str(&v[1]), "abbc");
    assert_eq!(as_str(&v[2]), "abc");
    assert_eq!(as_str(&v[3]), "aabaa");
}

#[test]
fn count_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['mississippi'.count('is'), 'hello'.count('l'), 'abc'.count('z'), 'abc'.count('a-c')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 8);
    assert_eq!(as_i64(&v[1]), 2);
    assert_eq!(as_i64(&v[2]), 0);
    assert_eq!(as_i64(&v[3]), 3);
}

#[test]
fn partition_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "p = 'key=value'.partition('=')
q = 'nope'.partition('=')
[p[0], p[1], p[2], q[0], q[1], q[2], 'a::b'.partition('::')[1]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "key");
    assert_eq!(as_str(&v[1]), "=");
    assert_eq!(as_str(&v[2]), "value");
    assert_eq!(as_str(&v[3]), "nope");
    assert_eq!(as_str(&v[4]), "");
    assert_eq!(as_str(&v[5]), "");
    assert_eq!(as_str(&v[6]), "::");
}
