use std::rc::Rc;

use crate::{
    Error,
    yamrb::{
        helpers::{
            self, mrb_call_block, mrb_call_block_breakable, mrb_define_class_cmethod,
            mrb_define_cmethod, mrb_funcall,
        },
        prelude::module::mrb_include_module,
        value::{RObject, RValue},
        vm::VM,
    },
};

pub(crate) fn initialize_array(vm: &mut VM) {
    let array_class = vm.define_standard_class("Array");

    mrb_define_cmethod(vm, array_class.clone(), "+", Box::new(mrb_array_add));
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "push",
        Box::new(mrb_array_push_self),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "[]",
        Box::new(mrb_array_get_index_self),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "[]=",
        Box::new(mrb_array_set_index_self),
    );
    mrb_define_cmethod(vm, array_class.clone(), "clear", Box::new(mrb_array_clear));
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "delete_at",
        Box::new(mrb_array_delete_at),
    );
    mrb_define_cmethod(vm, array_class.clone(), "each", Box::new(mrb_array_each));
    mrb_define_cmethod(vm, array_class.clone(), "empty?", Box::new(mrb_array_empty));
    mrb_define_cmethod(vm, array_class.clone(), "size", Box::new(mrb_array_size));
    mrb_define_cmethod(vm, array_class.clone(), "length", Box::new(mrb_array_size));
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "include?",
        Box::new(mrb_array_include),
    );
    mrb_define_cmethod(vm, array_class.clone(), "&", Box::new(mrb_array_and));
    mrb_define_cmethod(vm, array_class.clone(), "|", Box::new(mrb_array_or));
    mrb_define_cmethod(vm, array_class.clone(), "first", Box::new(mrb_array_first));
    mrb_define_cmethod(vm, array_class.clone(), "last", Box::new(mrb_array_last));
    mrb_define_cmethod(vm, array_class.clone(), "pop", Box::new(mrb_array_pop));
    mrb_define_cmethod(vm, array_class.clone(), "shift", Box::new(mrb_array_shift));
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "unshift",
        Box::new(mrb_array_unshift),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "uniq!",
        Box::new(mrb_array_uniq_self),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "map!",
        Box::new(mrb_array_map_self),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "select!",
        Box::new(mrb_array_select_self),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "reject!",
        Box::new(mrb_array_reject_self),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "sort!",
        Box::new(mrb_array_sort_self),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "sort_by!",
        Box::new(mrb_array_sort_by_self),
    );
    mrb_define_cmethod(vm, array_class.clone(), "pack", Box::new(mrb_array_pack));
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "inspect",
        Box::new(mrb_array_inspect),
    );
    mrb_define_cmethod(vm, array_class.clone(), "to_s", Box::new(mrb_array_inspect));
    mrb_define_cmethod(vm, array_class.clone(), "join", Box::new(mrb_array_join));
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "flatten",
        Box::new(mrb_array_flatten),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "flatten!",
        Box::new(mrb_array_flatten_self),
    );

    let enumerable_module = vm.get_module_by_name("Enumerable");
    mrb_include_module(&array_class, enumerable_module).expect("failed to include Enumerable");
    for name in ["==", "eql?", "<=>"] {
        mrb_define_cmethod(
            vm,
            array_class.clone(),
            name,
            Box::new(move |vm, args| array_compare(vm, args, name)),
        );
    }
    mrb_define_class_cmethod(
        vm,
        array_class.clone(),
        "[]",
        Box::new(|vm, args| {
            let recv = vm.getself()?;
            let RValue::Class(class) = &recv.value else {
                return Err(Error::TypeMismatch);
            };
            Ok(RObject::array(vm.native_args(args).to_vec())
                .with_class(class.clone())
                .to_refcount_assigned())
        }),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "initialize",
        Box::new(|vm, args| {
            let recv = vm.getself()?;
            recv.check_frozen()?;
            let new = mrb_array_new(vm, args)?;
            *recv.array_borrow_mut()? = new.as_ref().try_into()?;
            Ok(recv)
        }),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "replace",
        Box::new(|vm, args| {
            let recv = vm.getself()?;
            let [other] = vm.native_args(args) else {
                return Err(Error::ArgumentError("expected one argument".into()));
            };
            let items = other.as_ref().try_into()?;
            *recv.array_borrow_mut()? = items;
            Ok(recv)
        }),
    );
    for name in ["reverse", "reverse!"] {
        mrb_define_cmethod(
            vm,
            array_class.clone(),
            name,
            Box::new(move |vm, args| {
                super::module::arity(vm.native_args(args).len(), 0, 0)?;
                let recv = vm.getself()?;
                if name == "reverse!" {
                    recv.array_borrow_mut()?.reverse();
                    Ok(recv)
                } else {
                    let mut items: Vec<Rc<RObject>> = recv.as_ref().try_into()?;
                    items.reverse();
                    Ok(RObject::array(items).to_refcount_assigned())
                }
            }),
        );
    }
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "concat",
        Box::new(|vm, args| {
            let recv = vm.getself()?;
            recv.check_frozen()?;
            for other in vm.native_args(args) {
                let items: Vec<Rc<RObject>> = other.as_ref().try_into()?;
                recv.array_borrow_mut()?.extend(items);
            }
            Ok(recv)
        }),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "*",
        Box::new(|vm, args| {
            let [arg] = vm.native_args(args) else {
                return Err(Error::ArgumentError("expected one argument".into()));
            };
            if matches!(arg.value, RValue::String(..)) {
                return mrb_array_join(vm, args);
            }
            let repeats = usize::try_from(index_number(arg)?)
                .map_err(|_| Error::ArgumentError("negative argument".into()))?;
            let items: Vec<Rc<RObject>> = vm.getself()?.as_ref().try_into()?;
            let len = items
                .len()
                .checked_mul(repeats)
                .ok_or_else(|| Error::RangeError("array size too big".into()))?;
            let mut out = Vec::new();
            out.try_reserve(len)
                .map_err(|_| Error::RangeError("array size too big".into()))?;
            if !items.is_empty() {
                for _ in 0..repeats {
                    out.extend_from_slice(&items);
                }
            }
            Ok(RObject::array(out).to_refcount_assigned())
        }),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "at",
        Box::new(|vm, args| {
            let args = vm.native_args(args);
            super::module::arity(args.len(), 1, 1)?;
            index_number(&args[0])?;
            mrb_array_get_index(vm.getself()?, args)
        }),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "<<",
        Box::new(|vm, args| {
            super::module::arity(vm.native_args(args).len(), 1, 1)?;
            mrb_array_push_self(vm, args)
        }),
    );
    mrb_define_cmethod(
        vm,
        array_class.clone(),
        "__svalue",
        Box::new(|vm, args| {
            super::module::arity(vm.native_args(args).len(), 0, 0)?;
            let this = vm.getself()?;
            match &this.value {
                RValue::Array(values) if values.borrow().len() > 1 => Ok(this),
                RValue::Array(values) => Ok(super::collection::yielded_element(&values.borrow())),
                _ => Err(Error::TypeMismatch),
            }
        }),
    );
    for name in ["index", "rindex"] {
        mrb_define_cmethod(
            vm,
            array_class.clone(),
            name,
            Box::new(move |vm, args| array_index(vm, args, name == "rindex")),
        );
    }
    mrb_define_cmethod(vm, array_class.clone(), "hash", Box::new(array_hash));
    for name in ["to_a", "entries"] {
        mrb_define_cmethod(
            vm,
            array_class.clone(),
            name,
            Box::new(|vm, args| {
                super::module::arity(vm.native_args(args).len(), 0, 0)?;
                let this = vm.getself()?;
                if Rc::ptr_eq(&this.get_class(vm), &vm.get_class_by_name("Array")) {
                    return Ok(this);
                }
                Ok(RObject::array(this.as_vec_owned()?).to_refcount_assigned())
            }),
        );
    }
}

