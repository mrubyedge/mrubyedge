extern crate mrubyedge;

mod helpers;

use std::rc::Rc;

use helpers::*;
use mrubyedge::yamrb::value::RObject;

#[test]
fn symbol_to_proc_direct() {
    let code = r#"
    def test_to_proc_direct
      sym = :upcase
      proc = sym.to_proc
      proc.call("hello")
    end
    "#;
    let binary = mrbc_compile("to_proc_direct", code);
    let mut rite = mrubyedge::rite::load(&binary).unwrap();
    let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
    vm.run().unwrap();

    let result = mrb_funcall(&mut vm, None, "test_to_proc_direct", &[]).unwrap();
    let result_str: String = result.as_ref().try_into().unwrap();
    assert_eq!(result_str, "HELLO");
}

#[test]
fn symbol_to_proc_map_to_s() {
    let code = r#"
    def test_to_proc_map_to_s
      [1, 2, 3].map(&:to_s)
    end
    "#;
    let binary = mrbc_compile("to_proc_map_to_s", code);
    let mut rite = mrubyedge::rite::load(&binary).unwrap();
    let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
    vm.run().unwrap();

    let result = mrb_funcall(&mut vm, None, "test_to_proc_map_to_s", &[]).unwrap();
    let result_array: Vec<Rc<RObject>> = result.as_ref().try_into().unwrap();
    let r0: String = result_array[0].as_ref().try_into().unwrap();
    let r1: String = result_array[1].as_ref().try_into().unwrap();
    let r2: String = result_array[2].as_ref().try_into().unwrap();
    assert_eq!(r0, "1");
    assert_eq!(r1, "2");
    assert_eq!(r2, "3");
}

#[test]
fn symbol_to_proc_keep() {
    let code = r#"
    def test_to_proc_keep
      blk = :to_i.to_proc
      a = ["1", "2", "3"].map(&blk).sum
      b = ["4", "5", "6"].map(&blk).sum
      c = ["7", "8", "9"].map(&blk).sum
      a + b + c
    end
    "#;
    let binary = mrbc_compile("to_proc_keep", code);
    let mut rite = mrubyedge::rite::load(&binary).unwrap();
    let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
    vm.run().unwrap();

    let result = mrb_funcall(&mut vm, None, "test_to_proc_keep", &[]).unwrap();
    let result: i32 = result.as_ref().try_into().unwrap();
    assert_eq!(result, 45);
}

#[test]
fn symbol_to_proc_select() {
    let code = r#"
    def test_to_proc_select
      [nil, 1, nil, 2, 3].select(&:nil?)
    end
    "#;
    let binary = mrbc_compile("to_proc_select", code);
    let mut rite = mrubyedge::rite::load(&binary).unwrap();
    let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
    vm.run().unwrap();

    let result = mrb_funcall(&mut vm, None, "test_to_proc_select", &[]).unwrap();
    let result_array: Vec<Rc<RObject>> = result.as_ref().try_into().unwrap();
    assert_eq!(result_array.len(), 2);
    assert!(result_array[0].is_nil());
    assert!(result_array[1].is_nil());
}

#[test]
fn stored_symbol_procs_keep_their_own_target_and_forward_blocks() {
    let binary = mrbc_compile(
        "stored_symbol_procs",
        r#"
      upper = :upcase.to_proc
      lower = :downcase.to_proc
      map = :map.to_proc
      [upper.call('hi'), lower.call('HI'), map.call([2, 3]) { |n| n * 2 }]
    "#,
    );
    let mut rite = mrubyedge::rite::load(&binary).unwrap();
    let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
    use mrubyedge::yamrb::value::ValueEquality::{Array, Integer, String};
    assert_eq!(
        vm.run().unwrap().as_eq_value(),
        Array(vec![
            String(b"HI".to_vec()),
            String(b"hi".to_vec()),
            Array(vec![Integer(4), Integer(6)])
        ])
    );
}
