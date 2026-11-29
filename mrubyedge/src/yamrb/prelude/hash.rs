use super::collection::equal;
use super::collection::nonrecursive;
use super::module::arity;
use crate::yamrb::helpers::mrb_call_block;
use crate::yamrb::helpers::mrb_funcall;
use crate::yamrb::value::HashPair;
use crate::yamrb::value::OrderedHash;
use crate::yamrb::value::ValueHasher;
use std::cell::RefCell;
use std::rc::Rc;

use crate::{
    Error,
    yamrb::{
        helpers::{
            mrb_call_block_breakable, mrb_call_inspect, mrb_define_class_cmethod,
            mrb_define_cmethod,
        },
        prelude::module::mrb_include_module,
        value::{RHashMap, RObject, RValue},
        vm::VM,
    },
};

type Value = Rc<RObject>;
type ResultValue = Result<Value, Error>;

pub(crate) fn initialize_hash(vm: &mut VM) {
    let hash_class = vm.define_standard_class("Hash");

    mrb_define_cmethod(vm, hash_class.clone(), "size", Box::new(mrb_hash_size));
    mrb_define_cmethod(vm, hash_class.clone(), "length", Box::new(mrb_hash_size));
    mrb_define_cmethod(vm, hash_class.clone(), "count", Box::new(mrb_hash_size));

    let enumerable_module = vm.get_module_by_name("Enumerable");
    mrb_include_module(&hash_class, enumerable_module).expect("failed to include Enumerable");
    mrb_define_cmethod(vm, hash_class.clone(), "initialize", Box::new(initialize));
    mrb_define_cmethod(vm, hash_class.clone(), "[]", Box::new(index));
    mrb_define_cmethod(vm, hash_class.clone(), "[]=", Box::new(store));
    mrb_define_cmethod(vm, hash_class.clone(), "has_key?", Box::new(has_key));
    mrb_define_cmethod(vm, hash_class.clone(), "default", Box::new(default));
    mrb_define_cmethod(vm, hash_class.clone(), "default=", Box::new(set_default));
    mrb_define_cmethod(
        vm,
        hash_class.clone(),
        "default_proc",
        Box::new(default_proc),
    );
    mrb_define_cmethod(vm, hash_class.clone(), "delete", Box::new(delete));
    mrb_define_cmethod(vm, hash_class.clone(), "clear", Box::new(clear));
    mrb_define_cmethod(vm, hash_class.clone(), "empty?", Box::new(empty));
    mrb_define_cmethod(vm, hash_class.clone(), "shift", Box::new(shift));
    mrb_define_cmethod(vm, hash_class.clone(), "each", Box::new(each));
    mrb_define_cmethod(vm, hash_class.clone(), "replace", Box::new(replace));
    mrb_define_cmethod(vm, hash_class.clone(), "rehash", Box::new(rehash));
    for name in ["merge", "merge!"] {
        mrb_define_cmethod(
            vm,
            hash_class.clone(),
            name,
            Box::new(move |vm, args| merge(vm, args, name == "merge!")),
        );
    }
    mrb_define_cmethod(
        vm,
        hash_class.clone(),
        "to_h",
        Box::new(|vm, args| {
            arity(vm.native_args(args).len(), 0, 0)?;
            vm.getself()
        }),
    );
    for name in ["keys", "values", "flatten", "to_a"] {
        mrb_define_cmethod(
            vm,
            hash_class.clone(),
            name,
            Box::new(move |vm, args| {
                arity(vm.native_args(args).len(), 0, 0)?;
                let this = vm.getself()?;
                let mut out = Vec::new();
                for (key, val) in table(&this)?.borrow().values() {
                    match name {
                        "keys" => out.push(key.clone()),
                        "values" => out.push(val.clone()),
                        "flatten" => out.extend([key.clone(), val.clone()]),
                        _ => out.push(pair((key.clone(), val.clone()))),
                    }
                }
                Ok(RObject::array(out).to_refcount_assigned())
            }),
        );
    }
    for name in ["assoc", "rassoc", "has_value?", "key"] {
        mrb_define_cmethod(
            vm,
            hash_class.clone(),
            name,
            Box::new(move |vm, args| scan(vm, args, name)),
        );
    }
    for name in ["select!", "reject!"] {
        mrb_define_cmethod(
            vm,
            hash_class.clone(),
            name,
            Box::new(move |vm, args| filter(vm, args, name == "select!")),
        );
    }
    for name in ["==", "eql?"] {
        mrb_define_cmethod(
            vm,
            hash_class.clone(),
            name,
            Box::new(move |vm, args| compare(vm, args, name)),
        );
    }
    mrb_define_cmethod(vm, hash_class.clone(), "inspect", Box::new(inspect));
    mrb_define_cmethod(vm, hash_class.clone(), "to_s", Box::new(inspect));
    mrb_define_cmethod(vm, hash_class.clone(), "hash", Box::new(hash_code));
    mrb_define_cmethod(
        vm,
        hash_class.clone(),
        "__pat_values",
        Box::new(pattern_values),
    );
    mrb_define_cmethod(vm, hash_class.clone(), "__except", Box::new(except));
}

