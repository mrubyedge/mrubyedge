// Array methods missing from the mrubyedge prelude.

use std::cell::RefCell;
use std::rc::Rc;

use crate::Error;
use crate::compat::util::{arg_i64, class_rc, native};
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall};
use crate::yamrb::value::{RObject, RValue};
use crate::yamrb::vm::VM;

use super::{BlockResult, block_of, call_block_catch_break, rb_eq};

fn arr_of(this: &Rc<RObject>) -> Option<&RefCell<Vec<Rc<RObject>>>> {
    match &this.value {
        RValue::Array(a) => Some(a),
        _ => None,
    }
}

fn self_arr(vm: &mut VM, method: &str) -> Result<Rc<Vec<Rc<RObject>>>, Error> {
    let this = vm.getself()?;
    match arr_of(&this) {
        Some(a) => Ok(Rc::new(a.borrow().clone())),
        None => Err(Error::RuntimeError(format!(
            "{method} must be called on an Array"
        ))),
    }
}

fn pos(args: &[Rc<RObject>]) -> &[Rc<RObject>] {
    super::pos_args(args)
}

fn find_first(
    vm: &mut VM,
    elems: &[Rc<RObject>],
    args: &[Rc<RObject>],
) -> Result<Rc<RObject>, Error> {
    if let Some(block) = block_of(args) {
        for (i, e) in elems.iter().enumerate() {
            let hit = match call_block_catch_break(vm, &block, std::slice::from_ref(e))? {
                BlockResult::Broke(v) => return Ok(v),
                BlockResult::Value(v) => v,
            };
            if hit.is_truthy() {
                return Ok(RObject::integer_rc(i as i64));
            }
        }
        return Ok(RObject::nil_rc());
    }
    let target = pos(args)
        .first()
        .ok_or_else(|| Error::ArgumentError("index requires an argument or a block".into()))?;
    for (i, e) in elems.iter().enumerate() {
        if rb_eq(vm, e, target)? {
            return Ok(RObject::integer_rc(i as i64));
        }
    }
    Ok(RObject::nil_rc())
}

// Array#index / Array#find_index(obj | block): position of the first element
// equal to obj (or matching the block), nil when none.
fn cm_array_index(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#index")?;
    find_first(vm, &elems, args)
}

// Array#rindex(obj | block): position of the last matching element, nil when
// none.
fn cm_array_rindex(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#rindex")?;
    if let Some(block) = block_of(args) {
        for (i, e) in elems.iter().enumerate().rev() {
            let hit = match call_block_catch_break(vm, &block, std::slice::from_ref(e))? {
                BlockResult::Broke(v) => return Ok(v),
                BlockResult::Value(v) => v,
            };
            if hit.is_truthy() {
                return Ok(RObject::integer_rc(i as i64));
            }
        }
        return Ok(RObject::nil_rc());
    }
    let target = pos(args)
        .first()
        .ok_or_else(|| Error::ArgumentError("rindex requires an argument or a block".into()))?;
    for (i, e) in elems.iter().enumerate().rev() {
        if rb_eq(vm, e, target)? {
            return Ok(RObject::integer_rc(i as i64));
        }
    }
    Ok(RObject::nil_rc())
}

/// Non-negative count argument shared by first/last/take/drop.
fn count_arg(args: &[Rc<RObject>], method: &str) -> Result<usize, Error> {
    let n = arg_i64(pos(args), 0)?;
    if n < 0 {
        return Err(Error::ArgumentError(format!(
            "negative array size for {method}"
        )));
    }
    Ok(n as usize)
}

// Array#take(n): the first n elements; raises on negative n.
fn cm_array_take(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#take")?;
    let take = count_arg(args, "take")?.min(elems.len());
    Ok(RObject::array(elems[..take].to_vec()).to_refcount_assigned())
}

// Array#drop(n): everything but the first n elements; raises on negative n.
fn cm_array_drop(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#drop")?;
    let skip = count_arg(args, "drop")?.min(elems.len());
    Ok(RObject::array(elems[skip..].to_vec()).to_refcount_assigned())
}

// Array#values_at(*idx): element at each index (negatives from the end);
// missing positions yield nil.
fn cm_array_values_at(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#values_at")?;
    let len = elems.len() as i64;
    let mut out = Vec::new();
    for a in pos(args) {
        let mut i = i64::try_from(a.as_ref())
            .map_err(|_| Error::ArgumentError("expected Integer index".into()))?;
        if i < 0 {
            i += len;
        }
        out.push(
            elems
                .get(i as usize)
                .cloned()
                .unwrap_or_else(RObject::nil_rc),
        );
    }
    Ok(RObject::array(out).to_refcount_assigned())
}

// Array#dig(idx, *rest): nested access; nil holes short-circuit, receivers
// lacking #dig surface their own NoMethodError.
fn cm_array_dig(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#dig")?;
    let positional = pos(args);
    let mut i = arg_i64(positional, 0)?;
    let len = elems.len() as i64;
    if i < 0 {
        i += len;
    }
    let mut cur = elems
        .get(i as usize)
        .cloned()
        .unwrap_or_else(RObject::nil_rc);
    for key in &positional[1..] {
        if cur.is_nil() {
            break;
        }
        cur = mrb_funcall(vm, Some(cur), "dig", std::slice::from_ref(key))?;
    }
    Ok(cur)
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    let array = class_rc(vm, "Array")?;
    native!(mrb_define_cmethod, vm, array, "index", cm_array_index);
    native!(mrb_define_cmethod, vm, array, "find_index", cm_array_index);
    native!(mrb_define_cmethod, vm, array, "rindex", cm_array_rindex);
    native!(mrb_define_cmethod, vm, array, "take", cm_array_take);
    native!(mrb_define_cmethod, vm, array, "drop", cm_array_drop);
    native!(
        mrb_define_cmethod,
        vm,
        array,
        "values_at",
        cm_array_values_at
    );
    native!(mrb_define_cmethod, vm, array, "dig", cm_array_dig);
    Ok(())
}
