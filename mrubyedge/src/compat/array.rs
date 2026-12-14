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

// Array#concat(*others): appends the elements of each other array to self in
// place; returns self.
fn cm_array_concat(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let Some(arr) = arr_of(&this) else {
        return Err(Error::RuntimeError(
            "Array#concat must be called on an Array".into(),
        ));
    };
    let mut append = Vec::new();
    for a in pos(args) {
        let v: Vec<Rc<RObject>> =
            Vec::try_from(a.as_ref()).map_err(|_| Error::ArgumentError("expected Array".into()))?;
        append.extend(v);
    }
    arr.borrow_mut().extend(append);
    Ok(this)
}

/// Resolves a fill start (Integer or Range) and an optional length into the
/// half-open index span [beg, end) over an array of `len` elements.
fn fill_span(
    len: usize,
    start: &Rc<RObject>,
    length: Option<i64>,
) -> Result<(usize, usize), Error> {
    let len_i = len as i64;
    let (beg, end) = match &start.value {
        RValue::Integer(v) => {
            let mut b = *v;
            if b < 0 {
                b += len_i;
                if b < 0 {
                    b = 0;
                }
            }
            let e = match length {
                Some(n) => b + n,
                None => len_i,
            };
            (b, e)
        }
        RValue::Range(s, e, excl) => {
            if length.is_some() {
                return Err(Error::ArgumentError(
                    "fill length cannot be combined with a range".into(),
                ));
            }
            let b = match &s.value {
                RValue::Integer(v) => {
                    let mut b = *v;
                    if b < 0 {
                        b += len_i;
                        if b < 0 {
                            b = 0;
                        }
                    }
                    b
                }
                RValue::Nil => 0,
                _ => return Err(Error::ArgumentError("wrong argument type".into())),
            };
            let e = match &e.value {
                RValue::Integer(v) => {
                    let mut v = *v;
                    if v < 0 {
                        v += len_i;
                    }
                    if *excl {
                        v -= 1;
                    }
                    v + 1
                }
                RValue::Nil => len_i,
                _ => return Err(Error::ArgumentError("wrong argument type".into())),
            };
            (b, e)
        }
        _ => return Err(Error::ArgumentError("wrong argument type".into())),
    };
    Ok((beg as usize, end.max(0) as usize))
}

// Array#fill(obj | start [, length] [, range]): overwrites a section of self
// (the whole array by default) with the object, or with the block result at
// each index. Negative starts count from the end; ends past the length extend
// the array, padding the gap with nil. Returns self.
fn cm_array_fill(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let Some(arr) = arr_of(&this) else {
        return Err(Error::RuntimeError(
            "Array#fill must be called on an Array".into(),
        ));
    };
    let positional = pos(args);
    let block = block_of(args);
    let (item, start, length) = if block.is_some() {
        match positional.len() {
            0 => (None, None, None),
            1 => (None, Some(positional[0].clone()), None),
            2 => (
                None,
                Some(positional[0].clone()),
                Some(positional[1].clone()),
            ),
            _ => {
                return Err(Error::ArgumentError(
                    "fill takes at most two arguments with a block".into(),
                ));
            }
        }
    } else {
        match positional.len() {
            0 => {
                return Err(Error::ArgumentError(
                    "fill requires a value or a block".into(),
                ));
            }
            1 => (Some(positional[0].clone()), None, None),
            2 => (
                Some(positional[0].clone()),
                Some(positional[1].clone()),
                None,
            ),
            3 => (
                Some(positional[0].clone()),
                Some(positional[1].clone()),
                Some(positional[2].clone()),
            ),
            _ => {
                return Err(Error::ArgumentError(
                    "fill takes at most three arguments".into(),
                ));
            }
        }
    };
    let length = match length {
        Some(l) => {
            let n = i64::try_from(l.as_ref())
                .map_err(|_| Error::ArgumentError("expected Integer length".into()))?;
            if n < 0 {
                return Err(Error::ArgumentError("negative argument".into()));
            }
            if n == 0 {
                return Ok(this);
            }
            Some(n)
        }
        None => None,
    };
    let len = arr.borrow().len();
    let (beg, end) = match start {
        None => (0usize, len),
        Some(s) => fill_span(len, &s, length)?,
    };
    if end > len {
        arr.borrow_mut().resize(end, RObject::nil_rc());
    }
    match item {
        Some(v) => {
            let mut guard = arr.borrow_mut();
            for i in beg..end {
                guard[i] = v.clone();
            }
        }
        None => {
            let block = block.expect("block form has a block");
            let mut elems: Vec<Rc<RObject>> = arr.borrow().clone();
            for (i, slot) in elems.iter_mut().enumerate().take(end).skip(beg) {
                let idx = RObject::integer_rc(i as i64);
                let v = match call_block_catch_break(vm, &block, std::slice::from_ref(&idx))? {
                    BlockResult::Broke(v) => return Ok(v),
                    BlockResult::Value(v) => v,
                };
                *slot = v;
            }
            *arr.borrow_mut() = elems;
        }
    }
    Ok(this)
}

// Array#delete(obj): removes every element equal to obj; returns obj, or nil
// when nothing matched.
fn cm_array_delete(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let target = pos(args)
        .first()
        .ok_or_else(|| Error::ArgumentError("delete requires an argument".into()))?
        .clone();
    let this = vm.getself()?;
    let Some(arr) = arr_of(&this) else {
        return Err(Error::RuntimeError(
            "Array#delete must be called on an Array".into(),
        ));
    };

    // Snapshot before running user `==` code: the block may mutate the array
    // (and with it the RefCell), so no borrow may stay live across rb_eq.
    let elems: Vec<Rc<RObject>> = arr.borrow().clone();
    let mut kept: Vec<Rc<RObject>> = Vec::with_capacity(elems.len());
    let mut removed = false;
    for e in &elems {
        if rb_eq(vm, e, &target)? {
            removed = true;
        } else {
            kept.push(e.clone());
        }
    }
    if !removed {
        return Ok(RObject::nil_rc());
    }
    *arr.borrow_mut() = kept;
    Ok(target)
}