pub fn mrb_hash_new(_: &mut VM, _: &[Value]) -> ResultValue {
    Ok(RObject::hash(RHashMap::default()).to_refcount_assigned())
}

pub fn mrb_hash_get_index(this: Value, key: Value) -> ResultValue {
    let h = table(&this)?.borrow();
    Ok(h.get(&key.as_hash_key()?)
        .map(|p| p.1.clone())
        .or_else(|| h.default.clone())
        .unwrap_or_else(RObject::nil_rc))
}

pub fn mrb_hash_set_index(this: Value, key: Value, value: Value) -> ResultValue {
    let code = key.as_hash_key()?;
    this.hash_borrow_mut()?
        .insert(code, (stored_key(key), value.clone()));
    Ok(value)
}

pub fn mrb_hash_delete(this: Value, key: Value) -> ResultValue {
    Ok(this
        .hash_borrow_mut()?
        .remove(&key.as_hash_key()?)
        .map(|p| p.1)
        .unwrap_or_else(RObject::nil_rc))
}

#[test]
fn test_hashing() {
    let vec1 = RObject::string("key".to_string());
    let vec2 = RObject::string("key".to_string()).clone();
    assert_eq!(vec1.as_hash_key(), vec2.as_hash_key());
}

#[test]
fn test_mrb_hash_set_and_index() {
    use crate::yamrb::*;
    let mut vm = VM::empty();
    prelude::prelude(&mut vm);

    let hash = Rc::new(RObject::hash(RHashMap::default()));
    let keys = [
        Rc::new(RObject::string("key".to_string())),
        Rc::new(RObject::integer(1234)),
        Rc::new(RObject::symbol("key2".into())),
    ];
    let values = [
        Rc::new(RObject::integer(1)),
        Rc::new(RObject::integer(2)),
        Rc::new(RObject::integer(42)),
    ];

    for (i, key) in keys.iter().enumerate() {
        let value = &values[i];
        mrb_hash_set_index(hash.clone(), key.clone(), value.clone()).expect("set index failed");
    }

    for (i, key) in keys.iter().enumerate() {
        let value = mrb_hash_get_index(hash.clone(), key.clone()).expect("getting index failed");
        let value: i64 = value.as_ref().try_into().expect("value is not integer");
        let expected: i64 = values[i]
            .as_ref()
            .try_into()
            .expect("expected is not integer");
        assert_eq!(value, expected);
    }
}

#[test]
fn test_mrb_hash_set_and_index_not_found() {
    use crate::yamrb::*;
    let mut vm = VM::empty();
    prelude::prelude(&mut vm);

    let hash = Rc::new(RObject::hash(RHashMap::default()));
    let key = Rc::new(RObject::string("key".to_string()));
    let value = Rc::new(RObject::integer(42));

    mrb_hash_set_index(hash.clone(), key.clone(), value.clone()).expect("set index failed");

    let key = Rc::new(RObject::string("key2".to_string()));
    let value = mrb_hash_get_index(hash.clone(), key.clone()).expect("getting index failed");
    let value = value.as_ref();
    assert!(value.is_nil());
}

