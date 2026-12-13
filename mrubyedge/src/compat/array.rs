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

// Array#reverse: new array in reverse order.
fn cm_array_reverse(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let mut elems = self_arr(vm, "Array#reverse")?.as_ref().clone();
    elems.reverse();
    Ok(RObject::array(elems).to_refcount_assigned())
}

// Array#rotate(n = 1): new array with elements shifted n positions toward the
// head (negative n shifts the other way).
fn cm_array_rotate(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#rotate")?;
    let n = match pos(args).first() {
        Some(v) => i64::try_from(v.as_ref())
            .map_err(|_| Error::ArgumentError("expected Integer".into()))?,
        None => 1,
    };
    let len = elems.len();
    if len == 0 {
        return Ok(RObject::array(vec![]).to_refcount_assigned());
    }
    let k = (((n % len as i64) + len as i64) % len as i64) as usize;
    let mut out = Vec::with_capacity(len);
    out.extend_from_slice(&elems[k..]);
    out.extend_from_slice(&elems[..k]);
    Ok(RObject::array(out).to_refcount_assigned())
}

// Array#reject { |e| }: new array with the elements for which the block is
// falsey.
fn cm_array_reject(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = block_of(args).ok_or_else(|| Error::ArgumentError("no block given".into()))?;
    let elems = self_arr(vm, "Array#reject")?;
    let mut out = Vec::new();
    for e in elems.iter() {
        let drop = match call_block_catch_break(vm, &block, std::slice::from_ref(e))? {
            BlockResult::Broke(v) => return Ok(v),
            BlockResult::Value(v) => v,
        };
        if !drop.is_truthy() {
            out.push(e.clone());
        }
    }
    Ok(RObject::array(out).to_refcount_assigned())
}

fn nested_lists(args: &[Rc<RObject>]) -> Result<Vec<Vec<Rc<RObject>>>, Error> {
    let mut lists = Vec::new();
    for a in pos(args) {
        let v: Vec<Rc<RObject>> =
            Vec::try_from(a.as_ref()).map_err(|_| Error::ArgumentError("expected Array".into()))?;
        lists.push(v);
    }
    Ok(lists)
}

// Array#product(*others): cartesian product as arrays of tuples.
fn cm_array_product(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let mut lists = vec![self_arr(vm, "Array#product")?.as_ref().clone()];
    lists.extend(nested_lists(args)?);
    let mut acc: Vec<Vec<Rc<RObject>>> = vec![Vec::new()];
    for list in lists {
        let mut next = Vec::new();
        for prefix in &acc {
            for item in &list {
                let mut row = prefix.clone();
                row.push(item.clone());
                next.push(row);
            }
        }
        acc = next;
    }
    Ok(RObject::array(
        acc.into_iter()
            .map(|row| RObject::array(row).to_refcount_assigned())
            .collect(),
    )
    .to_refcount_assigned())
}

// Array#zip(*others): rows of self paired element-wise; short lists pad nil.
fn cm_array_zip(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#zip")?;
    let others = nested_lists(args)?;
    let mut out = Vec::with_capacity(elems.len());
    for (i, e) in elems.iter().enumerate() {
        let mut row = vec![e.clone()];
        for o in &others {
            row.push(o.get(i).cloned().unwrap_or_else(RObject::nil_rc));
        }
        out.push(RObject::array(row).to_refcount_assigned());
    }
    Ok(RObject::array(out).to_refcount_assigned())
}

// Array#<=>: lexicographic ordering; nil when the other side is no Array or
// when an element comparison is incomparable. Lets sort_by order by array
// keys like [z, serial].
fn cm_array_spaceship(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let other = pos(args)
        .first()
        .ok_or_else(|| Error::ArgumentError("<=> requires an argument".into()))?;
    let (Some(a), Some(b)) = (arr_of(&this), arr_of(other)) else {
        return Ok(RObject::nil_rc());
    };
    let a = a.borrow().clone();
    let b = b.borrow().clone();
    for (x, y) in a.iter().zip(b.iter()) {
        // The engine reports an incompatible pair as an ArgumentError; MRI
        // yields nil from the enclosing Array#<=>.
        let cmp = match mrb_funcall(vm, Some(x.clone()), "<=>", std::slice::from_ref(y)) {
            Ok(cmp) => cmp,
            Err(Error::ArgumentError(_)) => return Ok(RObject::nil_rc()),
            Err(e) => return Err(e),
        };
        if cmp.is_nil() {
            return Ok(RObject::nil_rc());
        }
        match i64::try_from(cmp.as_ref()) {
            Ok(0) => {}
            Ok(v) => return Ok(RObject::integer_rc(v)),
            Err(_) => return Ok(RObject::nil_rc()),
        }
    }
    let r = if a.len() < b.len() {
        -1
    } else if a.len() > b.len() {
        1
    } else {
        0
    };
    Ok(RObject::integer_rc(r))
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
    native!(mrb_define_cmethod, vm, array, "reverse", cm_array_reverse);
    native!(mrb_define_cmethod, vm, array, "rotate", cm_array_rotate);
    native!(mrb_define_cmethod, vm, array, "reject", cm_array_reject);
    native!(mrb_define_cmethod, vm, array, "product", cm_array_product);
    native!(mrb_define_cmethod, vm, array, "zip", cm_array_zip);
    native!(mrb_define_cmethod, vm, array, "<=>", cm_array_spaceship);
    Ok(())
}