pub fn mrb_array_inspect(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let result = super::collection::nonrecursive(vm, &this, &this, "inspect", |vm| {
        let items: Vec<Rc<RObject>> = this.as_ref().try_into()?;
        let mut parts = Vec::with_capacity(items.len());
        for item in items {
            let s: String = mrb_funcall(vm, Some(item), "inspect", &[])?
                .as_ref()
                .try_into()?;
            parts.push(s);
        }
        Ok(format!("[{}]", parts.join(", ")))
    })?;
    Ok(RObject::string(result.unwrap_or_else(|| "[...]".into())).to_refcount_assigned())
}

pub fn mrb_array_new(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = vm.native_block.clone();
    let positional = vm.native_args(args);
    if positional.len() > 2 {
        return Err(Error::ArgumentError("expected 0..2 arguments".into()));
    }
    if let [arg] = positional
        && let RValue::Array(items) = &arg.value
    {
        return Ok(RObject::array(items.borrow().clone()).to_refcount_assigned());
    }
    let mut array = Vec::new();
    if let Some(size) = positional.first() {
        let n = index_number(size)?;
        if n < 0 {
            return Err(Error::ArgumentError("negative array size".to_string()));
        }
        array
            .try_reserve(n as usize)
            .map_err(|_| Error::RangeError("array size too big".into()))?;
        for i in 0..n {
            let elem = match &block {
                Some(b) => {
                    let idx = RObject::integer_rc(i);
                    mrb_call_block(vm, b.clone(), None, std::slice::from_ref(&idx), 0)?
                }
                None => positional.get(1).cloned().unwrap_or_else(RObject::nil_rc),
            };
            array.push(elem);
        }
    }
    Ok(RObject::array(array).to_refcount_assigned())
}

