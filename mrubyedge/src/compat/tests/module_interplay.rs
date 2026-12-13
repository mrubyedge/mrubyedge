// The compat layer's native methods must survive Ruby-side reopening of the
// classes and modules they extend.

use super::{as_bool, as_f64, as_i64, as_str, as_vec, eval_ok, vm};

#[test]
fn math_keeps_native_singletons_after_ruby_reopen() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "module Math
           def self.ping
             7
           end
         end
         [Math.sqrt(4), Math.ping]",
    );
    let v = as_vec(&r);
    assert_eq!(as_f64(&v[0]), 2.0);
    assert_eq!(as_i64(&v[1]), 7);
}

#[test]
fn enumerable_survives_ruby_extension() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "module Enumerable
           def triple
             map { |x| x * 3 }
           end
         end
         [1, 2].triple.join(',')",
    );
    assert_eq!(as_str(&r), "3,6");
}

#[test]
fn comparable_still_mixes_after_reopen() {
    let mut vm = vm();
    let mut fresh = super::vm();
    let r = eval_ok(
        &mut fresh,
        "class Rank
           include Comparable
           def initialize(v)
             @v = v
           end
           attr_reader :v
           def <=>(o)
             @v <=> o.v
           end
         end
         module Comparable
           def banner
             'ranked'
           end
         end
         rank = Rank.new(2)
         [rank.banner, rank.respond_to?(:between?)]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "ranked");
    assert!(as_bool(&v[1]));
    let mut fresh = super::vm();
    let r = eval_ok(
        &mut fresh,
        "class Rank
           include Comparable
           def initialize(v)
             @v = v
           end
           attr_reader :v
           def <=>(o)
             @v <=> o.v
           end
         end
         Rank.new(2) == Rank.new(2)",
    );
    assert!(as_bool(&r));
}

#[test]
fn string_and_array_reopen_keep_compat_methods() {
    let mut vm = vm();
    let r = eval_ok(
        &mut vm,
        "class String
           def shout
             upcase + '!'
           end
         end
         class Array
           def doubled
             map { |x| x * 2 }
           end
         end
         ['ab'.shout, [1, 2].doubled.join(','), 'x'.gsub('x', 'y')]",
    );
    let v = as_vec(&r);
    assert_eq!(as_str(&v[0]), "AB!");
    assert_eq!(as_str(&v[1]), "2,4");
    assert_eq!(as_str(&v[2]), "y");
}