fn mrb_hash_size(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(vm.native_args(args).len(), 0, 0)?;
    Ok(RObject::integer_rc(
        table(vm.getself()?.as_ref())?.borrow().len() as i64,
    ))
}

// Hash#clear: Removes all key-value pairs from the hash (destructive)
// Hash#dup: Returns a shallow copy of the hash
// Hash#empty?: Returns true if the hash contains no key-value pairs
// Hash#has_key?: Returns true if the given key is present in the hash
// Hash#has_value?: Returns true if the given value is present for some key in the hash
// Hash#key: Returns the key of an occurrence of a given value
// Hash#keys: Returns a new array populated with the keys from this hash
// Hash#values: Returns a new array populated with the values from this hash
// Hash#merge: Returns a new hash containing the contents of other_hash and the contents of self
// Hash#merge!: Adds the contents of other_hash to self (destructive)
// Hash#to_h: Returns self
// Hash#flatten: Returns a new array that is a one-dimensional flattening of this hash
// Converts the hash to an array of [key1, value1, key2, value2, ...]
#[test]
fn test_mrb_hash_size() {
    let mut vm = VM::empty();

    let hash = Rc::new(RObject::hash(RHashMap::default()));
    let key = Rc::new(RObject::string("key".to_string()));
    let value = Rc::new(RObject::integer(42));
    vm.current_regs()[0].replace(hash.clone());

    let size = mrb_hash_size(&mut vm, &[]).expect("getting size failed");
    let size: i64 = size.as_ref().try_into().expect("size is not integer");
    assert_eq!(size, 0);

    mrb_hash_set_index(hash.clone(), key.clone(), value.clone()).expect("set index failed");

    let size = mrb_hash_size(&mut vm, &[]).expect("getting size failed");
    let size: i64 = size.as_ref().try_into().expect("size is not integer");
    assert_eq!(size, 1);
}

fn table(hash: &RObject) -> Result<&RefCell<OrderedHash>, Error> {
    match &hash.value {
        RValue::Hash(h) => Ok(h),
        _ => Err(Error::TypeMismatch),
    }
}

fn pair((key, val): HashPair) -> Value {
    RObject::array(vec![key, val]).to_refcount_assigned()
}

fn initialize(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let block = vm.native_block.clone();
    let args = vm.native_args(args);
    let keywords = vm
        .keyword_hash()
        .filter(|object| matches!(&object.value, RValue::Hash(h) if !h.borrow().is_empty()));
    arity(
        args.len() + usize::from(keywords.is_some()),
        0,
        usize::from(block.is_none()),
    )?;
    let mut h = this.hash_borrow_mut()?;
    h.clear();
    h.default = args.first().cloned().or(keywords);
    h.default_proc = block;
    drop(h);
    Ok(this)
}

fn stored_key(key: Value) -> Value {
    if let RValue::String(bytes, utf8) = &key.value
        && !key.is_frozen()
    {
        let copy = RObject::string_from_vec(bytes.borrow().clone());
        if let RValue::String(_, flag) = &copy.value {
            flag.set(utf8.get());
        }
        copy.freeze();
        copy.to_refcount_assigned()
    } else {
        key
    }
}

fn unchanged(h: &RefCell<OrderedHash>, version: u64) -> Result<(), Error> {
    if h.borrow().version == version {
        Ok(())
    } else {
        Err(Error::RuntimeError("hash modified during iteration".into()))
    }
}

fn key_for(vm: &mut VM, h: &RefCell<OrderedHash>, key: &Value) -> Result<ValueHasher, Error> {
    if let Ok(code) = key.as_hash_key() {
        return Ok(code);
    }
    let version = h.borrow().version;
    let code: i64 = mrb_funcall(vm, Some(key.clone()), "hash", &[])?
        .as_ref()
        .try_into()?;
    unchanged(h, version)?;
    let token = ValueHasher::Ruby(code, Rc::as_ptr(key) as usize);
    if h.borrow().contains_key(&token) {
        return Ok(token);
    }
    let small = h.borrow().len() <= 16;
    let candidates: Vec<_> = h
        .borrow()
        .iter()
        .filter(|(k, _)| small || !matches!(k, ValueHasher::Ruby(hash, _) if *hash != code))
        .map(|(id, (stored, _))| (id.clone(), stored.clone()))
        .collect();
    for (stored, candidate) in candidates {
        let same = equal(vm, key, &candidate, "eql?")?;
        unchanged(h, version)?;
        if same {
            return Ok(stored);
        }
    }
    Ok(token)
}

