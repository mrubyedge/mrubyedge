// Cross-class control-flow checks for the compat iterators: break, next and
// non-local return must behave like MRI when a native iterator drives the block.

use super::{as_bool, as_i64, as_str, as_vec, eval_ok, vm};

#[test]
fn break_value_is_the_method_result() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "r1 = [1, 2, 3].each_cons(2) { |p| break 'cons' if p[1] == 3 }
         r2 = [1, 2].each_with_object([]) { |x, m| break x * 10 }
         r3 = (1..5).step(2) { |i| break i if i == 3 }
         r4 = (1..5).take_while { |i| break 'take' if i == 3; true }
         r5 = [1, 2, 3].flat_map { |x| break 'flat' if x == 2; [x] }
         [r1, r2, r3, r4, r5]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "cons");
    assert_eq!(as_i64(&v[1]), 10);
    assert_eq!(as_i64(&v[2]), 3);
    assert_eq!(as_str(&v[3]), "take");
    assert_eq!(as_str(&v[4]), "flat");
}

#[test]
fn break_only_exits_the_iterator() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "def foo
           acc = []
           [1, 2, 3].reject do |x|
             acc.push(x)
             break 'early' if x == 2
             false
           end
           [acc.join(','), 'done']
         end
         foo",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "1,2");
    assert_eq!(as_str(&v[1]), "done");
}

#[test]
fn break_dispatches_through_every_compat_iterator() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "r1 = [1, 2].reject { |x| break 'reject' if x == 2; false }
         r2 = ['a', 'b'].filter { |x| break 'filter' if x == 'b'; true }
         r3 = [1, 2].none? { |x| break 'none' if x == 2; true }
         r4 = [1, 2].one? { |x| break 'one' if x == 2; true }
         r5 = [1, 2].filter_map { |x| break 'filter_map' if x == 2; x }
         r6 = [1, 2].group_by { |x| break 'group_by' if x == 2; x }
         r7 = [1, 2].max_by { |x| break 'max_by' if x == 2; x }
         r8 = [1, 2].min_by { |x| break 'min_by' if x == 2; x }
         r9 = [1, 2].partition { |x| break 'partition' if x == 2; true }
         r10 = [1, 2].drop_while { |x| break 'drop_while' if x == 2; true }
         r11 = {a: 1, b: 2}.transform_values { |v| break 'tv' if v == 2; v }
         r12 = {a: 1}.keep_if { |k, v| break 'keep' }
         [r1, r2, r3, r4, r5, r6, r7, r8, r9, r10, r11, r12]",
    );
    let expected = [
        "reject",
        "filter",
        "none",
        "one",
        "filter_map",
        "group_by",
        "max_by",
        "min_by",
        "partition",
        "drop_while",
        "tv",
        "keep",
    ];
    let v = as_vec(&r);
    for (i, e) in expected.iter().enumerate() {
        assert_eq!(as_str(&v[i]), *e, "iterator {i}");
    }
}

#[test]
fn next_skips_one_iteration() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "acc = []
         [1, 2, 3, 4, 5].each_cons(2) do |p|
           next if p[0].odd?
           acc.push(p[0])
         end
         acc.join(',')",
    );
    assert_eq!(as_str(&r), "2,4");
    let r = eval_ok(
        &mut vm,
        "[1, 2, 3].reject do |x|
           next true if x == 2
           false
         end.join(',')",
    );
    assert_eq!(as_str(&r), "1,3");
    let r = eval_ok(
        &mut vm,
        "sl = []
         (1..6).each_slice(2) do |chunk|
           next if chunk[0] == 3
           sl.push(chunk[0])
         end
         sl.join(',')",
    );
    assert_eq!(as_str(&r), "1,5");
}

#[test]
fn return_unwinds_out_of_compat_iterators() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "def foo
           [1, 2, 3].reject do |x|
             return 'halt' if x == 2
             false
           end
           'after'
         end
         foo",
    );
    assert_eq!(as_str(&r), "halt");
    let r = eval_ok(
        &mut vm,
        "def bar
           (1..6).each_slice(2) do |chunk|
             return 'slice' if chunk[0] == 5
           end
           'after'
         end
         bar",
    );
    assert_eq!(as_str(&r), "slice");
}

#[test]
fn break_in_nested_compat_iterators() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "acc = []
         3.times do |i|
           [0, 1, 2].each_cons(2) do |p|
             acc.push(i * 10 + p[0])
             break if p[1] == 1
           end
         end
         acc.join(',')",
    );
    assert_eq!(as_str(&r), "0,10,20");
    let r = eval_ok(&mut vm, "[1, 2, 3].reject { |x| break x.odd? }");
    assert_eq!(as_i64(&r), 1);
}

#[test]
fn next_and_break_do_not_leak_between_iterators() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "a = [1, 2, 3].reject { |x| next true if x == 2; false }
         b = [4, 5].reject { |x| break 'stop' }
         c = [6, 7].reject { |x| x == 7 }
         [a.join(','), b, c.join(',')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "1,3");
    assert_eq!(as_str(&v[1]), "stop");
    assert_eq!(as_str(&v[2]), "6");
    assert!(as_bool(&eval_ok(
        &mut vm,
        "[].each_cons(2) { |x| }.is_a?(Array)"
    )));
}
