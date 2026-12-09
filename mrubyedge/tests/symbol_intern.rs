// Symbol interning: one id and one flyweight object per name, stable
// object_id per symbol, and no state carried between VMs.

extern crate mrubyedge;

mod helpers;
use helpers::*;
use std::rc::Rc;

fn run_vec(code: &'static str, fname: &'static str) -> Vec<Rc<mrubyedge::yamrb::value::RObject>> {
    let binary = mrbc_compile(fname, code);
    let mut rite = mrubyedge::rite::load(&binary).unwrap();
    let mut vm = mrubyedge::yamrb::vm::VM::open(&mut rite);
    vm.run().unwrap();
    let args = vec![];
    mrb_funcall(&mut vm, None, "test_main", &args)
        .unwrap()
        .as_ref()
        .try_into()
        .unwrap()
}

#[test]
fn interner_ids_are_stable_and_distinct() {
    use mrubyedge::yamrb::value::{RSym, intern_symbol};
    let a = intern_symbol("alpha");
    let b = intern_symbol("beta");
    let a2 = intern_symbol("alpha");
    assert_eq!(a, a2);
    assert_ne!(a, b);
    assert_eq!(RSym::new("alpha".to_string()).id, a);
    assert_eq!(
        RSym::new("alpha".to_string()),
        RSym::new("alpha".to_string())
    );
    assert_ne!(
        RSym::new("alpha".to_string()),
        RSym::new("beta".to_string())
    );
}

#[test]
fn symbol_names_roundtrip() {
    use mrubyedge::yamrb::value::{intern_symbol, symbol_name};
    let id = intern_symbol("roundtrip_name");
    assert_eq!(&*symbol_name(id), "roundtrip_name");
}

#[test]
fn symbol_name_callback_can_intern_symbols() {
    use mrubyedge::yamrb::value::{intern_symbol, with_symbol_name};
    let id = intern_symbol("alpha");
    assert_eq!(with_symbol_name(id, intern_symbol), id);
}

#[test]
fn symbol_constructors_agree_on_object_id() {
    use mrubyedge::yamrb::value::RObject;
    let alpha = RObject::symbol("alpha".into());
    let beta = RObject::symbol("beta".into());
    let shared = RObject::symbol_rc("alpha".into());
    assert_ne!(alpha.object_id.get(), beta.object_id.get());
    assert_eq!(alpha.object_id.get(), shared.object_id.get());
}

#[test]
fn symbol_identity_and_object_id() {
    let code = r#"
    def test_main
      a = :alpha
      b = :alpha
      c = :beta
      [a.__id__ == b.__id__, a.__id__ != c.__id__,
       :alpha == "alpha".to_sym]
    end
    "#;
    let arr = run_vec(code, "sym_identity");
    let same_oid: bool = arr[0].as_ref().try_into().unwrap();
    let diff_oid: bool = arr[1].as_ref().try_into().unwrap();
    let to_sym: bool = arr[2].as_ref().try_into().unwrap();
    assert!(same_oid, "the same symbol must report one __id__");
    assert!(diff_oid, "different symbols must not share an __id__");
    assert!(to_sym, "to_sym must intern to the same symbol");
}

#[test]
fn symbol_flyweight_is_shared_within_a_vm() {
    // The flyweight makes identity observable: :alpha reached through a
    // method, a literal and to_sym is one object.
    let code = r#"
    def sym_value
      :alpha
    end

    def test_main
      x = sym_value
      y = :alpha
      [x.__id__ == y.__id__]
    end
    "#;
    let arr = run_vec(code, "sym_shared");
    let same_oid: bool = arr[0].as_ref().try_into().unwrap();
    assert!(same_oid);
}

#[test]
fn symbol_objects_are_immutable_and_shared() {
    // Symbols are frozen, so one object per id is safe: it survives VM
    // construction and carries no writable state.
    use mrubyedge::yamrb::value::{RObject, RSym, RValue};
    let sym = RSym::new("shared_probe".to_string());
    let id = sym.id;
    RObject::reset_flyweights();
    let first = RObject::symbol_rc(sym.clone());
    let again = RObject::symbol_rc(sym.clone());
    assert!(Rc::ptr_eq(&first, &again), "one object per id");
    let oid = first.object_id.get();
    RObject::reset_flyweights();
    let after = RObject::symbol_rc(sym.clone());
    assert!(Rc::ptr_eq(&first, &after), "symbols survive the VM reset");
    assert_eq!(after.object_id.get(), oid, "object_id stays stable per id");
    assert!(matches!(&first.value, RValue::Symbol(s) if s.id == id));
    assert!(first.is_immediate(), "symbols are immediates");
}

#[test]
fn symbols_are_frozen() {
    use mrubyedge::yamrb::value::{RObject, RSym};
    let sym = RObject::symbol_rc(RSym::new("frozen_probe".to_string()));
    let err = sym
        .set_ivar("@x", RObject::symbol_rc(RSym::new("v".to_string())))
        .expect_err("ivars on a symbol must be rejected");
    assert!(matches!(&err, mrubyedge::Error::TaggedError(tag, _) if tag == "FrozenError"));
    let key: std::rc::Rc<str> = "@x".into();
    let err = sym
        .set_ivar_hashed(key, 0, RObject::integer_rc(1))
        .expect_err("hashed ivar writes must be rejected too");
    assert!(matches!(&err, mrubyedge::Error::TaggedError(tag, _) if tag == "FrozenError"));
}

#[test]
fn symbol_ivar_write_raises_frozen_error() {
    let code = r#"
    class Symbol
      def mutate
        @x = 1
      end
    end

    def test_main
      begin
        :alpha.mutate
        [false, false]
      rescue FrozenError => e
        [e.class == FrozenError, e.is_a?(RuntimeError)]
      end
    end
    "#;
    let arr = run_vec(code, "sym_frozen_error");
    let frozen: bool = arr[0].as_ref().try_into().unwrap();
    let runtime: bool = arr[1].as_ref().try_into().unwrap();
    assert!(frozen && runtime);
}

#[test]
fn symbols_work_as_hash_keys() {
    let code = r#"
    def test_main
      h = { :a => 1, "a" => 2, :b => 3 }
      [h[:a], h["a"], h[:b], h.length]
    end
    "#;
    let arr = run_vec(code, "sym_keys");
    let a: i64 = arr[0].as_ref().try_into().unwrap();
    let s: i64 = arr[1].as_ref().try_into().unwrap();
    let b: i64 = arr[2].as_ref().try_into().unwrap();
    let len: i64 = arr[3].as_ref().try_into().unwrap();
    assert_eq!((a, s, b, len), (1, 2, 3, 3));
}

#[test]
fn symbol_to_s_and_inspect() {
    let code = r#"
    def test_main
      [:alpha.to_s, :alpha.inspect]
    end
    "#;
    let arr = run_vec(code, "sym_to_s");
    let s: String = arr[0].as_ref().try_into().unwrap();
    let i: String = arr[1].as_ref().try_into().unwrap();
    assert_eq!(s, "alpha");
    assert_eq!(i, ":alpha");
}