fn mrb_array_push_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    mrb_array_push(this, vm.native_args(args))
}

pub fn mrb_array_push(this: Rc<RObject>, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let mut array = this.array_borrow_mut()?;
    for arg in args {
        array.push(arg.clone());
    }
    drop(array);
    Ok(this)
}

fn mrb_array_get_index_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    mrb_array_get_index(this, vm.native_args(args))
}

pub fn mrb_array_get_index(this: Rc<RObject>, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let RValue::Array(array) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    let items = array.borrow();
    let (start, count) = array_slice(args, items.len())?;
    let start = usize::try_from(start).unwrap_or(usize::MAX);
    if let Some(count) = count {
        if start > items.len() || count < 0 {
            return Ok(RObject::nil_rc());
        }
        let end = start.saturating_add(count as usize).min(items.len());
        return Ok(RObject::array(items[start..end].to_vec()).to_refcount_assigned());
    }
    Ok(items.get(start).cloned().unwrap_or_else(RObject::nil_rc))
}

fn mrb_array_set_index_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    mrb_array_set_index(this, vm.native_args(args))
}

pub fn mrb_array_set_index(this: Rc<RObject>, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    this.check_frozen()?;
    let (value, indices) = args
        .split_last()
        .ok_or_else(|| Error::ArgumentError("wrong number of arguments".into()))?;
    let RValue::Array(array) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    let (start, count) = array_slice(indices, array.borrow().len())?;
    if start < 0 || count.is_some_and(|n| n < 0) {
        return Err(Error::TaggedError(
            "IndexError".into(),
            "index or length out of range".into(),
        ));
    }
    let replacement = if count.is_some()
        && let RValue::Array(items) = &value.value
    {
        items.borrow().clone()
    } else {
        vec![value.clone()]
    };
    let start = start as usize;
    let mut items = array.borrow_mut();
    let padding = start.saturating_sub(items.len());
    items
        .try_reserve(padding.saturating_add(replacement.len()))
        .map_err(|_| Error::RangeError("array size too big".into()))?;
    if padding != 0 {
        items.resize(start, RObject::nil_rc());
    }
    let end = start
        .saturating_add(count.unwrap_or(1) as usize)
        .min(items.len());
    items.splice(start..end, replacement);
    Ok(value.clone())
}

fn mrb_array_each(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let block = super::collection::iteration_block(vm, args)?;
    let RValue::Array(array) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    let mut i = 0;
    loop {
        let Some(item) = array.borrow().get(i).cloned() else {
            break;
        };
        if let Some(v) = mrb_call_block_breakable(vm, block.clone(), None, &[item])? {
            return Ok(v);
        }
        i += 1;
    }
    Ok(this)
}

