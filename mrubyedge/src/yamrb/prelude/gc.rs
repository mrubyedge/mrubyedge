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