pub(crate) fn lookup(vm: &mut VM, this: Value, key: Value) -> ResultValue {
    let h = table(&this)?;
    let code = key_for(vm, h, &key)?;
    if let Some((_, value)) = h.borrow().get(&code) {
        return Ok(value.clone());
    }
    mrb_funcall(vm, Some(this), "default", &[key])
}

pub(crate) fn put(vm: &mut VM, this: &Value, key: Value, value: Value) -> ResultValue {
    this.check_frozen()?;
    let h = table(this)?;
    let code = key_for(vm, h, &key)?;
    let mut h = this.hash_borrow_mut()?;
    let copy = h
        .get(&code)
        .map(|p| p.0.clone())
        .unwrap_or_else(|| stored_key(key));
    h.insert(code, (copy, value.clone()));
    Ok(value)
}

fn index(vm: &mut VM, args: &[Value]) -> ResultValue {
    let args = vm.native_args(args);
    arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    lookup(vm, this, args[0].clone())
}

fn store(vm: &mut VM, args: &[Value]) -> ResultValue {
    let args = vm.native_args(args);
    arity(args.len(), 2, 2)?;
    let this = vm.getself()?;
    put(vm, &this, args[0].clone(), args[1].clone())
}

fn has_key(vm: &mut VM, args: &[Value]) -> ResultValue {
    let args = vm.native_args(args);
    arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    let h = table(&this)?;
    let id = key_for(vm, h, &args[0])?;
    Ok(RObject::boolean_rc(h.borrow().contains_key(&id)))
}

fn default(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let args = vm.native_args(args);
    arity(args.len(), 0, 1)?;
    let h = table(&this)?;
    let block = h.borrow().default_proc.clone();
    if let Some(block) = block {
        if let Some(key) = args.first() {
            mrb_call_block(vm, block, None, &[this, key.clone()], 0)
        } else {
            Ok(RObject::nil_rc())
        }
    } else {
        Ok(h.borrow().default.clone().unwrap_or_else(RObject::nil_rc))
    }
}

fn set_default(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let args = vm.native_args(args);
    arity(args.len(), 1, 1)?;
    let mut h = this.hash_borrow_mut()?;
    h.default_proc = None;
    h.default = Some(args[0].clone());
    Ok(args[0].clone())
}

fn default_proc(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(vm.native_args(args).len(), 0, 0)?;
    Ok(table(vm.getself()?.as_ref())?
        .borrow()
        .default_proc
        .clone()
        .unwrap_or_else(RObject::nil_rc))
}

fn empty(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(vm.native_args(args).len(), 0, 0)?;
    Ok(RObject::boolean_rc(
        table(vm.getself()?.as_ref())?.borrow().is_empty(),
    ))
}

fn clear(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    this.hash_borrow_mut()?.clear();
    Ok(this)
}

fn delete(vm: &mut VM, args: &[Value]) -> ResultValue {
    let args = vm.native_args(args);
    arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    this.check_frozen()?;
    let h = table(&this)?;
    let id = key_for(vm, h, &args[0])?;
    if let Some((_, value)) = this.hash_borrow_mut()?.remove(&id) {
        return Ok(value);
    }
    if let Some(block) = vm.native_block.clone() {
        mrb_call_block(vm, block, None, args, 0)
    } else {
        Ok(RObject::nil_rc())
    }
}

fn shift(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let mut h = this.hash_borrow_mut()?;
    let first = h.keys().next().cloned();
    Ok(first
        .and_then(|key| h.remove(&key))
        .map(pair)
        .unwrap_or_else(RObject::nil_rc))
}