fn mrb_array_pack(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    let format: Vec<u8> = args[0].as_ref().try_into()?;
    let mut buf = vec![];
    match &this.value {
        RValue::Array(a) => {
            let a = a.borrow();
            let mut values = a.iter();
            for c in format.iter() {
                if *c == b' ' {
                    continue;
                }
                let mut next = || {
                    values
                        .next()
                        .ok_or_else(|| Error::ArgumentError("too few arguments".into()))
                };
                match c {
                    b'Q' => {
                        let value: u64 = next()?.as_ref().try_into()?;
                        buf.extend_from_slice(&value.to_le_bytes());
                    }
                    b'q' => {
                        let value: i64 = next()?.as_ref().try_into()?;
                        buf.extend_from_slice(&value.to_le_bytes());
                    }
                    b'L' | b'I' => {
                        let value: u32 = next()?.as_ref().try_into()?;
                        buf.extend_from_slice(&value.to_le_bytes());
                    }
                    b'l' | b'i' => {
                        let value: i32 = next()?.as_ref().try_into()?;
                        buf.extend_from_slice(&value.to_le_bytes());
                    }
                    b'S' => {
                        let value: u32 = next()?.as_ref().try_into()?;
                        let value = value as u16;
                        buf.extend_from_slice(&value.to_le_bytes());
                    }
                    b's' => {
                        let value: i32 = next()?.as_ref().try_into()?;
                        let value = value as i16;
                        buf.extend_from_slice(&value.to_le_bytes());
                    }
                    b'C' => {
                        let value: u32 = next()?.as_ref().try_into()?;
                        let value = value as u8;
                        buf.extend_from_slice(&value.to_le_bytes());
                    }
                    b'c' => {
                        let value: i32 = next()?.as_ref().try_into()?;
                        let value = value as i8;
                        buf.extend_from_slice(&value.to_le_bytes());
                    }
                    _ => {
                        return Err(Error::RuntimeError("Unsupported format".to_string()));
                    }
                }
            }
        }
        _ => {
            return Err(Error::RuntimeError(
                "Array#pack must be called on an Array".to_string(),
            ));
        }
    };
    let value = Rc::new(RObject::string_from_vec(buf));
    Ok(value)
}

#[test]
fn test_mrb_array_push_and_index() {
    use crate::yamrb::*;
    let mut vm = VM::empty();
    prelude::prelude(&mut vm);

    let array = Rc::new(RObject::array(vec![]));
    let args = vec![
        Rc::new(RObject::integer(1)),
        Rc::new(RObject::integer(2)),
        Rc::new(RObject::integer(3)),
    ];
    mrb_array_push(array.clone(), &args).expect("push failed");

    let answers = [1, 2, 3];

    for (i, expected) in answers.iter().enumerate() {
        let args = vec![Rc::new(RObject::integer(i as i64))];
        let value = mrb_array_get_index(array.clone(), &args).expect("getting index failed");
        let value: i64 = value.as_ref().try_into().expect("value is not integer");
        assert_eq!(value, *expected);
    }
}

#[test]
fn test_mrb_array_set_and_index() {
    use crate::yamrb::*;
    let mut vm = VM::empty();
    prelude::prelude(&mut vm);

    let array = Rc::new(RObject::array(vec![]));
    let args = vec![
        RObject::nil_rc(),
        RObject::nil_rc(),
        Rc::new(RObject::integer(0)),
    ];
    mrb_array_push(array.clone(), &args).expect("push failed");

    let upd_index = Rc::new(RObject::integer(2));
    let newval = Rc::new(RObject::integer(42));
    let args = vec![upd_index, newval];

    mrb_array_set_index(array.clone(), &args).expect("set index failed");

    let value = mrb_array_get_index(array.clone(), &args[..1]).expect("getting index failed");
    let value: i64 = value.as_ref().try_into().expect("value is not integer");
    assert_eq!(value, 42);
}

#[test]
fn test_mrb_array_pack() {
    use crate::yamrb::*;
    let mut vm = VM::empty();
    prelude::prelude(&mut vm);

    let array = Rc::new(RObject::array(vec![
        Rc::new(RObject::integer(1)),
        Rc::new(RObject::integer(2)),
        Rc::new(RObject::integer(3)),
        Rc::new(RObject::integer(4)),
    ]));
    vm.current_regs()[0].replace(array);
    let format = Rc::new(RObject::string("c s l q".to_string()));
    let args = vec![format];
    let value = mrb_array_pack(&mut vm, &args).expect("pack failed");

    let expected: Vec<u8> = vec![
        0x01, 0x02, 0x00, 0x03, 0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let value: Vec<u8> = value.as_ref().try_into().expect("value is not string");
    for (i, v) in value.iter().enumerate() {
        assert_eq!(*v, expected[i]);
    }
}

fn mrb_array_size(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let RValue::Array(items) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    Ok(RObject::integer_rc(items.borrow().len() as i64))
}

// Array#+: Returns a new array containing elements from both arrays
fn mrb_array_add(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 1, 1)?;
    let this: Vec<Rc<RObject>> = vm.getself()?.as_ref().try_into()?;
    let other: Vec<Rc<RObject>> = args[0].as_ref().try_into()?;
    let mut result = this;
    result.extend(other);
    Ok(Rc::new(RObject::array(result)))
}

// Array#clear: Removes all elements from the array (destructive)
fn mrb_array_clear(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    this.array_borrow_mut()?.clear();
    Ok(this)
}

