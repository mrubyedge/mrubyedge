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

    fn collect(&self, full: bool) {
        let mut weak = self.objects.borrow_mut();
        weak.retain(|object| object.strong_count() > 0);
        let generation = self.cycles.get();
        self.cycles.set(generation.wrapping_add(1));
        // Refcount sweeps of young objects are cheap; periodically trace all
        // survivors for cycles. GC.start always traces the whole heap.
        if full || !self.generational.get() || generation.is_multiple_of(8) {
            let budget = if full || self.step_limit.get() == 0 {
                weak.len()
            } else {
                (self.step_limit.get() as usize)
                    .saturating_mul(self.step_ratio.get() as usize)
                    .div_ceil(100)
                    .min(weak.len())
            };
            let values: Vec<_> = weak.iter().take(budget).filter_map(Weak::upgrade).collect();
            if budget < weak.len() {
                weak.rotate_left(budget);
            }
            // Dropping a captured host value may run its destructor. Release the
            // registry borrow before clearing unreachable Ruby containers.
            drop(weak);
            let _ = trace_cycles(&values);
            drop(values);
            weak = self.objects.borrow_mut();
            weak.retain(|object| object.strong_count() > 0);
        }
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

/// Visit the Ruby-owned object references. Environment and native captures
/// have separate ownership and are accounted for by the caller.
fn visit_object(value: &RObject, mut visit: impl FnMut(&Rc<RObject>)) -> Option<()> {
    value
        .ivar
        .try_borrow_mut()
        .ok()?
        .values()
        .for_each(&mut visit);
    match &value.value {
        RValue::Array(items) => items.try_borrow_mut().ok()?.iter().for_each(visit),
        RValue::Hash(hash) => {
            let hash = hash.try_borrow_mut().ok()?;
            hash.default
                .iter()
                .chain(&hash.default_proc)
                .for_each(&mut visit);
            for (key, element) in hash.values() {
                visit(key);
                visit(element);
            }
        }
        RValue::Range(start, end, _) => {
            visit(start);
            visit(end);
        }
        RValue::Proc(proc) => {
            if let Some(receiver) = &proc.block_self {
                visit(receiver);
            }
        }
        _ => {}
    }
    Some(())
}

fn reachable(references: &[usize], outgoing: &[Vec<usize>]) -> Vec<bool> {
    // Each node has exactly one temporary reference owned by this pass.
    let mut roots: Vec<_> = references
        .iter()
        .enumerate()
        .filter_map(|(i, &count)| (count > 1).then_some(i))
        .collect();
    let mut live = vec![false; references.len()];
    while let Some(i) = roots.pop() {
        if !std::mem::replace(&mut live[i], true) {
            roots.extend_from_slice(&outgoing[i]);
        }
    }

    live
}

fn trace_cycles(values: &[Rc<RObject>]) -> Option<()> {
    let indices: RHashMap<_, _> = values
        .iter()
        .enumerate()
        .map(|(i, value)| (Rc::as_ptr(value), i))
        .collect();
    let mut environments = Vec::new();
    let mut env_indices = RHashMap::default();
    for value in values {
        if let RValue::Proc(proc) = &value.value {
            let mut next = proc.environ.as_ref();
            while let Some(env) = next {
                let position = values.len() + environments.len();
                if env_indices.contains_key(&Rc::as_ptr(env)) {
                    break;
                }
                env_indices.insert(Rc::as_ptr(env), position);
                environments.push(env.clone());
                next = env.upper.as_ref();
            }
        }
    }
    let slot_start = values.len() + environments.len();
    let mut slots = Vec::new();
    let mut slot_indices = RHashMap::default();
    for env in &environments {
        slot_indices
            .entry(Rc::as_ptr(&env.special))
            .or_insert_with(|| {
                let index = slot_start + slots.len();
                slots.push(env.special.clone());
                index
            });
    }
    let mut references: Vec<_> = values
        .iter()
        .map(Rc::strong_count)
        .chain(environments.iter().map(Rc::strong_count))
        .chain(slots.iter().map(Rc::strong_count))
        .collect();
    let mut outgoing = vec![Vec::new(); references.len()];
    let mut edge = |from: usize, to: usize| {
        outgoing[from].push(to);
        references[to] -= 1;
    };

    for (i, value) in values.iter().enumerate() {
        visit_object(value, |child| {
            if let Some(&j) = indices.get(&Rc::as_ptr(child)) {
                edge(i, j);
            }
        })?;
        if let RValue::Proc(proc) = &value.value
            && let Some(env) = &proc.environ
        {
            edge(i, env_indices[&Rc::as_ptr(env)]);
        }
    }
    for (i, env) in environments.iter().enumerate() {
        let from = values.len() + i;
        if let Some(upper) = &env.upper {
            edge(from, env_indices[&Rc::as_ptr(upper)]);
        }
        edge(from, slot_indices[&Rc::as_ptr(&env.special)]);
        if let Some(locals) = env.captured.try_borrow_mut().ok()?.as_ref() {
            for value in locals.iter().flatten() {
                if let Some(&to) = indices.get(&Rc::as_ptr(value)) {
                    edge(from, to);
                }
            }
        }
    }
    for (i, slot) in slots.iter().enumerate() {
        if let Some(value) = slot.try_borrow_mut().ok()?.as_ref()
            && let Some(&to) = indices.get(&Rc::as_ptr(value))
        {
            edge(slot_start + i, to);
        }
    }

    let live = reachable(&references, &outgoing);
    for (i, env) in environments.iter().enumerate() {
        if !live[values.len() + i] {
            env.captured.borrow_mut().take();
        }
    }
    for (i, slot) in slots.iter().enumerate() {
        if !live[slot_start + i] {
            slot.borrow_mut().take();
        }
    }
    for (i, value) in values.iter().enumerate() {
        if live[i] {
            continue;
        }
        value.ivar.replace(IvarMap::default());
        match &value.value {
            RValue::Array(items) => items.borrow_mut().clear(),
            RValue::Hash(hash) => {
                // Hash#clear preserves defaults, but reclamation must release them.
                *hash.borrow_mut() = OrderedHash::default();
            }
            _ => {}
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yamrb::helpers::mrb_funcall;

    fn sibling_procs(vm: &mut VM) -> Vec<Rc<RObject>> {
        let source = r#"
          def make_pair
            a = b = nil
            a = -> { b }
            b = -> { a }
            [a, b]
          end
        "#;
        let binary = unsafe {
            mruby_compiler2_sys::MRubyCompiler2Context::new()
                .compile(source)
                .unwrap()
        };
        vm.eval_rite(&mut crate::rite::load(&binary).unwrap())
            .unwrap();
        let pair = mrb_funcall(vm, None, "make_pair", &[]).unwrap();
        pair.as_ref().try_into().unwrap()
    }

    #[test]
    fn collects_mutually_captured_procs() {
        let mut vm = VM::empty();
        let pair = sibling_procs(&mut vm);
        let children = pair.iter().map(Rc::downgrade).collect::<Vec<_>>();
        drop(pair);
        vm.heap.collect(true);
        assert!(children.iter().all(|child| child.upgrade().is_none()));
    }

    #[test]
    fn live_proc_keeps_a_shared_environment_and_its_sibling() {
        let mut vm = VM::empty();
        let mut pair = sibling_procs(&mut vm);
        let second = Rc::downgrade(&pair.pop().unwrap());
        let first = pair.pop().unwrap();
        vm.heap.collect(true);
        let value = mrb_funcall(&mut vm, Some(first.clone()), "call", &[]).unwrap();
        assert!(Rc::ptr_eq(&value, &second.upgrade().unwrap()));
        let answer = mrb_funcall(&mut vm, Some(value), "call", &[]).unwrap();
        assert!(Rc::ptr_eq(&answer, &first));
    }

    #[test]
    fn collects_a_cycle_through_a_hash_default() {
        let vm = VM::empty();
        let _active = ActiveHeap::enter(&vm.heap);
        let hash = RObject::ordered_hash(OrderedHash::default()).to_refcount_assigned();
        hash.hash_borrow_mut().unwrap().default = Some(hash.clone());
        let weak = Rc::downgrade(&hash);
        vm.heap.collect(true);
        assert!(Rc::ptr_eq(&hash, &weak.upgrade().unwrap()));
        drop(hash);
        vm.heap.collect(true);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn defers_collection_when_a_host_borrows_a_container_during_reentry() {
        let mut vm = VM::empty();
        let _active = ActiveHeap::enter(&vm.heap);
        let array = RObject::array(vec![]).to_refcount_assigned();
        let cycle = RObject::array(vec![]).to_refcount_assigned();
        let weak = Rc::downgrade(&cycle);
        let RValue::Array(items) = &cycle.value else {
            unreachable!()
        };
        items.borrow_mut().push(cycle.clone());
        drop(cycle);

        let gc = vm.consts["GC"].clone();
        let RValue::Array(items) = &array.value else {
            unreachable!()
        };
        {
            let mut held = items.borrow_mut();
            mrb_funcall(&mut vm, Some(gc.clone()), "start", &[]).unwrap();
            assert!(weak.upgrade().is_some());
            held.push(RObject::integer_rc(7));
        }
        mrb_funcall(&mut vm, Some(gc), "start", &[]).unwrap();
        assert!(weak.upgrade().is_none());
        assert!(matches!(items.borrow()[0].value, RValue::Integer(7)));
    }
}
