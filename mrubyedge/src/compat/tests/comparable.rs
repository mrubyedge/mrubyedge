// Tests for the Comparable module.

use super::{as_bool, as_i64, as_str, as_vec, eval_err, eval_ok, vm};

#[test]
fn less_than_works() {
    let mut vm = vm();
    assert!(as_bool(&eval_ok(&mut vm, "1 < 2")));
    assert!(!as_bool(&eval_ok(&mut vm, "2 < 1")));
}

#[test]
fn less_equal_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[1 <= 1, 1 <= 2, 2 <= 1]");
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(as_bool(&v[1]));
    assert!(!as_bool(&v[2]));
}

#[test]
fn greater_than_works() {
    let mut vm = vm();
    assert!(as_bool(&eval_ok(&mut vm, "2 > 1")));
    assert!(!as_bool(&eval_ok(&mut vm, "1 > 2")));
}

#[test]
fn greater_equal_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[2 >= 2, 2 >= 1, 1 >= 2]");
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(as_bool(&v[1]));
    assert!(!as_bool(&v[2]));
}

#[test]
fn equal_works() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[1 == 1, 1 == 2]");
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
}

#[test]
fn between_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[5.between?(1, 10), 0.between?(1, 10), 10.between?(1, 10), 11.between?(1, 10), 'm'.between?('a', 'z')]",
    );
    let v = as_vec(&r);
    assert!(as_bool(&v[0]));
    assert!(!as_bool(&v[1]));
    assert!(as_bool(&v[2]));
    assert!(!as_bool(&v[3]));
    assert!(as_bool(&v[4]));
}

#[test]
fn clamp_works() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "[7.clamp(1, 5), -3.clamp(1, 5), 3.clamp(1, 5), 'd'.clamp('a', 'c'), 'b'.clamp('a', 'c')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_i64(&v[0]), 5);
    assert_eq!(as_i64(&v[1]), 1);
    assert_eq!(as_i64(&v[2]), 3);
    assert_eq!(as_str(&v[3]), "c");
    assert_eq!(as_str(&v[4]), "b");
    let msg = eval_err(&mut vm, "3.clamp(5, 1)");
    assert!(msg.contains("ArgumentError"), "{msg}");
}

#[test]
fn user_class_derives_operators_from_spaceship() {
    const CLASS: &str = "class Level
  include Comparable
  def initialize(v)
    @v = v
  end
  def value
    @v
  end
  def <=>(other)
    @v <=> other.value
  end
end
a = Level.new(1)
b = Level.new(2)
";
    let check = |expr: &str| {
        let mut vm = vm();
        eval_ok(&mut vm, &format!("{CLASS}{expr}"))
    };
    assert!(as_bool(&check("a < b")));
    assert!(as_bool(&check("a <= a")));
    assert!(as_bool(&check("b > a")));
    assert!(!as_bool(&check("a >= b")));
    assert!(as_bool(&check("a == Level.new(1)")));
    assert!(!as_bool(&check("a.between?(b, Level.new(3))")));
}

#[test]
fn equal_with_incompatible_type_returns_false() {
    let mut vm = vm();
    let r = eval_ok(&mut vm, "[1, nil, 'a'].index(nil)");
    assert_eq!(as_i64(&r), 1);
    assert!(!as_bool(&eval_ok(&mut vm, "1.send(:==, nil)")));
    assert!(!as_bool(&eval_ok(&mut vm, "1.send(:==, '1')")));
}

#[test]
fn equality_propagates_comparator_errors() {
    for (body, expected) in [
        (
            "raise ArgumentError, 'custom comparison'",
            "custom comparison",
        ),
        ("'oops'", "bad <=> result"),
    ] {
        let mut vm = vm();
        let src = format!(
            "class Broken
               include Comparable
               def <=>(other)
                 {body}
               end
             end
             Broken.new.send(:==, Broken.new)"
        );
        let error = eval_err(&mut vm, &src);
        assert!(error.contains(expected), "{error}");
    }
}