// Array#insert(idx, *objs): inserts before position idx; negative positions
// count from the end (-1 appends), gaps are filled with nil. Returns self.
fn cm_array_insert(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let positional = pos(args);
    let mut idx = arg_i64(positional, 0)?;
    let items = &positional[1..];
    let this = vm.getself()?;
    let Some(arr) = arr_of(&this) else {
        return Err(Error::RuntimeError(
            "Array#insert must be called on an Array".into(),
        ));
    };

    let mut elems = arr.borrow().clone();
    let len = elems.len() as i64;
    if idx < 0 {
        idx += len + 1;
        if idx < 0 {
            return Err(Error::ArgumentError("insert index too small".into()));
        }
    }
    while (elems.len() as i64) < idx {
        elems.push(RObject::nil_rc());
    }
    let at = idx as usize;
    for (k, item) in items.iter().enumerate() {
        elems.insert(at + k, item.clone());
    }
    *arr.borrow_mut() = elems;
    Ok(this)
}

// Array#reverse!: reverses self in place and returns self.
fn cm_array_reverse_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let Some(arr) = arr_of(&this) else {
        return Err(Error::RuntimeError(
            "Array#reverse! must be called on an Array".into(),
        ));
    };
    arr.borrow_mut().reverse();
    Ok(this)
}

// Array#each_with_object(obj) { |e, memo| }: yields element and memo; the
// memo is also the return value.
fn cm_array_each_with_object(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = block_of(args).ok_or_else(|| Error::ArgumentError("no block given".into()))?;
    let memo = pos(args)
        .first()
        .cloned()
        .ok_or_else(|| Error::ArgumentError("each_with_object requires an object".into()))?;
    let elems = self_arr(vm, "Array#each_with_object")?;
    for e in elems.iter() {
        let pair = [e.clone(), memo.clone()];
        match call_block_catch_break(vm, &block, &pair)? {
            BlockResult::Broke(v) => return Ok(v),
            BlockResult::Value(_) => {}
        }
    }
    Ok(memo)
}

// Array#reverse_each { |e| }: iterates from tail to head; returns self.
fn cm_array_reverse_each(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = block_of(args).ok_or_else(|| Error::ArgumentError("no block given".into()))?;
    let elems = self_arr(vm, "Array#reverse_each")?;
    for e in elems.iter().rev() {
        if let BlockResult::Broke(v) = call_block_catch_break(vm, &block, std::slice::from_ref(e))?
        {
            return Ok(v);
        }
    }
    vm.getself()
}

/// Random index below max through the Random class RNG (shared with srand).
fn rb_rand_below(vm: &mut VM, max: usize) -> Result<usize, Error> {
    let rng = vm
        .get_const_by_name("Random")
        .ok_or_else(|| Error::NameError("Random".into()))?;
    let arg = RObject::integer_rc(max as i64);
    let r = mrb_funcall(vm, Some(rng), "rand", std::slice::from_ref(&arg))?;
    i64::try_from(r.as_ref())
        .map(|v| v as usize)
        .map_err(|_| Error::RuntimeError("rand returned a non-Integer".into()))
}

// Array#shuffle: new array in random order (Fisher-Yates over the global RNG).
fn cm_array_shuffle(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let mut elems = self_arr(vm, "Array#shuffle")?.as_ref().clone();
    for i in (1..elems.len()).rev() {
        let j = rb_rand_below(vm, i + 1)?;
        elems.swap(i, j);
    }
    Ok(RObject::array(elems).to_refcount_assigned())
}

// Array#sample(n = nil): one random element (nil on empty), or n random picks
// without replacement.
fn cm_array_sample(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let elems = self_arr(vm, "Array#sample")?;
    match pos(args).first() {
        None => {
            if elems.is_empty() {
                return Ok(RObject::nil_rc());
            }
            let idx = rb_rand_below(vm, elems.len())?;
            Ok(elems[idx].clone())
        }
        Some(count) => {
            let n = i64::try_from(count.as_ref())
                .map_err(|_| Error::ArgumentError("expected Integer".into()))?;
            if n < 0 {
                return Err(Error::ArgumentError("negative sample size".into()));
            }
            let mut pool: Vec<Rc<RObject>> = elems.as_ref().clone();
            let mut out = Vec::new();
            for _ in 0..(n as usize).min(pool.len()) {
                let idx = rb_rand_below(vm, pool.len())?;
                out.push(pool.remove(idx));
            }
            Ok(RObject::array(out).to_refcount_assigned())
        }
    }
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
    native!(mrb_define_cmethod, vm, array, "concat", cm_array_concat);
    native!(mrb_define_cmethod, vm, array, "fill", cm_array_fill);
    native!(mrb_define_cmethod, vm, array, "delete", cm_array_delete);
    native!(mrb_define_cmethod, vm, array, "insert", cm_array_insert);
    native!(
        mrb_define_cmethod,
        vm,
        array,
        "reverse!",
        cm_array_reverse_self
    );
    native!(
        mrb_define_cmethod,
        vm,
        array,
        "each_with_object",
        cm_array_each_with_object
    );
    native!(
        mrb_define_cmethod,
        vm,
        array,
        "reverse_each",
        cm_array_reverse_each
    );
    native!(mrb_define_cmethod, vm, array, "shuffle", cm_array_shuffle);
    native!(mrb_define_cmethod, vm, array, "sample", cm_array_sample);
    Ok(())
}