fn each(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let h = table(&this)?;
    let block = super::collection::iteration_block(vm, args)?;
    let mut cursor = 0;
    loop {
        let Some((id, entry)) = h.borrow().next_pair(cursor) else {
            break;
        };
        if let Some(result) = mrb_call_block_breakable(vm, block.clone(), None, &[pair(entry)])? {
            return Ok(result);
        }
        cursor = id + 1;
    }
    Ok(this)
}

fn replace(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    this.check_frozen()?;
    let source = table(&args[0])?.borrow().clone();
    let version = table(&this)?.borrow().version;
    let mut target = this.hash_borrow_mut()?;
    *target = source;
    target.version = version.wrapping_add(1);
    drop(target);
    Ok(this)
}

fn rehash(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    this.check_frozen()?;
    let h = table(&this)?;
    let version = h.borrow().version;
    let pairs: Vec<_> = h.borrow().values().cloned().collect();
    let fresh = RObject::hash(RHashMap::default()).to_refcount_assigned();
    for (k, v) in pairs {
        put(vm, &fresh, k, v)?;
        unchanged(h, version)?;
    }
    let mut next = std::mem::take(&mut *fresh.hash_borrow_mut()?);
    let mut current = this.hash_borrow_mut()?;
    next.default = current.default.clone();
    next.default_proc = current.default_proc.clone();
    next.version = version.wrapping_add(1);
    *current = next;
    drop(current);
    Ok(this)
}

fn merge(vm: &mut VM, args: &[Value], inplace: bool) -> ResultValue {
    let this = vm.getself()?;
    let target = if inplace {
        this
    } else {
        mrb_funcall(vm, Some(this), "dup", &[])?
    };
    target.check_frozen()?;
    let block = vm.native_block.clone();
    let keywords = vm.keyword_hash();
    for other in vm.native_args(args).iter().chain(keywords.iter()) {
        let pairs: Vec<_> = table(other)?.borrow().values().cloned().collect();
        for (key, mut val) in pairs {
            if let Some(block) = &block {
                let h = table(&target)?;
                let id = key_for(vm, h, &key)?;
                let old = h.borrow().get(&id).cloned();
                if let Some((_, old)) = old {
                    val = mrb_call_block(vm, block.clone(), None, &[key.clone(), old, val], 0)?;
                }
            }
            put(vm, &target, key, val)?;
        }
    }
    Ok(target)
}

fn scan(vm: &mut VM, args: &[Value], method: &str) -> ResultValue {
    let args = vm.native_args(args);
    arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    let h = table(&this)?;
    let version = h.borrow().version;
    let pairs: Vec<_> = h.borrow().values().cloned().collect();
    for entry in pairs {
        let matched = match method {
            "assoc" => equal(vm, &entry.0, &args[0], "eql?")?,
            "rassoc" => equal(vm, &entry.1, &args[0], "eql?")?,
            _ => equal(vm, &args[0], &entry.1, "==")?,
        };
        unchanged(h, version)?;
        if matched {
            return Ok(match method {
                "key" => entry.0,
                "has_value?" => RObject::boolean_rc(true),
                _ => pair(entry),
            });
        }
    }
    Ok(if method == "has_value?" {
        RObject::boolean_rc(false)
    } else {
        RObject::nil_rc()
    })
}

fn filter(vm: &mut VM, args: &[Value], select: bool) -> ResultValue {
    let this = vm.getself()?;
    this.check_frozen()?;
    let h = table(&this)?;
    let block = super::collection::iteration_block(vm, args)?;
    let pairs: Vec<_> = h
        .borrow()
        .iter()
        .map(|(id, entry)| (id.clone(), entry.clone()))
        .collect();
    let mut removed = false;
    for (id, entry) in pairs {
        if !h.borrow().contains_key(&id) {
            continue;
        }
        if mrb_call_block(vm, block.clone(), None, &[pair(entry)], 0)?.is_truthy() != select {
            removed |= this.hash_borrow_mut()?.remove(&id).is_some();
        }
    }
    Ok(if removed { this } else { RObject::nil_rc() })
}

