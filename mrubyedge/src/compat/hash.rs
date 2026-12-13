// Hash methods missing from the mrubyedge prelude.

use std::cell::RefCell;
use std::rc::Rc;

use crate::Error;
use crate::compat::util::{class_rc, native};
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall};
use crate::yamrb::prelude::hash as h;
use crate::yamrb::value::{RHash, RObject, RValue};
use crate::yamrb::vm::VM;

use super::{BlockResult, block_of, call_block_catch_break, need_block, pos_args, rb_eq};

type Pair = (Rc<RObject>, Rc<RObject>);

fn hash_of(this: &Rc<RObject>) -> Result<&RefCell<RHash>, Error> {
    match &this.value {
        RValue::Hash(hm) => Ok(hm),
        _ => Err(Error::RuntimeError("receiver is not a Hash".into())),
    }
}

/// Cloned (key, value) snapshot so Ruby callbacks can run without borrow conflicts.
fn pairs(this: &Rc<RObject>) -> Result<Vec<Pair>, Error> {
    Ok(hash_of(this)?
        .borrow()
        .iter()
        .map(|(_, (k, v))| (k.clone(), v.clone()))
        .collect())
}

fn self_pairs(vm: &mut VM) -> Result<Vec<Pair>, Error> {
    let this = vm.getself()?;
    pairs(&this)
}

fn find_pair(vm: &mut VM, list: &[Pair], key: &Rc<RObject>) -> Result<Option<Rc<RObject>>, Error> {
    for (k, v) in list {
        if rb_eq(vm, k, key)? {
            return Ok(Some(v.clone()));
        }
    }
    Ok(None)
}

fn key_arg(args: &[Rc<RObject>], method: &str) -> Result<Rc<RObject>, Error> {
    args.first()
        .cloned()
        .ok_or_else(|| Error::ArgumentError(format!("{method} requires a key")))
}

// Hash#fetch(key, default = nil) { |key| }: value or default/block; raises a
// KeyError when missing and no fallback exists.
fn cm_hash_fetch(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let positional = pos_args(args);
    let key = key_arg(positional, "fetch")?;
    let stored = self_pairs(vm)?;
    if let Some(v) = find_pair(vm, &stored, &key)? {
        return Ok(v);
    }
    if let Some(block) = block_of(args) {
        return match call_block_catch_break(vm, &block, std::slice::from_ref(&key))? {
            BlockResult::Broke(v) | BlockResult::Value(v) => Ok(v),
        };
    }
    match positional.get(1) {
        Some(dflt) => Ok(dflt.clone()),
        None => {
            let shown = mrb_funcall(vm, Some(key), "inspect", &[])?;
            let text = String::try_from(shown.as_ref()).unwrap_or_default();
            Err(Error::TaggedError(
                "KeyError".to_string(),
                format!("key not found: {text}"),
            ))
        }
    }
}

// Hash#key?(k) / #member?(k).
fn cm_hash_has_key(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let key = key_arg(pos_args(args), "key?")?;
    let stored = self_pairs(vm)?;
    Ok(RObject::boolean_rc(find_pair(vm, &stored, &key)?.is_some()))
}

// Hash#value?(v).
fn cm_hash_has_value(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let target = pos_args(args)
        .first()
        .cloned()
        .ok_or_else(|| Error::ArgumentError("expected a value".into()))?;
    for (_, v) in self_pairs(vm)? {
        if rb_eq(vm, &v, &target)? {
            return Ok(RObject::boolean_rc(true));
        }
    }
    Ok(RObject::boolean_rc(false))
}

// Hash#dig(key, *rest).
fn cm_hash_dig(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let positional = pos_args(args);
    let key = key_arg(positional, "dig")?;
    let stored = self_pairs(vm)?;
    let mut cur = find_pair(vm, &stored, &key)?.unwrap_or_else(RObject::nil_rc);
    for next in &positional[1..] {
        if cur.is_nil() {
            break;
        }
        cur = mrb_funcall(vm, Some(cur), "dig", std::slice::from_ref(next))?;
    }
    Ok(cur)
}

// Hash#values_at(*keys): missing positions yield nil.
fn cm_hash_values_at(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let stored = self_pairs(vm)?;
    let mut out = Vec::new();
    for key in pos_args(args) {
        out.push(find_pair(vm, &stored, key)?.unwrap_or_else(RObject::nil_rc));
    }
    Ok(RObject::array(out).to_refcount_assigned())
}

// Hash#transform_values { |v| }: new hash with the same keys.
fn cm_hash_transform_values(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = need_block(args)?;
    let mut out = RHash::default();
    for (k, v) in self_pairs(vm)? {
        let nv = match call_block_catch_break(vm, &block, std::slice::from_ref(&v))? {
            BlockResult::Broke(v) => return Ok(v),
            BlockResult::Value(v) => v,
        };
        out.insert(k.as_ref().as_hash_key()?, (k.clone(), nv));
    }
    Ok(RObject::hash(out).to_refcount_assigned())
}