// Array#delete_at: Deletes the element at the specified index (destructive)
fn mrb_array_delete_at(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 1, 1)?;
    let this = vm.getself()?;
    let index = index_number(&args[0])?;
    let mut arr = this.array_borrow_mut()?;
    let len = arr.len() as i64;
    let idx = if index < 0 { len + index } else { index };

    if idx < 0 || idx >= len {
        return Ok(RObject::nil_rc());
    }

    let removed = arr.remove(idx as usize);
    Ok(removed)
}

// Array#empty?: Returns true if the array contains no elements
fn mrb_array_empty(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let RValue::Array(items) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    Ok(RObject::boolean_rc(items.borrow().is_empty()))
}

// Array#include?: Returns true if the array contains the given object
fn mrb_array_include(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 1, 1)?;
    let this: Vec<Rc<RObject>> = vm.getself()?.as_ref().try_into()?;
    let search = &args[0];

    for elem in this.iter() {
        if super::collection::equal(vm, elem, search, "==")? {
            return Ok(RObject::boolean_rc(true));
        }
    }
    Ok(RObject::boolean_rc(false))
}

// Array#&: Set intersection - returns a new array containing elements common to both arrays
fn mrb_array_and(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 1, 1)?;
    let this: Vec<Rc<RObject>> = vm.getself()?.as_ref().try_into()?;
    let other: Vec<Rc<RObject>> = args[0].as_ref().try_into()?;

    let mut result = Vec::new();
    for elem in this.iter() {
        let elem_eq = elem.as_eq_value();
        if other.iter().any(|e| e.as_eq_value() == elem_eq)
            && !result
                .iter()
                .any(|e: &Rc<RObject>| e.as_eq_value() == elem_eq)
        {
            result.push(elem.clone());
        }
    }
    Ok(Rc::new(RObject::array(result)))
}

// Array#|: Set union - returns a new array by joining arrays, excluding duplicates
fn mrb_array_or(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 1, 1)?;
    let this: Vec<Rc<RObject>> = vm.getself()?.as_ref().try_into()?;
    let other: Vec<Rc<RObject>> = args[0].as_ref().try_into()?;

    let mut result = Vec::new();
    for elem in this.iter().chain(other.iter()) {
        let elem_eq = elem.as_eq_value();
        if !result
            .iter()
            .any(|e: &Rc<RObject>| e.as_eq_value() == elem_eq)
        {
            result.push(elem.clone());
        }
    }
    Ok(Rc::new(RObject::array(result)))
}

// Array#first: Returns the first element, or the first n elements
fn mrb_array_first(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 0, 1)?;
    let this: Vec<Rc<RObject>> = vm.getself()?.as_ref().try_into()?;

    if args.is_empty() {
        Ok(this.first().cloned().unwrap_or_else(RObject::nil_rc))
    } else {
        let n = index_number(&args[0])?;
        if n < 0 {
            return Err(Error::ArgumentError("negative array size".to_string()));
        }
        let n = (n as usize).min(this.len());
        Ok(Rc::new(RObject::array(this[..n].to_vec())))
    }
}

// Array#last: Returns the last element, or the last n elements
fn mrb_array_last(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 0, 1)?;
    let this: Vec<Rc<RObject>> = vm.getself()?.as_ref().try_into()?;

    if args.is_empty() {
        Ok(this.last().cloned().unwrap_or_else(RObject::nil_rc))
    } else {
        let n = index_number(&args[0])?;
        if n < 0 {
            return Err(Error::ArgumentError("negative array size".to_string()));
        }
        let n = (n as usize).min(this.len());
        let start = this.len().saturating_sub(n);
        Ok(Rc::new(RObject::array(this[start..].to_vec())))
    }
}

// Array#pop: Removes and returns the last element (destructive)
fn mrb_array_pop(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let removed = this.array_borrow_mut()?.pop();
    Ok(removed.unwrap_or_else(RObject::nil_rc))
}

// Array#shift: Removes and returns the first element (destructive)
fn mrb_array_shift(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let args = vm.native_args(args);
    super::module::arity(args.len(), 0, 1)?;
    let this = vm.getself()?;
    let mut items = this.array_borrow_mut()?;
    if let Some(arg) = args.first() {
        let n = usize::try_from(index_number(arg)?)
            .map_err(|_| Error::ArgumentError("negative array size".into()))?;
        let n = n.min(items.len());
        return Ok(RObject::array(items.drain(..n).collect()).to_refcount_assigned());
    }
    Ok(if items.is_empty() {
        RObject::nil_rc()
    } else {
        items.remove(0)
    })
}