fn compare(vm: &mut VM, args: &[Value], method: &'static str) -> ResultValue {
    let args = vm.native_args(args);
    arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    let other = &args[0];
    let a = table(&this)?;
    let Ok(b) = table(other) else {
        return Ok(RObject::boolean_rc(false));
    };
    if Rc::ptr_eq(&this, other) {
        return Ok(RObject::boolean_rc(true));
    }
    let eq = nonrecursive(vm, &this, other, method, |vm| {
        if a.borrow().len() != b.borrow().len() {
            return Ok(false);
        }
        let va = a.borrow().version;
        let vb = b.borrow().version;
        let pairs: Vec<_> = a.borrow().values().cloned().collect();
        for (k, v) in pairs {
            let id = key_for(vm, b, &k)?;
            unchanged(a, va)?;
            let entry = b.borrow().get(&id).cloned();
            let Some((_, v2)) = entry else {
                return Ok(false);
            };
            let same = equal(vm, &v, &v2, method)?;
            unchanged(a, va)?;
            unchanged(b, vb)?;
            if !same {
                return Ok(false);
            }
        }
        Ok(true)
    })?;
    Ok(RObject::boolean_rc(eq.unwrap_or(true)))
}

fn inspect(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let h = table(&this)?;
    let result = nonrecursive(vm, &this, &this, "inspect", |vm| {
        let version = h.borrow().version;
        let pairs: Vec<_> = h.borrow().values().cloned().collect();
        let mut parts = Vec::new();
        for (k, v) in pairs {
            let label = if let RValue::Symbol(sym) = &k.value {
                format!("{}: ", sym.name)
            } else {
                let s: String = mrb_funcall(vm, Some(k), "inspect", &[])?
                    .as_ref()
                    .try_into()?;
                format!("{s} => ")
            };
            unchanged(h, version)?;
            let v: String = mrb_funcall(vm, Some(v), "inspect", &[])?
                .as_ref()
                .try_into()?;
            unchanged(h, version)?;
            parts.push(format!("{label}{v}"));
        }
        Ok(format!("{{{}}}", parts.join(", ")))
    })?;
    Ok(RObject::string(result.unwrap_or_else(|| "{...}".into())).to_refcount_assigned())
}

fn hash_code(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let h = table(&this)?;
    let result = nonrecursive(vm, &this, &this, "hash", |vm| {
        let pairs: Vec<_> = h.borrow().values().cloned().collect();
        let mut code = 0i64;
        for (key, val) in pairs {
            let k: i64 = mrb_funcall(vm, Some(key), "hash", &[])?
                .as_ref()
                .try_into()?;
            let v: i64 = mrb_funcall(vm, Some(val), "hash", &[])?
                .as_ref()
                .try_into()?;
            code ^= k.wrapping_mul(31).wrapping_add(v);
        }
        Ok(code)
    })?;
    Ok(RObject::integer_rc(result.unwrap_or(0)))
}

fn pattern_values(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    let h = table(&this)?;
    let RValue::Array(keys) = &args[0].value else {
        return Err(Error::TypeMismatch);
    };
    let count = keys.borrow().len();
    let mut values = Vec::with_capacity(count);
    for i in 0..count {
        let Some(key) = keys.borrow().get(i).cloned() else {
            break;
        };
        let id = key_for(vm, h, &key)?;
        let Some((_, value)) = h.borrow().get(&id).cloned() else {
            return Ok(RObject::boolean_rc(false));
        };
        values.push(value);
    }
    Ok(RObject::array(values).to_refcount_assigned())
}

fn except(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    let h = table(&this)?;
    let RValue::Array(keys) = &args[0].value else {
        return Err(Error::TypeMismatch);
    };
    let count = keys.borrow().len();
    let entries: Vec<_> = h.borrow().values().cloned().collect();
    let result = RObject::hash(RHashMap::default()).to_refcount_assigned();
    for (k, v) in entries {
        let version = h.borrow().version;
        let mut keep = true;
        for i in 0..count {
            let Some(excluded) = keys.borrow().get(i).cloned() else {
                break;
            };
            let same = equal(vm, &k, &excluded, "==")?;
            unchanged(h, version)?;
            if same {
                keep = false;
                break;
            }
        }
        if keep {
            put(vm, &result, k, v)?;
        }
    }
    Ok(result)
}