// Hash#transform_keys { |k| }: new hash with the same values.
fn cm_hash_transform_keys(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = need_block(args)?;
    let mut out = RHash::default();
    for (k, v) in self_pairs(vm)? {
        let nk = match call_block_catch_break(vm, &block, std::slice::from_ref(&k))? {
            BlockResult::Broke(v) => return Ok(v),
            BlockResult::Value(v) => v,
        };
        out.insert(nk.as_ref().as_hash_key()?, (nk.clone(), v.clone()));
    }
    Ok(RObject::hash(out).to_refcount_assigned())
}

// Hash#invert: swapped key/value pairs.
fn cm_hash_invert(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let mut out = RHash::default();
    for (k, v) in self_pairs(vm)? {
        out.insert(v.as_ref().as_hash_key()?, (v.clone(), k.clone()));
    }
    Ok(RObject::hash(out).to_refcount_assigned())
}

// Hash#store(key, value): alias of []=.
fn cm_hash_store(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let key = key_arg(args, "store")?;
    let value = args
        .get(1)
        .cloned()
        .ok_or_else(|| Error::ArgumentError("store requires a value".into()))?;
    h::mrb_hash_set_index(this, key, value)
}

// Hash#each_pair { |k, v| }: delegates to Hash#each.
fn cm_hash_each_pair(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    mrb_funcall(vm, Some(this), "each", args)
}

// Shared body of merge/merge!: target receives other's pairs; conflicts go
// through the optional block (key, old, new).
fn merge_into(
    vm: &mut VM,
    target: &Rc<RObject>,
    other: &Rc<RObject>,
    block: Option<&Rc<RObject>>,
) -> Result<Option<Rc<RObject>>, Error> {
    for (k, nv) in pairs(other)? {
        match find_pair(vm, &pairs(target)?, &k)? {
            Some(ov) => {
                let final_v = match block {
                    Some(b) => {
                        let trio = [k.clone(), ov, nv];
                        match call_block_catch_break(vm, b, &trio)? {
                            BlockResult::Broke(v) => return Ok(Some(v)),
                            BlockResult::Value(v) => v,
                        }
                    }
                    None => nv,
                };
                h::mrb_hash_set_index(target.clone(), k, final_v)?;
            }
            None => {
                h::mrb_hash_set_index(target.clone(), k, nv)?;
            }
        }
    }
    Ok(None)
}

fn other_hash(args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let other = pos_args(args)
        .first()
        .cloned()
        .ok_or_else(|| Error::ArgumentError("merge requires a Hash".into()))?;
    match &other.value {
        RValue::Hash(_) => Ok(other),
        _ => Err(Error::ArgumentError("merge requires a Hash".into())),
    }
}

// Hash#merge(other) { |k, o, n| }: new combined hash.
fn cm_hash_merge(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let out = mrb_funcall(vm, Some(this), "dup", &[])?;
    if let Some(v) = merge_into(vm, &out, &other_hash(args)?, block_of(args).as_ref())? {
        return Ok(v);
    }
    Ok(out)
}

// Hash#merge!(other) { |k, o, n| }: merges into self.
fn cm_hash_merge_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    if let Some(v) = merge_into(vm, &this, &other_hash(args)?, block_of(args).as_ref())? {
        return Ok(v);
    }
    Ok(this)
}

// Hash#keep_if { |k, v| }: drops non-matching pairs in place; returns self.
fn cm_hash_keep_if(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let block = need_block(args)?;
    for (k, v) in pairs(&this)? {
        let duo = [k.clone(), v];
        let keep = match call_block_catch_break(vm, &block, &duo)? {
            BlockResult::Broke(v) => return Ok(v),
            BlockResult::Value(v) => v,
        };
        if !keep.is_truthy() {
            h::mrb_hash_delete(this.clone(), k)?;
        }
    }
    Ok(this)
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    let hash = class_rc(vm, "Hash")?;
    native!(mrb_define_cmethod, vm, hash, "fetch", cm_hash_fetch);
    native!(mrb_define_cmethod, vm, hash, "key?", cm_hash_has_key);
    native!(mrb_define_cmethod, vm, hash, "member?", cm_hash_has_key);
    native!(mrb_define_cmethod, vm, hash, "value?", cm_hash_has_value);
    native!(mrb_define_cmethod, vm, hash, "dig", cm_hash_dig);
    native!(mrb_define_cmethod, vm, hash, "values_at", cm_hash_values_at);
    native!(
        mrb_define_cmethod,
        vm,
        hash,
        "transform_values",
        cm_hash_transform_values
    );
    native!(
        mrb_define_cmethod,
        vm,
        hash,
        "transform_keys",
        cm_hash_transform_keys
    );
    native!(mrb_define_cmethod, vm, hash, "invert", cm_hash_invert);
    native!(mrb_define_cmethod, vm, hash, "store", cm_hash_store);
    native!(mrb_define_cmethod, vm, hash, "each_pair", cm_hash_each_pair);
    native!(mrb_define_cmethod, vm, hash, "merge", cm_hash_merge);
    native!(mrb_define_cmethod, vm, hash, "merge!", cm_hash_merge_self);
    native!(mrb_define_cmethod, vm, hash, "keep_if", cm_hash_keep_if);
    Ok(())
}