// Array#unshift: Prepends objects to the front of the array (destructive)
fn mrb_array_unshift(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let mut arr = this.array_borrow_mut()?;
    for (i, arg) in args.iter().enumerate() {
        arr.insert(i, arg.clone());
    }
    drop(arr);
    Ok(this)
}

// Array#dup: Returns a shallow copy of the array
// Array#uniq!: Removes duplicate elements from self (destructive)
fn mrb_array_uniq_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let arr: Vec<Rc<RObject>> = this.as_ref().try_into()?;

    let unique: Vec<Rc<RObject>> = mrb_funcall(vm, Some(this.clone()), "uniq", &[])?
        .as_ref()
        .try_into()?;

    if unique.len() == arr.len() {
        return Ok(RObject::nil_rc());
    }

    *this.array_borrow_mut()? = unique;
    Ok(this)
}

// Array#map!: Invokes the given block once for each element, replacing the element with the value returned by the block (destructive)
fn mrb_array_map_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    this.check_frozen()?;
    let block = super::collection::iteration_block(vm, args)?;
    let RValue::Array(items) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    let mut index = 0;
    loop {
        let Some(item) = items.borrow().get(index).cloned() else {
            break;
        };
        let mapped = mrb_call_block(vm, block.clone(), None, &[item], 0)?;
        let mut current = this.array_borrow_mut()?;
        if index >= current.len() {
            current.resize(index + 1, RObject::nil_rc());
        }
        current[index] = mapped;
        index += 1;
    }
    Ok(this)
}

// Array#select!: Invokes the given block for each element, keeping only elements for which the block returns true (destructive)
fn mrb_array_select_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let arr: Vec<Rc<RObject>> = this.as_ref().try_into()?;

    let selected: Vec<Rc<RObject>> = helpers::mrb_funcall_with_block(
        vm,
        Some(this.clone()),
        "select",
        &[],
        vm.native_block.clone(),
    )?
    .as_ref()
    .try_into()?;

    if selected.len() == arr.len() {
        return Ok(RObject::nil_rc());
    }

    *this.array_borrow_mut()? = selected;
    Ok(this)
}

// Array#reject!: Invokes the given block for each element, removing elements for which the block returns true (destructive)
fn mrb_array_reject_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let arr: Vec<Rc<RObject>> = this.as_ref().try_into()?;

    let rejected: Vec<Rc<RObject>> = helpers::mrb_funcall_with_block(
        vm,
        Some(this.clone()),
        "delete_if",
        &[],
        vm.native_block.clone(),
    )?
    .as_ref()
    .try_into()?;

    if rejected.len() == arr.len() {
        return Ok(RObject::nil_rc());
    }

    *this.array_borrow_mut()? = rejected;
    Ok(this)
}

// Array#sort!: Sorts the array in place (destructive)
fn mrb_array_sort_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    this.check_frozen()?;
    let sorted: Vec<Rc<RObject>> = helpers::mrb_funcall_with_block(
        vm,
        Some(this.clone()),
        "sort",
        &[],
        vm.native_block.clone(),
    )?
    .as_ref()
    .try_into()?;

    *this.array_borrow_mut()? = sorted;
    Ok(this)
}

// Array#sort_by!: Sorts the array in place by the result of the block (destructive)
fn mrb_array_sort_by_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let sorted: Vec<Rc<RObject>> = helpers::mrb_funcall_with_block(
        vm,
        Some(this.clone()),
        "sort_by",
        &[],
        vm.native_block.clone(),
    )?
    .as_ref()
    .try_into()?;

    *this.array_borrow_mut()? = sorted;
    Ok(this)
}

// Array#join: Returns a string created by converting each element to a string, separated by the given separator
fn mrb_array_join(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let args = vm.native_args(args);
    super::module::arity(args.len(), 0, 1)?;
    let (separator, mut utf8) = match args.first() {
        Some(v) if !v.is_nil() => (Vec::<u8>::try_from(v.as_ref())?, v.string_is_utf8()?),
        _ => (Vec::new(), true),
    };
    // An explicit traversal stack also handles deeply nested, acyclic arrays.
    let mut stack = vec![(this.clone(), 0)];
    let mut active = std::collections::HashSet::from([Rc::as_ptr(&this)]);
    let mut result = Vec::new();
    while let Some((array, index)) = stack.last_mut() {
        let RValue::Array(items) = &array.value else {
            return Err(Error::TypeMismatch);
        };
        let Some(item) = items.borrow().get(*index).cloned() else {
            active.remove(&Rc::as_ptr(array));
            stack.pop();
            continue;
        };
        if *index > 0 {
            result.extend_from_slice(&separator);
        }
        *index += 1;
        if matches!(item.value, RValue::Array(_)) {
            if !active.insert(Rc::as_ptr(&item)) {
                return Err(Error::ArgumentError("recursive array join".into()));
            }
            stack.push((item, 0));
        } else {
            let text = mrb_funcall(vm, Some(item), "to_s", &[])?;
            utf8 &= text.string_is_utf8()?;
            result.extend(Vec::<u8>::try_from(text.as_ref())?);
        }
    }
    Ok(RObject::string_from_bytes(result, utf8).to_refcount_assigned())
}

