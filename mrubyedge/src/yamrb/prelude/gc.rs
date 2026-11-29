//! Reference counting releases acyclic Ruby values immediately. The cycle
//! pass subtracts references between tracked containers, then retains every
//! value reachable from a Rust, VM or untracked root.
use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    rc::{Rc, Weak},
};

use super::super::{helpers::mrb_define_singleton_cmethod, value::*, vm::VM};
use crate::Error;

#[derive(Debug)]
pub(crate) struct Heap {
    objects: RefCell<Vec<Weak<RObject>>>,
    disabled: Cell<bool>,
    interval_ratio: Cell<i32>,
    step_ratio: Cell<i32>,
    step_limit: Cell<i32>,
    malloc_threshold: Cell<i32>,
    generational: Cell<bool>,
    bytes: Cell<usize>,
    allocations: Cell<usize>,
    next_collection: Cell<usize>,
    cycles: Cell<usize>,
}

impl Default for Heap {
    fn default() -> Self {
        Self {
            objects: Default::default(),
            disabled: Cell::new(false),
            interval_ratio: Cell::new(200),
            step_ratio: Cell::new(200),
            step_limit: Cell::new(0),
            malloc_threshold: Cell::new(1 << 20),
            generational: Cell::new(true),
            bytes: Cell::new(0),
            allocations: Cell::new(0),
            next_collection: Cell::new(1024),
            cycles: Cell::new(0),
        }
    }
}

thread_local! {
    static ACTIVE: RefCell<Option<Rc<Heap>>> = const { RefCell::new(None) };
}

pub(crate) struct ActiveHeap(Option<Rc<Heap>>);

impl ActiveHeap {
    pub(crate) fn enter(heap: &Rc<Heap>) -> Self {
        Self(ACTIVE.with(|active| active.replace(Some(heap.clone()))))
    }
}

impl Drop for ActiveHeap {
    fn drop(&mut self) {
        ACTIVE.with(|active| active.replace(self.0.take()));
    }
}

pub(crate) fn track(value: &Rc<RObject>) {
    ACTIVE.with_borrow(|active| {
        let Some(heap) = active else { return };
        heap.objects.borrow_mut().push(Rc::downgrade(value));
        let bytes = match &value.value {
            RValue::String(s, _) => s.borrow().capacity(),
            RValue::Array(items) => items.borrow().capacity() * size_of::<Rc<RObject>>(),
            _ => 0,
        };
        heap.bytes.set(
            heap.bytes
                .get()
                .saturating_add(size_of::<RObject>() + bytes),
        );
        heap.allocations.set(heap.allocations.get() + 1);
    });
}

impl Heap {
    /// Collect only at safe points between instructions, after native code
    /// releases any temporary borrows of the Ruby containers.
    pub(crate) fn step(&self) {
        if self.disabled.get() {
            return;
        }
        let threshold = self.malloc_threshold.get() as usize;
        if self.allocations.get() >= self.next_collection.get()
            || (threshold != 0 && self.bytes.get() >= threshold)
        {
            self.collect(false);
        }
    }

    fn collect(&self, _full: bool) {
        let mut weak = self.objects.borrow_mut();
        weak.retain(|object| object.strong_count() > 0);
        self.bytes.set(0);
        self.allocations.set(0);
        self.next_collection.set(
            (weak
                .len()
                .saturating_mul(self.interval_ratio.get() as usize)
                / 100)
                .max(1024),
        );
    }
}

pub(crate) fn initialize(vm: &mut VM) {
    vm.define_module("GC", None);
    let object = vm.consts["GC"].clone();
    for (name, disabled) in [("enable", false), ("disable", true)] {
        mrb_define_singleton_cmethod(
            vm,
            object.clone(),
            name,
            Box::new(move |vm, _| Ok(RObject::boolean_rc(vm.heap.disabled.replace(disabled)))),
        );
    }
    mrb_define_singleton_cmethod(
        vm,
        object.clone(),
        "start",
        Box::new(|vm, _| {
            vm.heap.collect(true);
            Ok(RObject::nil_rc())
        }),
    );
    mrb_define_singleton_cmethod(
        vm,
        object.clone(),
        "stat",
        Box::new(|vm, _| {
            let live = vm
                .heap
                .objects
                .borrow()
                .iter()
                .filter(|o| o.strong_count() > 0)
                .count();
            let mut hash = RHash::default();
            for (name, n) in [("live", live), ("malloc_increase", vm.heap.bytes.get())] {
                let key = RObject::symbol(name.into()).to_refcount_assigned();
                hash.insert(key.as_hash_key()?, (key, RObject::integer_rc(n as i64)));
            }
            Ok(RObject::hash(hash).to_refcount_assigned())
        }),
    );
    type Ratio = fn(&Heap) -> &Cell<i32>;
    for (name, get, min) in [
        ("interval_ratio", (|h| &h.interval_ratio) as Ratio, 1),
        ("step_ratio", (|h| &h.step_ratio) as Ratio, 1),
        ("step_limit", (|h| &h.step_limit) as Ratio, 0),
        ("malloc_threshold", (|h| &h.malloc_threshold) as Ratio, 0),
    ] {
        mrb_define_singleton_cmethod(
            vm,
            object.clone(),
            name,
            Box::new(move |vm, _| Ok(RObject::integer_rc(i64::from(get(&vm.heap).get())))),
        );
        mrb_define_singleton_cmethod(
            vm,
            object.clone(),
            &format!("{name}="),
            Box::new(move |vm, args| {
                let [arg] = vm.native_args(args) else {
                    return Err(Error::ArgumentError("expected one integer".into()));
                };
                let n = i64::try_from(arg.as_ref())?;
                let n = i32::try_from(n)
                    .ok()
                    .filter(|n| *n >= min)
                    .ok_or_else(|| Error::ArgumentError(format!("invalid {name}")))?;
                get(&vm.heap).set(n);
                Ok(arg.clone())
            }),
        );
    }
    mrb_define_singleton_cmethod(
        vm,
        object.clone(),
        "generational_mode",
        Box::new(|vm, _| Ok(RObject::boolean_rc(vm.heap.generational.get()))),
    );
    mrb_define_singleton_cmethod(
        vm,
        object,
        "generational_mode=",
        Box::new(|vm, args| {
            let [arg] = vm.native_args(args) else {
                return Err(Error::ArgumentError("expected one argument".into()));
            };
            vm.heap.generational.set(arg.is_truthy());
            Ok(RObject::boolean_rc(arg.is_truthy()))
        }),
    );
}
