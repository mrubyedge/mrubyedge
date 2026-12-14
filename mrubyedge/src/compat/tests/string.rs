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

#[test]
fn ljust_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['hi'.ljust(4), 'hi'.ljust(4, '.'), 'hello'.ljust(3), 'hi'.ljust(5, 'ab')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "hi  ");
    assert_eq!(as_str(&v[1]), "hi..");
    assert_eq!(as_str(&v[2]), "hello");
    assert_eq!(as_str(&v[3]), "hiaba");
    let msg = super::eval_err(&mut vm, "'a'.ljust(-1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn rjust_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['hi'.rjust(4), 'hi'.rjust(4, '.'), 'hello'.rjust(3), 'hi'.rjust(5, 'ab')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "  hi");
    assert_eq!(as_str(&v[1]), "..hi");
    assert_eq!(as_str(&v[2]), "hello");
    assert_eq!(as_str(&v[3]), "abahi");
    let msg = super::eval_err(&mut vm, "'a'.rjust(-1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn center_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['ab'.center(6), 'ab'.center(7), 'ab'.center(6, '*'), 'hello'.center(3)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "  ab  ");
    assert_eq!(as_str(&v[1]), "  ab   ");
    assert_eq!(as_str(&v[2]), "**ab**");
    assert_eq!(as_str(&v[3]), "hello");
    let msg = super::eval_err(&mut vm, "'a'.center(-1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn each_char_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "chars = []
         'ab'.each_char { |c| chars.push(c) }
         chars.join(',')",
    );
    assert_eq!(as_str(&r), "a,b");
    let r = eval_ok(&mut vm, "'abc'.each_char { |c| break c if c == 'b' }");
    assert_eq!(as_str(&r), "b");
    let msg = super::eval_err(&mut vm, "'a'.each_char");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn each_byte_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "bytes = []
         'AB'.each_byte { |b| bytes.push(b) }
         bytes.join(',')",
    );
    assert_eq!(as_str(&r), "65,66");
    let r = eval_ok(&mut vm, "'AB'.each_byte { |b| break b }");
    assert_eq!(as_i64(&r), 65);
    let msg = super::eval_err(&mut vm, "'a'.each_byte");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn each_line_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "lines = []
         \"a\\nb\".each_line { |l| lines.push(l) }
         lines.join('|')",
    );
    assert_eq!(as_str(&r), "a\n|b");
    let r = eval_ok(
        &mut vm,
        "lines = []
         'a;b'.each_line(';') { |l| lines.push(l) }
         lines.join('|')",
    );
    assert_eq!(as_str(&r), "a;|b");
    let r = eval_ok(&mut vm, "\"a\\nb\".each_line { |l| break l }");
    assert_eq!(as_str(&r), "a\n");
    let msg = super::eval_err(&mut vm, "'a'.each_line");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn lines_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "l = \"x\\ny\\n\".lines
         [l.size, l[0], l[1], l[2]]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 2);
    assert_eq!(as_str(&v[1]), "x\n");
    assert_eq!(as_str(&v[2]), "y\n");
    let n = eval_ok(&mut vm, "'a;b'.lines(';').size");
    assert_eq!(as_i64(&n), 2);
}

#[test]
fn percent_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['%d!' % 42, '%s x %d' % ['a', 3], '%-5s|' % 'ab', '%5s|' % 'ab', '%s%%' % 'a']",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "42!");
    assert_eq!(as_str(&v[1]), "a x 3");
    assert_eq!(as_str(&v[2]), "ab   |");
    assert_eq!(as_str(&v[3]), "   ab|");
    assert_eq!(as_str(&v[4]), "a%");
    let msg = super::eval_err(&mut vm, "'%d' % []");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn prepend_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "s = 'mid'
         r = s.prepend('pre-')
         [s, r.object_id == s.object_id]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "pre-mid");
    assert!(as_bool(&v[1]));
}

#[test]
fn replace_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "s = 'old'
         r = s.replace('new')
         [s, r.object_id == s.object_id]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "new");
    assert!(as_bool(&v[1]));
}

#[test]
fn concat_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "s = 'a'
         r = s.concat('b', 'c')
         [s, r.object_id == s.object_id]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "abc");
    assert!(as_bool(&v[1]));
}

#[test]
fn hex_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "['0xFF'.hex, 'ff'.hex, '  10 '.hex, 'zz'.hex]");
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 255);
    assert_eq!(as_i64(&v[1]), 255);
    assert_eq!(as_i64(&v[2]), 16);
    assert_eq!(as_i64(&v[3]), 0);
}

#[test]
fn oct_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "['10'.oct, '0o10'.oct, '0b101'.oct, '0x10'.oct, 'zz'.oct]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 8);
    assert_eq!(as_i64(&v[1]), 8);
    assert_eq!(as_i64(&v[2]), 5);
    assert_eq!(as_i64(&v[3]), 16);
    assert_eq!(as_i64(&v[4]), 0);
}

#[test]
fn sprintf_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[sprintf('%08.3f', 3.14159), sprintf('%e', 150.0), sprintf('%X', 255), sprintf('%.2s', 'héllo'), sprintf('%c', 'abc'), sprintf('%c', 65)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "0003.142");
    assert_eq!(as_str(&v[1]), "1.500000e+02");
    assert_eq!(as_str(&v[2]), "FF");
    assert_eq!(as_str(&v[3]), "hé");
    assert_eq!(as_str(&v[4]), "a");
    assert_eq!(as_str(&v[5]), "A");
    let r = eval_ok(
        &mut vm,
        "[sprintf('%x %o %b', 255, 8, 5), sprintf('%+d % d', 5, 5)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "ff 10 101");
    assert_eq!(as_str(&v[1]), "+5  5");
}

#[test]
fn format_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "format('%d/%s', 1, 'x')");
    assert_eq!(as_str(&r), "1/x");
    let r = eval_ok(
        &mut vm,
        "[format('%08.3f', -3.14159), '%06d' % -42, format('%E', 150.0)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "-003.142");
    assert_eq!(as_str(&v[1]), "-00042");
    assert_eq!(as_str(&v[2]), "1.500000E+02");
}

#[test]
fn format_edge_cases() {
    let mut vm = vm();
    let s = as_str(&eval_ok(&mut vm, "sprintf('%99999999999999999999d', 1)"));
    assert_eq!(s.len(), 1_000_000, "width saturates instead of overflowing");
    for src in [
        "sprintf('%d')",
        "sprintf('%d', 1, 2)",
        "sprintf('%')",
        "sprintf('%q', 1)",
        "sprintf(1)",
        "sprintf('%c', '')",
    ] {
        let msg = super::eval_err(&mut vm, src);
        assert!(msg.contains("ArgumentError"), "{src} => {msg}");
    }
}