/// Array#flatten: Returns a new array that is a one-dimensional flattening of self (recursively)
fn mrb_array_flatten(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: Vec<Rc<RObject>> = vm.getself()?.as_ref().try_into()?;
    let mut result = Vec::new();
    do_array_flatten_recursive(&this, &mut result);
    Ok(Rc::new(RObject::array(result)))
}

/// Helper function to recursively flatten an array
fn do_array_flatten_recursive(array: &[Rc<RObject>], result: &mut Vec<Rc<RObject>>) {
    for elem in array {
        if let RValue::Array(inner_array) = &elem.value {
            // Recursively flatten if element is an array
            let inner: Vec<Rc<RObject>> = inner_array.borrow().clone();
            do_array_flatten_recursive(&inner, result);
        } else {
            // Otherwise, add the element as-is
            result.push(elem.clone());
        }
    }
}

/// Array#flatten!: Flattens self in place (recursively)
fn mrb_array_flatten_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let arr: Vec<Rc<RObject>> = this.as_ref().try_into()?;

    let flattened: Vec<Rc<RObject>> = mrb_funcall(vm, Some(this.clone()), "flatten", &[])?
        .as_ref()
        .try_into()?;

    // Return nil if no changes were made
    if flattened.len() == arr.len() {
        // Check if the structure actually changed
        let mut changed = false;
        for (i, elem) in arr.iter().enumerate() {
            if elem.as_eq_value() != flattened[i].as_eq_value() {
                changed = true;
                break;
            }
        }
        if !changed {
            return Ok(RObject::nil_rc());
        }
    }

    *this.array_borrow_mut()? = flattened;
    Ok(this)
}

#[test]
fn test_mrb_array_size() {
    use crate::yamrb::*;

    let mut vm = VM::empty();

    let data = Rc::new(RObject::array(vec![]));
    let ret = helpers::mrb_funcall(&mut vm, Some(data.clone()), "size", &[]).expect("size failed");
    let ret: i64 = ret.as_ref().try_into().expect("size is not integer");
    assert_eq!(ret, 0);

    mrb_array_push(data.clone(), &[Rc::new(RObject::integer(1))]).expect("push failed");
    mrb_array_push(data.clone(), &[Rc::new(RObject::integer(2))]).expect("push failed");
    mrb_array_push(data.clone(), &[Rc::new(RObject::integer(3))]).expect("push failed");

    let ret = helpers::mrb_funcall(&mut vm, Some(data), "size", &[]).expect("size failed");
    let ret: i64 = ret.as_ref().try_into().expect("size is not integer");
    assert_eq!(ret, 3);
}

fn array_compare(
    vm: &mut VM,
    args: &[Rc<RObject>],
    method: &'static str,
) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let [other] = vm.native_args(args) else {
        return Err(Error::ArgumentError("expected one argument".into()));
    };
    let ordered = method == "<=>";
    let RValue::Array(right) = &other.value else {
        return Ok(if ordered {
            RObject::nil_rc()
        } else {
            RObject::boolean_rc(false)
        });
    };
    let tie = || {
        if ordered {
            RObject::integer_rc(0)
        } else {
            RObject::boolean_rc(true)
        }
    };
    if Rc::ptr_eq(&this, other) {
        return Ok(tie());
    }
    Ok(
        super::collection::nonrecursive(vm, &this, other, method, |vm| {
            let left: Vec<Rc<RObject>> = this.as_ref().try_into()?;
            let right = right.borrow().clone();
            if !ordered && left.len() != right.len() {
                return Ok(RObject::boolean_rc(false));
            }
            for (a, b) in left.iter().zip(&right) {
                if ordered {
                    let sign = mrb_funcall(vm, Some(a.clone()), method, std::slice::from_ref(b))?;
                    if !matches!(sign.value, RValue::Integer(0)) {
                        return Ok(sign);
                    }
                } else if !super::collection::equal(vm, a, b, method)? {
                    return Ok(RObject::boolean_rc(false));
                }
            }
            Ok(if ordered {
                RObject::integer_rc(left.len().cmp(&right.len()) as i64)
            } else {
                tie()
            })
        })?
        .unwrap_or_else(tie),
    )
}

fn index_number(value: &Rc<RObject>) -> Result<i64, Error> {
    match value.value {
        RValue::Integer(n) => Ok(n),
        RValue::Float(n) if n >= i64::MIN as f64 && n < -(i64::MIN as f64) => Ok(n as i64),
        RValue::Float(_) => Err(Error::RangeError("float out of range".into())),
        _ => Err(Error::TypeMismatch),
    }
}

fn array_slice(args: &[Rc<RObject>], len: usize) -> Result<(i64, Option<i64>), Error> {
    let len = len as i64;
    let normalize = |index| if index < 0 { len + index } else { index };
    match args {
        [range] if matches!(range.value, RValue::Range(..)) => {
            let RValue::Range(beg, end, excl) = &range.value else {
                unreachable!()
            };
            let beg = if beg.is_nil() {
                0
            } else {
                normalize(index_number(beg)?)
            };
            let end = if end.is_nil() {
                len
            } else {
                normalize(index_number(end)?).saturating_add(i64::from(!excl))
            };
            Ok((beg, Some(end.saturating_sub(beg).max(0))))
        }
        [index] => Ok((normalize(index_number(index)?), None)),
        [start, count] => Ok((normalize(index_number(start)?), Some(index_number(count)?))),
        _ => Err(Error::ArgumentError("wrong number of arguments".into())),
    }
}

fn array_index(vm: &mut VM, args: &[Rc<RObject>], reverse: bool) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let block = vm.native_block.clone();
    let args = vm.native_args(args);
    super::module::arity(args.len(), usize::from(block.is_none()), 1)?;
    let arg = args.first().cloned();
    let RValue::Array(items) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    let mut i = if reverse { items.borrow().len() } else { 0 };
    loop {
        if reverse {
            i = i.min(items.borrow().len());
            if i == 0 {
                break;
            }
            i -= 1;
        }
        let Some(item) = items.borrow().get(i).cloned() else {
            break;
        };
        let found = if let Some(arg) = &arg {
            super::collection::equal(vm, &item, arg, "==")?
        } else if let Some(block) = &block {
            mrb_call_block(vm, block.clone(), None, &[item], 0)?.is_truthy()
        } else {
            return Err(Error::ArgumentError("expected a value or block".into()));
        };
        if found {
            return Ok(RObject::integer_rc(i as i64));
        }
        if !reverse {
            i += 1;
        }
    }
    Ok(RObject::nil_rc())
}

fn array_hash(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    let this = vm.getself()?;
    let code = super::collection::nonrecursive(vm, &this, &this, "hash", |vm| {
        let mut code = 1i64;
        let items: Vec<Rc<RObject>> = this.as_ref().try_into()?;
        for item in items {
            let part: i64 = mrb_funcall(vm, Some(item), "hash", &[])?
                .as_ref()
                .try_into()?;
            code = code.wrapping_mul(31).wrapping_add(part);
        }
        Ok(code)
    })?;
    Ok(RObject::integer_rc(code.unwrap_or(0)))
}

#[test]
fn emptied_heap_array_and_its_copy_can_grow_independently() {
    let mut vm = VM::empty();
    let array = RObject::array(vec![RObject::nil_rc(); 200]).to_refcount_assigned();
    for _ in 0..200 {
        mrb_funcall(&mut vm, Some(array.clone()), "pop", &[]).unwrap();
    }
    assert!(array.array_borrow_mut().unwrap().capacity() >= 200);
    let copy = mrb_funcall(&mut vm, Some(array.clone()), "dup", &[]).unwrap();
    mrb_funcall(
        &mut vm,
        Some(array.clone()),
        "push",
        &[RObject::integer_rc(1)],
    )
    .unwrap();
    mrb_funcall(
        &mut vm,
        Some(copy.clone()),
        "push",
        &[RObject::integer_rc(2)],
    )
    .unwrap();
    assert_eq!(
        array.array_borrow_mut().unwrap()[0].as_eq_value(),
        RObject::integer_rc(1).as_eq_value()
    );
    assert_eq!(
        copy.array_borrow_mut().unwrap()[0].as_eq_value(),
        RObject::integer_rc(2).as_eq_value()
    );
}
