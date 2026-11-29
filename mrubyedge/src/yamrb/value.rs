use std::any::Any;
use std::cell::Cell;
use std::rc::Weak;
use std::{cell::RefCell, fmt::Debug, rc::Rc};

use crate::Error;

use super::shared_memory::SharedMemory;
use super::vm::{ENV, IREP, VM};

/// Tag that identifies each runtime object variant handled by the VM.
#[derive(Debug, Clone, Copy)]
pub enum RType {
    Bool,
    Symbol,
    Integer,
    Float,
    Class,
    Module,
    Instance,
    Proc,
    Array,
    Hash,
    String,
    Range,
    SharedMemory,
    Data,
    Exception,
    Nil,
}

pub type RHashMap<K, V> = fnv::FnvHashMap<K, V>;
pub type RHashSet<K> = fnv::FnvHashSet<K>;
pub type RHash = fnv::FnvHashMap<ValueHasher, (Rc<RObject>, Rc<RObject>)>;

pub type HashPair = (Rc<RObject>, Rc<RObject>);

/// Ruby Hash iteration follows insertion order. Serial numbers let iterators
/// resume after deletion without keeping a borrow across a Ruby callback.
#[derive(Debug, Clone, Default)]
pub struct OrderedHash {
    index: RHashMap<ValueHasher, u64>,
    rows: std::collections::BTreeMap<u64, (ValueHasher, HashPair)>,
    next_id: u64,
    pub(crate) version: u64,
    pub(crate) default: Option<Rc<RObject>>,
    pub(crate) default_proc: Option<Rc<RObject>>,
}

impl FromIterator<(ValueHasher, HashPair)> for OrderedHash {
    fn from_iter<I: IntoIterator<Item = (ValueHasher, HashPair)>>(iter: I) -> Self {
        let mut result = Self::default();
        for (key, pair) in iter {
            result.insert(key, pair);
        }
        result
    }
}

impl OrderedHash {
    pub fn len(&self) -> usize {
        self.index.len()
    }
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
    pub fn contains_key(&self, key: &ValueHasher) -> bool {
        self.index.contains_key(key)
    }
    pub fn get(&self, key: &ValueHasher) -> Option<&HashPair> {
        self.rows.get(self.index.get(key)?).map(|(_, pair)| pair)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&ValueHasher, &HashPair)> {
        self.rows.values().map(|(key, pair)| (key, pair))
    }
    pub fn values(&self) -> impl Iterator<Item = &HashPair> {
        self.iter().map(|(_, pair)| pair)
    }
    pub fn keys(&self) -> impl Iterator<Item = &ValueHasher> {
        self.iter().map(|(key, _)| key)
    }
    pub(crate) fn next_pair(&self, start: u64) -> Option<(u64, HashPair)> {
        self.rows
            .range(start..)
            .next()
            .map(|(id, (_, pair))| (*id, pair.clone()))
    }
    pub fn insert(&mut self, key: ValueHasher, pair: HashPair) {
        if let Some(id) = self.index.get(&key) {
            self.rows.get_mut(id).unwrap().1.1 = pair.1;
        } else {
            self.index.insert(key.clone(), self.next_id);
            self.rows.insert(self.next_id, (key, pair));
            self.next_id += 1;
            self.version = self.version.wrapping_add(1);
        }
    }
    pub fn remove(&mut self, key: &ValueHasher) -> Option<HashPair> {
        let id = self.index.remove(key)?;
        self.version = self.version.wrapping_add(1);
        self.rows.remove(&id).map(|(_, pair)| pair)
    }
    pub fn clear(&mut self) {
        self.index.clear();
        self.rows.clear();
        self.version = self.version.wrapping_add(1);
    }
}

/// Actual storage for Ruby values, including boxed objects and immediates.
#[derive(Debug, Clone)]
pub enum RValue {
    Bool(bool),
    Symbol(RSym),
    Integer(i64),
    Float(f64),
    Class(Rc<RClass>),
    Module(Rc<RModule>),
    Instance(RInstance),
    Proc(RProc),
    Array(RefCell<Vec<Rc<RObject>>>),
    Hash(RefCell<OrderedHash>),
    /// (bytes, is_utf8)
    /// FIXME: currently, we compare strings by bytes only, so is_utf8 is unused.
    String(RefCell<Vec<u8>>, Cell<bool>),
    Range(Rc<RObject>, Rc<RObject>, bool),
    SharedMemory(Rc<RefCell<SharedMemory>>),
    Data(Rc<RData>),
    Exception(Rc<RException>),
    Nil,
}

/// Canonical representation used when Ruby objects serve as Hash keys.
/// TODO: This will be used to implement Hash#hash and Hash#eql?.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ValueHasher {
    Bool(bool),
    Integer(i64),
    Float(Vec<u8>),
    Symbol(String),
    String(Vec<u8>),
    Class(String),
    Nil,
    Object(usize),
    Ruby(i64, usize),
}

/// Normalized form used to compare Ruby values for equality in tests and Hashes.
#[derive(Debug, Clone, PartialEq)]
pub enum ValueEquality {
    Bool(bool),
    Integer(i64),
    Float(f64),
    Symbol(String),
    String(Vec<u8>),
    Class(String),
    Range(Box<ValueEquality>, Box<ValueEquality>, bool),
    Array(Vec<ValueEquality>),
    KeyValue(ValueEqualityForKeyValue),
    ObjectID(u64),
    Nil,
}

/// Key-value specific equality helper storing both keys and resolved values.
#[derive(Debug, Clone)]
pub struct ValueEqualityForKeyValue(RHashSet<ValueHasher>, RHashMap<ValueHasher, ValueEquality>);

impl PartialEq for ValueEqualityForKeyValue {
    fn eq(&self, other: &Self) -> bool {
        if self.0 != other.0 {
            return false;
        }
        for key in self.0.iter() {
            if self.1.get(key) != other.1.get(key) {
                return false;
            }
        }
        true
    }
}

type IvarSlot = Option<(Rc<str>, u64, Rc<RObject>)>;

/// Open-addressing ivar table with stored FNV hashes. Ivar sets are tiny and
/// never delete entries, so linear probing with load-factor growth is fast
/// and simple, and reads can skip re-hashing by passing a precomputed hash
/// (the attr accessors compute each key's hash once).
#[derive(Debug, Clone)]
pub struct IvarMap {
    frozen: bool,
    class: Option<Rc<RClass>>,
    slots: Vec<IvarSlot>,
    len: usize,
}

impl IvarMap {
    pub fn new() -> Self {
        Self {
            frozen: false,
            class: None,
            slots: Vec::new(),
            len: 0,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Rc<RObject>> {
        self.get_hashed(key, crate::yamrb::vm::fnv_hash(key))
    }

    pub fn get_hashed(&self, key: &str, hash: u64) -> Option<&Rc<RObject>> {
        let cap = self.slots.len();
        if cap == 0 {
            return None;
        }
        let mut i = (hash as usize) % cap;
        loop {
            match &self.slots[i] {
                Some((k, h, v)) if *h == hash && **k == *key => return Some(v),
                None => return None,
                Some(_) => {
                    i = (i + 1) % cap;
                    if i == (hash as usize) % cap {
                        return None;
                    }
                }
            }
        }
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &Rc<RObject>> {
        self.slots.iter().flatten().map(|(_, _, value)| value)
    }

    pub fn keys(&self) -> impl Iterator<Item = &Rc<str>> {
        self.slots
            .iter()
            .filter_map(|s| s.as_ref().map(|(k, _, _)| k))
    }

    pub fn insert(&mut self, key: Rc<str>, value: Rc<RObject>) {
        let hash = crate::yamrb::vm::fnv_hash(&key);
        self.insert_hashed(key, hash, value);
    }

    pub fn insert_hashed(&mut self, key: Rc<str>, hash: u64, value: Rc<RObject>) {
        if self.slots.is_empty() || (self.len + 1) * 10 >= self.slots.len() * 7 {
            self.grow();
        }
        let cap = self.slots.len();
        let mut i = (hash as usize) % cap;
        loop {
            match &self.slots[i] {
                Some((k, h, _)) if *h == hash && *k == key => {
                    self.slots[i] = Some((key, hash, value));
                    return;
                }
                None => {
                    self.slots[i] = Some((key, hash, value));
                    self.len += 1;
                    return;
                }
                Some(_) => {
                    i = (i + 1) % cap;
                }
            }
        }
    }

    pub(crate) fn thaw(&mut self) {
        self.frozen = false;
    }
    pub(crate) fn remove(&mut self, key: &str) -> Option<Rc<RObject>> {
        let index = self
            .slots
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|(k, _, _)| k.as_ref() == key))?;
        let (_, _, value) = self.slots[index].take()?;
        let old = std::mem::take(&mut self.slots);
        self.len = 0;
        for (key, hash, v) in old.into_iter().flatten() {
            self.insert_hashed(key, hash, v);
        }
        Some(value)
    }

    fn grow(&mut self) {
        let new_cap = if self.slots.is_empty() {
            4
        } else {
            self.slots.len() * 2
        };
        let old = std::mem::replace(&mut self.slots, (0..new_cap).map(|_| None).collect());
        self.len = 0;
        for slot in old.into_iter().flatten() {
            let (k, h, v) = slot;
            self.insert_hashed(k, h, v);
        }
    }
}

impl Default for IvarMap {
    fn default() -> Self {
        Self::new()
    }
}

/// Heap-allocated Ruby object wrapper containing type tag, value, and object id.
#[derive(Debug, Clone)]
pub struct RObject {
    pub tt: RType,
    pub value: RValue,
    pub object_id: Cell<u64>,

    pub singleton_class: RefCell<Option<Rc<RClass>>>,

    pub ivar: RefCell<IvarMap>,
}

const UNSET_OBJECT_ID: u64 = u64::MAX;

// Shared instances for MRI immediates: nil, true, false and small integers.
// Their object_id is value-derived (4, 20, 0, n*2+1), so sharing never
// changes identity semantics. Per-thread because Rc<RObject> is !Sync, and
// replaced with fresh instances on every VM construction so mutable state
// written on a cached object can never carry into a later VM on the same
// thread.
struct Flyweights {
    nil: Rc<RObject>,
    true_: Rc<RObject>,
    false_: Rc<RObject>,
    small_ints: Vec<Rc<RObject>>,
}

impl Flyweights {
    fn fresh() -> Self {
        Self {
            nil: Rc::new(RObject::nil()),
            true_: Rc::new(RObject::boolean(true)),
            false_: Rc::new(RObject::boolean(false)),
            small_ints: (0..=255).map(|n| Rc::new(RObject::integer(n))).collect(),
        }
    }
}

thread_local! {
    static FLYWEIGHTS: RefCell<Flyweights> = RefCell::new(Flyweights::fresh());
}

impl Drop for RObject {
    fn drop(&mut self) {
        // Dropping Vec<Rc<RObject>> recursively would overflow the native
        // stack when the last owner of a deeply nested array goes away.
        let RValue::Array(items) = &mut self.value else {
            return;
        };
        let mut pending = std::mem::take(items.get_mut());
        while let Some(child) = pending.pop() {
            if Rc::strong_count(&child) == 1
                && let RValue::Array(nested) = &child.value
            {
                pending.append(&mut nested.borrow_mut());
            }
        }
    }
}

impl RObject {
    pub fn nil() -> Self {
        RObject {
            tt: RType::Nil,
            value: RValue::Nil,
            object_id: 4.into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn boolean(b: bool) -> Self {
        RObject {
            tt: RType::Bool,
            value: RValue::Bool(b),
            object_id: (if b { 20 } else { 0 }).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn symbol(sym: RSym) -> Self {
        let id = crate::yamrb::vm::fnv_hash(&sym.name).wrapping_shl(8) | 0x0e;
        RObject {
            tt: RType::Symbol,
            value: RValue::Symbol(sym),
            object_id: id.into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn integer(n: i64) -> Self {
        let object_id = if (i32::MAX as i64) <= n || n <= (i32::MIN as i64) {
            UNSET_OBJECT_ID
        } else {
            (n * 2) as u64 + 1
        };

        RObject {
            tt: RType::Integer,
            value: RValue::Integer(n),
            object_id: object_id.into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn float(f: f64) -> Self {
        RObject {
            tt: RType::Float,
            value: RValue::Float(f),
            object_id: (if f.is_nan() {
                UNSET_OBJECT_ID
            } else {
                f.to_bits()
            })
            .into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn string(s: String) -> Self {
        Self::string_from_bytes(s.into_bytes(), true)
    }

    pub fn string_from_vec(v: Vec<u8>) -> Self {
        Self::string_from_bytes(v, false)
    }

    pub fn string_from_bytes(v: Vec<u8>, utf8: bool) -> Self {
        RObject {
            tt: RType::String,
            value: RValue::String(RefCell::new(v), Cell::new(utf8)),
            object_id: (UNSET_OBJECT_ID).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn array(v: Vec<Rc<RObject>>) -> Self {
        RObject {
            tt: RType::Array,
            value: RValue::Array(RefCell::new(v)),
            object_id: (UNSET_OBJECT_ID).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn hash(h: RHash) -> Self {
        Self::ordered_hash(h.into_iter().collect())
    }

    pub(crate) fn ordered_hash(h: OrderedHash) -> Self {
        RObject {
            tt: RType::Hash,
            value: RValue::Hash(RefCell::new(h)),
            object_id: (UNSET_OBJECT_ID).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn range(start: Rc<RObject>, end: Rc<RObject>, exclusive: bool) -> Self {
        RObject {
            tt: RType::Range,
            value: RValue::Range(start, end, exclusive),
            object_id: (UNSET_OBJECT_ID).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn class(c: Rc<RClass>, vm: &mut VM) -> Rc<Self> {
        let key = Rc::as_ptr(&c.module) as usize;
        vm.class_object_table
            .entry(key)
            .or_insert_with(|| Self::newclass(c))
            .clone()
    }

    fn newclass(c: Rc<RClass>) -> Rc<Self> {
        RObject {
            tt: RType::Class,
            value: RValue::Class(c),
            object_id: (UNSET_OBJECT_ID).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
        .to_refcount_assigned()
    }

    pub fn class_singleton(c: Rc<RClass>, vm: &mut VM) -> Rc<RClass> {
        let class_obj = Self::class(c, vm);
        class_obj.initialize_or_get_singleton_class_for_class(vm)
    }

    pub fn module(m: Rc<RModule>) -> Self {
        RObject {
            tt: RType::Module,
            value: RValue::Module(m),
            object_id: (UNSET_OBJECT_ID).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn class_or_module(c: Rc<RModule>, vm: &mut VM) -> Rc<Self> {
        match c.as_ref().underlying.borrow().as_ref() {
            Some(weak_class) => {
                if let Some(class) = weak_class.upgrade() {
                    RObject::class(class, vm)
                } else {
                    panic!("[BUG] Class weak reference is dead");
                }
            }
            None => vm
                .class_object_table
                .entry(Rc::as_ptr(&c) as usize)
                .or_insert_with(|| RObject::module(c.clone()).to_refcount_assigned())
                .clone(),
        }
    }

    pub fn instance(c: Rc<RClass>) -> Self {
        RObject {
            tt: RType::Instance,
            value: RValue::Instance(RInstance {
                class: c,
                ref_count: 1,
            }),
            object_id: (UNSET_OBJECT_ID).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn proc(p: RProc) -> Self {
        RObject {
            tt: RType::Proc,
            value: RValue::Proc(p),
            object_id: (UNSET_OBJECT_ID).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn exception(e: Rc<RException>) -> Self {
        RObject {
            tt: RType::Exception,
            value: RValue::Exception(e.clone()),
            object_id: (Rc::as_ptr(&e) as u64).into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
    }

    pub fn to_refcount_assigned(self) -> Rc<Self> {
        let object = Rc::new(self).with_assigned_object_id();
        super::prelude::gc::track(&object);
        object
    }

    pub(crate) fn with_assigned_object_id(self: Rc<Self>) -> Rc<Self> {
        if self.object_id.get() == UNSET_OBJECT_ID {
            self.object_id.set(Rc::as_ptr(&self) as u64);
        }
        self
    }

    /// Shared instance for nil (object_id 4).
    pub fn nil_rc() -> Rc<Self> {
        FLYWEIGHTS.with(|f| f.borrow().nil.clone())
    }

    /// Shared instance for true (object_id 20) or false (object_id 0).
    pub fn boolean_rc(b: bool) -> Rc<Self> {
        FLYWEIGHTS.with(|f| {
            let f = f.borrow();
            if b { f.true_.clone() } else { f.false_.clone() }
        })
    }

    /// Shared instance for small integers 0..=255 (object_id n*2+1); larger
    /// values allocate a fresh instance as before.
    pub fn integer_rc(n: i64) -> Rc<Self> {
        if (0..=255).contains(&n) {
            FLYWEIGHTS.with(|f| f.borrow().small_ints[n as usize].clone())
        } else {
            Rc::new(RObject::integer(n))
        }
    }

    /// Replaces the shared immediate instances with fresh ones. Called on
    /// every VM construction: anything mutable written on a cached object
    /// (ivars are the one path that can reach them) stays with the old
    /// instance and cannot carry into the new VM.
    pub fn reset_flyweights() {
        FLYWEIGHTS.with(|f| *f.borrow_mut() = Flyweights::fresh());
    }

    pub fn is_falsy(&self) -> bool {
        match self.tt {
            RType::Nil => true,
            RType::Bool => match self.value {
                RValue::Bool(b) => !b,
                _ => false,
            },
            _ => false,
        }
    }

    pub fn is_truthy(&self) -> bool {
        !self.is_falsy()
    }

    pub fn is_nil(&self) -> bool {
        matches!(self.tt, RType::Nil)
    }

    /// MRI immediates share one instance per value, so they must never
    /// carry per-instance state (singleton class).
    pub fn is_immediate(&self) -> bool {
        matches!(self.tt, RType::Nil | RType::Bool | RType::Integer)
    }

    pub(crate) fn dup_object(&self) -> Rc<Self> {
        let copy = self.clone();
        copy.object_id.set(UNSET_OBJECT_ID);
        copy.singleton_class.replace(None);
        copy.to_refcount_assigned()
    }

    pub(crate) fn same_identity(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        match (&self.value, &other.value) {
            (RValue::Class(a), RValue::Class(b)) => Rc::ptr_eq(a, b),
            (RValue::Module(a), RValue::Module(b)) => Rc::ptr_eq(a, b),
            (RValue::Exception(a), RValue::Exception(b)) => Rc::ptr_eq(a, b),
            (RValue::Float(a), RValue::Float(b)) => !a.is_nan() && a.to_bits() == b.to_bits(),
            (RValue::Integer(a), RValue::Integer(b)) => a == b,
            (RValue::Symbol(a), RValue::Symbol(b)) => a == b,
            (RValue::Nil, RValue::Nil) => true,
            (RValue::Bool(a), RValue::Bool(b)) => a == b,
            _ => false,
        }
    }

    pub fn freeze(&self) {
        self.ivar.borrow_mut().frozen = true;
    }

    pub fn is_frozen(&self) -> bool {
        self.is_immediate()
            || matches!(self.tt, RType::Float | RType::Symbol)
            || self.ivar.borrow().frozen
    }

    pub fn check_frozen(&self) -> Result<(), Error> {
        if self.is_frozen() {
            Err(Error::TaggedError(
                "FrozenError".into(),
                "can't modify frozen object".into(),
            ))
        } else {
            Ok(())
        }
    }

    pub(crate) fn namespace(&self) -> Result<Rc<RModule>, Error> {
        match &self.value {
            RValue::Class(c) => Ok(c.module.clone()),
            RValue::Module(m) => Ok(m.clone()),
            _ => Err(Error::TypeMismatch),
        }
    }

    pub fn is_main(&self) -> bool {
        matches!(self.tt, RType::Instance) && self.object_id.get() == 0
    }

    /// Stores an ivar. `key` may be an already-shared `Rc<str>` (zero copy,
    /// used by the attr_accessor hot path) or a plain `&str` (copied once).
    pub fn set_ivar(&self, key: impl Into<Rc<str>>, value: Rc<RObject>) {
        self.ivar.borrow_mut().insert(key.into(), value);
    }

    pub fn get_ivar(&self, key: &str) -> Rc<RObject> {
        self.ivar
            .borrow()
            .get(key)
            .cloned()
            .unwrap_or_else(RObject::nil_rc)
    }

    /// Ivar read with a caller-supplied FNV-1a hash of `key`, so the attr
    /// accessors hash once per definition instead of once per read.
    pub fn get_ivar_hashed(&self, key: &str, hash: u64) -> Rc<RObject> {
        self.ivar
            .borrow()
            .get_hashed(key, hash)
            .cloned()
            .unwrap_or_else(RObject::nil_rc)
    }

    /// Ivar write with a caller-supplied FNV-1a hash of `key`; see
    /// [`Self::get_ivar_hashed`].
    pub fn set_ivar_hashed(&self, key: Rc<str>, hash: u64, value: Rc<RObject>) {
        self.ivar.borrow_mut().insert_hashed(key, hash, value);
    }

    // TODO: implment Object#hash
    pub fn as_hash_key(&self) -> Result<ValueHasher, Error> {
        match &self.value {
            RValue::Nil => Ok(ValueHasher::Nil),
            RValue::Float(f) if f.is_nan() => Ok(ValueHasher::Object(self as *const Self as usize)),
            RValue::Float(f) if *f == 0.0 => Ok(ValueHasher::Float(vec![0; 8])),
            RValue::Bool(b) => Ok(ValueHasher::Bool(*b)),
            RValue::Integer(i) => Ok(ValueHasher::Integer(*i)),
            RValue::Float(f) => Ok(ValueHasher::Float(f.to_be_bytes().to_vec())),
            RValue::Symbol(s) => Ok(ValueHasher::Symbol(s.name.clone())),
            RValue::String(s, _) => Ok(ValueHasher::String(s.borrow().clone())),
            RValue::Class(c) => Ok(ValueHasher::Object(Rc::as_ptr(c) as usize)),
            _ => Err(Error::TypeMismatch),
        }
    }

    pub fn as_eq_value(&self) -> ValueEquality {
        match &self.value {
            RValue::Bool(b) => ValueEquality::Bool(*b),
            RValue::Integer(i) => ValueEquality::Integer(*i),
            RValue::Float(f) => ValueEquality::Float(*f),
            RValue::Symbol(s) => ValueEquality::Symbol(s.name.clone()),
            RValue::String(s, _) => ValueEquality::String(s.borrow().clone()),
            RValue::Class(c) => ValueEquality::Class(c.sym_id.name.clone()),
            RValue::Range(s, e, ex) => {
                ValueEquality::Range(Box::new(s.as_eq_value()), Box::new(e.as_eq_value()), *ex)
            }
            RValue::Array(a) => {
                let arr = a.borrow().iter().map(|v| v.as_eq_value()).collect();
                ValueEquality::Array(arr)
            }
            RValue::Hash(ha) => {
                let keys: RHashSet<_> = ha.borrow().keys().cloned().collect();
                ValueEquality::KeyValue(ValueEqualityForKeyValue(
                    keys,
                    ha.borrow()
                        .iter()
                        .map(|(k, (_, v))| (k.clone(), v.as_ref().as_eq_value()))
                        .collect(),
                ))
            }
            RValue::Nil => ValueEquality::Nil,
            _ => ValueEquality::ObjectID(self.object_id.get()),
        }
    }

    pub fn with_class(mut self, class: Rc<RClass>) -> Self {
        self.ivar.get_mut().class = Some(class);
        self
    }

    pub fn get_class(&self, vm: &VM) -> Rc<RClass> {
        if let Some(class) = &self.ivar.borrow().class {
            return class.clone();
        }
        match &self.value {
            RValue::Class(_) => vm.get_class_by_name("Class"),
            RValue::Module(_) => vm.get_class_by_name("Module"),
            RValue::Instance(i) => i.class.clone(),
            RValue::Bool(b) => {
                if *b {
                    vm.get_class_by_name("TrueClass")
                } else {
                    vm.get_class_by_name("FalseClass")
                }
            }
            RValue::Symbol(_) => vm.get_class_by_name("Symbol"),
            RValue::Integer(_) => vm.get_class_by_name("Integer"),
            RValue::Float(_) => vm.get_class_by_name("Float"),
            RValue::Proc(_) => vm.get_class_by_name("Proc"),
            RValue::Array(_) => vm.get_class_by_name("Array"),
            RValue::Hash(_) => vm.get_class_by_name("Hash"),
            RValue::String(_, _) => vm.get_class_by_name("String"),
            RValue::Range(_, _, _) => vm.get_class_by_name("Range"),
            RValue::SharedMemory(_) => vm.get_class_by_name("SharedMemory"),
            RValue::Data(d) => d.class.clone(),
            RValue::Exception(e) => e.class.clone(),
            RValue::Nil => vm.get_class_by_name("NilClass"),
        }
    }

    // Singleton classes live per object identity: classes and modules route
    // to their underlying RModule so wrapper duplicates (op_tclass, ad hoc
    // RObject::module) share one cell.
    pub(crate) fn get_singleton_class(&self) -> Option<Rc<RClass>> {
        match &self.value {
            RValue::Class(c) => c.module.singleton_class.borrow().clone(),
            RValue::Module(m) => m.singleton_class.borrow().clone(),
            _ => self.singleton_class.borrow().clone(),
        }
    }

    pub(crate) fn set_singleton_class(&self, sclass: Option<Rc<RClass>>) {
        match &self.value {
            RValue::Class(c) => {
                c.module.singleton_class.replace(sclass);
            }
            RValue::Module(m) => {
                m.singleton_class.replace(sclass);
            }
            _ => {
                self.singleton_class.replace(sclass);
            }
        };
    }

    pub(crate) fn initialize_or_get_singleton_class(self: &Rc<Self>, vm: &mut VM) -> Rc<RClass> {
        if matches!(self.tt, RType::Class | RType::Module) {
            return self.initialize_or_get_singleton_class_for_class(vm);
        }
        // immediates are shared flyweights; caching a singleton class on one
        // would leak to every instance of that value. Build a throwaway class
        // instead.
        if self.is_immediate() {
            return self.build_singleton_class(vm);
        }
        if let Some(sclass) = self.get_singleton_class() {
            return sclass;
        }
        let sclass = self.build_singleton_class(vm);
        self.set_singleton_class(Some(sclass.clone()));
        sclass
    }

    fn build_singleton_class(self: &Rc<Self>, vm: &mut VM) -> Rc<RClass> {
        let class_name = format!(
            "#<Class:#<{}:{:p}>>",
            self.get_class(vm).full_name(),
            Rc::as_ptr(self)
        );
        let parent_module = self.get_class(vm).parent.borrow().clone();
        let sclass = Rc::new(RClass::new_singleton(
            &class_name,
            Some(self.get_class(vm).clone()),
            parent_module.clone(),
        ));
        sclass.attached.replace(Some(Rc::downgrade(self)));
        sclass.update_module_weakref();
        sclass
    }

    pub(crate) fn initialize_or_get_singleton_class_for_class(
        self: &Rc<Self>,
        vm: &mut VM,
    ) -> Rc<RClass> {
        if let Some(sclass) = self.get_singleton_class() {
            return sclass;
        }

        let class = match &self.value {
            RValue::Class(c) => c.clone(),
            RValue::Module(m) => {
                let super_class = vm.get_class_by_name("Module");
                let class_name = format!("#<Module:{}>", m.sym_id.name);
                let sclass = Rc::new(RClass::new_singleton(&class_name, Some(super_class), None));
                sclass.attached.replace(Some(Rc::downgrade(self)));
                sclass.update_module_weakref();
                self.set_singleton_class(Some(sclass.clone()));
                return sclass;
            }
            _ => panic!("Not called on a class or module"),
        };
        let class_name = format!("#<Class:{}>", class.full_name());
        let super_class = match &class.super_class {
            Some(parent) => {
                let parent_obj = RObject::class(parent.clone(), vm);
                parent_obj.initialize_or_get_singleton_class_for_class(vm)
            }
            None => vm.get_class_by_name("Class"),
        };

        let parent_module = self.get_class(vm).parent.borrow().clone();
        let sclass = Rc::new(RClass::new_singleton(
            &class_name,
            Some(super_class),
            parent_module.clone(),
        ));
        sclass.attached.replace(Some(Rc::downgrade(self)));
        sclass.update_module_weakref();

        self.set_singleton_class(Some(sclass.clone()));
        class
            .singleton_class_ref
            .borrow_mut()
            .replace(sclass.clone());
        sclass
    }

    pub fn singleton_or_this_class(self: &Rc<Self>, vm: &mut VM) -> Rc<RClass> {
        if let Some(sclass) = self.get_singleton_class() {
            return sclass;
        }
        if matches!(&self.value, RValue::Class(_)) {
            return self.initialize_or_get_singleton_class_for_class(vm);
        }
        self.get_class(vm)
    }

    pub fn intern(&self) -> Result<RSym, Error> {
        match &self.value {
            RValue::String(s, _) => Ok(RSym::new(String::from_utf8_lossy(&s.borrow()).to_string())),
            RValue::Symbol(s) => Ok(s.clone()),
            _ => Err(Error::TypeMismatch),
        }
    }

    pub(crate) fn string_borrow_mut(&self) -> Result<std::cell::RefMut<'_, Vec<u8>>, Error> {
        self.check_frozen()?;
        match &self.value {
            RValue::String(s, _) => Ok(s.borrow_mut()),
            _ => Err(Error::TypeMismatch),
        }
    }

    pub(crate) fn array_borrow_mut(
        &self,
    ) -> Result<std::cell::RefMut<'_, Vec<Rc<RObject>>>, Error> {
        self.check_frozen()?;
        match &self.value {
            RValue::Array(arr) => Ok(arr.borrow_mut()),
            _ => Err(Error::TypeMismatch),
        }
    }

    pub(crate) fn hash_borrow_mut(&self) -> Result<std::cell::RefMut<'_, OrderedHash>, Error> {
        self.check_frozen()?;
        match &self.value {
            RValue::Hash(h) => Ok(h.borrow_mut()),
            _ => Err(Error::TypeMismatch),
        }
    }

    pub(crate) fn string_is_utf8(&self) -> Result<bool, Error> {
        match &self.value {
            RValue::String(_, is_utf8) => Ok(is_utf8.get()),
            _ => Err(Error::TypeMismatch),
        }
    }

    pub fn as_vec_owned(&self) -> Result<Vec<Rc<RObject>>, Error> {
        match &self.value {
            RValue::Array(arr) => Ok(arr.borrow().to_owned()),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for i32 {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match value.value {
            RValue::Integer(i) => Ok(i as i32),
            RValue::Bool(b) => {
                if b {
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            RValue::Float(f) => Ok(f as i32),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for (i32, i32) {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::Array(ar) => {
                let vec = ar.borrow();
                if vec.len() != 2 {
                    return Err(Error::ArgumentError(
                        "expected array of length 2".to_string(),
                    ));
                }
                let first: i32 = vec[0].as_ref().try_into()?;
                let second: i32 = vec[1].as_ref().try_into()?;
                Ok((first, second))
            }
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for (i32, i32, i32) {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::Array(ar) => {
                let vec = ar.borrow();
                if vec.len() != 3 {
                    return Err(Error::ArgumentError(
                        "expected array of length 3".to_string(),
                    ));
                }
                let first: i32 = vec[0].as_ref().try_into()?;
                let second: i32 = vec[1].as_ref().try_into()?;
                let third: i32 = vec[2].as_ref().try_into()?;
                Ok((first, second, third))
            }
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for (i32, i32, i32, i32) {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::Array(ar) => {
                let vec = ar.borrow();
                if vec.len() != 4 {
                    return Err(Error::ArgumentError(
                        "expected array of length 4".to_string(),
                    ));
                }
                let first: i32 = vec[0].as_ref().try_into()?;
                let second: i32 = vec[1].as_ref().try_into()?;
                let third: i32 = vec[2].as_ref().try_into()?;
                let fourth: i32 = vec[3].as_ref().try_into()?;
                Ok((first, second, third, fourth))
            }
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for (i64, u32) {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::Array(ar) => {
                let vec = ar.borrow();
                if vec.len() < 2 {
                    return Err(Error::ArgumentError(
                        "expected array of at least length 2".to_string(),
                    ));
                }
                let first: i64 = vec[0].as_ref().try_into()?;
                let second: u32 = vec[1].as_ref().try_into()?;
                Ok((first, second))
            }
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for (i64, u32, i32) {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::Array(ar) => {
                let vec = ar.borrow();
                if vec.len() < 3 {
                    return Err(Error::ArgumentError(
                        "expected array of at least length 3".to_string(),
                    ));
                }
                let first: i64 = vec[0].as_ref().try_into()?;
                let second: u32 = vec[1].as_ref().try_into()?;
                let third: i64 = vec[2].as_ref().try_into()?;
                Ok((first, second, third as i32))
            }
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for u32 {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match value.value {
            RValue::Integer(i) => Ok(i as u32),
            RValue::Bool(b) => {
                if b {
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            RValue::Float(f) => Ok(f as u32),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for i64 {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match value.value {
            RValue::Integer(i) => Ok(i),
            RValue::Bool(b) => {
                if b {
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            RValue::Float(f) => Ok(f as i64),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for u64 {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match value.value {
            RValue::Integer(i) => Ok(i as u64),
            RValue::Bool(b) => {
                if b {
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            RValue::Float(f) => Ok(f as u64),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for usize {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match value.value {
            RValue::Integer(i) => Ok(i as usize),
            RValue::Bool(b) => {
                if b {
                    Ok(1)
                } else {
                    Ok(0)
                }
            }
            RValue::Float(f) => Ok(f as usize),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for f32 {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match value.value {
            RValue::Integer(i) => Ok(i as f32),
            RValue::Bool(b) => {
                if b {
                    Ok(1.0)
                } else {
                    Ok(0.0)
                }
            }
            RValue::Float(f) => Ok(f as f32),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for f64 {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match value.value {
            RValue::Integer(i) => Ok(i as f64),
            RValue::Bool(b) => {
                if b {
                    Ok(1.0)
                } else {
                    Ok(0.0)
                }
            }
            RValue::Float(f) => Ok(f),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for bool {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::Bool(b) => Ok(*b),
            RValue::Integer(i) => Ok(*i != 0),
            RValue::Nil => Ok(false),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for String {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::String(s, _) => Ok(String::from_utf8_lossy(&s.borrow()).to_string()),
            RValue::Symbol(sym) => Ok(sym.name.clone()),
            v => Ok(format!("{:?}", v)),
        }
    }
}

impl TryFrom<&RObject> for Vec<u8> {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::String(s, _) => Ok(s.borrow().clone()),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for Vec<Rc<RObject>> {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::Array(a) => Ok(a.borrow().clone()),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for Vec<(Rc<RObject>, Rc<RObject>)> {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::Hash(h) => Ok(h
                .borrow()
                .values()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl TryFrom<&RObject> for () {
    type Error = Error;

    fn try_from(_: &RObject) -> Result<Self, Self::Error> {
        Ok(())
    }
}

impl TryFrom<&RObject> for *mut u8 {
    type Error = Error;

    fn try_from(value: &RObject) -> Result<Self, Self::Error> {
        match &value.value {
            RValue::SharedMemory(sm) => Ok(sm.borrow_mut().as_mut_ptr()),
            _ => Err(Error::TypeMismatch),
        }
    }
}

impl PartialEq for RObject {
    fn eq(&self, other: &Self) -> bool {
        self.object_id.get() == other.object_id.get()
    }
}

/// Ruby module with methods, constants, and mixin relationships.
#[derive(Debug, Clone)]
pub struct RModule {
    pub(crate) assigned_name: RefCell<Option<String>>,
    pub(crate) prepended: RefCell<Vec<Rc<RModule>>>,
    pub(crate) undefined: RefCell<RHashSet<String>>,
    pub(crate) visibility: RefCell<RHashMap<String, Visibility>>,
    pub sym_id: RSym,
    pub procs: RefCell<RHashMap<String, RProc>>,
    pub consts: RefCell<RHashMap<String, Rc<RObject>>>,
    pub mixed_in_modules: RefCell<Vec<Rc<RModule>>>,
    pub parent: RefCell<Option<Rc<RModule>>>,
    /// Singleton class anchored to module identity, so every wrapper over
    /// this RModule observes the same singleton state.
    pub singleton_class: RefCell<Option<Rc<RClass>>>,

    pub underlying: RefCell<Option<Weak<RClass>>>,
}

impl RModule {
    pub fn new(name: &str) -> Self {
        let name = name.to_string();
        RModule {
            assigned_name: RefCell::new(None),
            prepended: RefCell::new(Vec::new()),
            undefined: RefCell::new(RHashSet::default()),
            visibility: RefCell::new(RHashMap::default()),
            sym_id: RSym::new(name),
            procs: RefCell::new(RHashMap::default()),
            consts: RefCell::new(RHashMap::default()),
            mixed_in_modules: RefCell::new(Vec::new()),
            parent: RefCell::new(None),
            singleton_class: RefCell::new(None),
            underlying: RefCell::new(None),
        }
    }

    pub fn getmcnst(&self, name: &str) -> Option<Rc<RObject>> {
        let consts = self.consts.borrow();
        consts.get(name).cloned()
    }

    // Alias
    pub fn get_const_by_name(&self, name: &str) -> Option<Rc<RObject>> {
        self.getmcnst(name)
    }

    pub fn find_method(&self, name: &str) -> Option<RProc> {
        // First check this module's methods
        let procs = self.procs.borrow();
        if let Some(p) = procs.get(name) {
            return Some(p.clone());
        }
        drop(procs);

        // Then check mixed-in modules
        let mixed_in = self.mixed_in_modules.borrow();
        for module in mixed_in.iter() {
            if let Some(p) = module.find_method(name) {
                return Some(p);
            }
        }

        None
    }

    pub fn full_name(self: &Rc<Self>) -> String {
        let mut names = Vec::new();
        let mut current = Some(self.clone());
        while let Some(m) = current {
            let name = m
                .assigned_name
                .borrow()
                .clone()
                .unwrap_or_else(|| m.sym_id.name.clone());
            if name.is_empty() {
                let kind = if m.underlying.borrow().is_some() {
                    "Class"
                } else {
                    "Module"
                };
                names.push(format!("#<{kind}:{:p}>", Rc::as_ptr(&m)));
            } else {
                names.push(name)
            }
            current = m.parent.borrow().clone();
        }
        names.reverse();
        names.join("::")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Visibility {
    #[default]
    Public,
    Protected,
    Private,
    ModuleFunction,
}

impl RModule {
    /// Mark a native method registered as an unavailable feature. Its body
    /// still raises NotImplementedError, independently of its visibility.
    pub fn mark_unimplemented(&self, name: &str) {
        if let Some(method) = self.procs.borrow_mut().get_mut(name) {
            method.unimplemented = true;
        }
    }

    pub(crate) fn copy_methods_from(&self, m: &Self) {
        self.procs.replace(m.procs.borrow().clone());
        self.visibility.replace(m.visibility.borrow().clone());
        self.undefined.replace(m.undefined.borrow().clone());
        self.mixed_in_modules
            .replace(m.mixed_in_modules.borrow().clone());
        self.prepended.replace(m.prepended.borrow().clone());
        self.consts.replace(m.consts.borrow().clone());
    }

    pub fn method_visibility(&self, name: &str) -> Visibility {
        self.visibility
            .borrow()
            .get(name)
            .copied()
            .unwrap_or(match name {
                "initialize" | "initialize_copy" | "method_missing" | "respond_to_missing?" => {
                    Visibility::Private
                }
                _ => Visibility::Public,
            })
    }

    pub(crate) fn chain(self: &Rc<Self>) -> Vec<Rc<RModule>> {
        match self.underlying.borrow().as_ref().and_then(Weak::upgrade) {
            Some(c) => build_lookup_chain(&c),
            None => build_module_lookup_chain(self),
        }
    }

    pub(crate) fn lookup(
        self: &Rc<Self>,
        name: &str,
        inherit: bool,
    ) -> Option<(Rc<RModule>, RProc)> {
        let chain = if inherit {
            self.chain()
        } else {
            vec![self.clone()]
        };
        lookup_in(chain, name)
    }
}

fn lookup_in(
    chain: impl IntoIterator<Item = Rc<RModule>>,
    name: &str,
) -> Option<(Rc<RModule>, RProc)> {
    for m in chain {
        if m.undefined.borrow().contains(name) {
            return None;
        }
        let method = m.procs.borrow().get(name).cloned();
        if let Some(p) = method {
            return Some((m, p));
        }
    }
    None
}

pub trait AsModule {
    fn as_module(&self) -> Rc<RModule>;
}

impl AsModule for Rc<RModule> {
    fn as_module(&self) -> Rc<RModule> {
        self.clone()
    }
}

impl AsModule for Rc<RClass> {
    fn as_module(&self) -> Rc<RModule> {
        self.module.clone()
    }
}

fn collect_module_chain(
    module: &Rc<RModule>,
    chain: &mut Vec<Rc<RModule>>,
    visited: &mut RHashSet<usize>,
) {
    let key = Rc::as_ptr(module) as usize;
    if !visited.insert(key) {
        return;
    }

    for m in module.prepended.borrow().iter() {
        collect_module_chain(m, chain, visited);
    }
    chain.push(module.clone());
    let mixed_in = module.mixed_in_modules.borrow();
    for mixin in mixed_in.iter() {
        collect_module_chain(mixin, chain, visited);
    }
}

impl From<Rc<RModule>> for RObject {
    fn from(value: Rc<RModule>) -> Self {
        RObject::module(value)
    }
}

/// Ruby class metadata, including its module namespace and optional superclass.
/// Attributes and methods required for Class implementation are stored in the associated RModule.
#[derive(Debug, Clone)]
pub struct RClass {
    pub(crate) attached: RefCell<Option<Weak<RObject>>>,
    pub(crate) instance_type: Cell<Option<RType>>,
    pub module: Rc<RModule>,
    pub super_class: Option<Rc<RClass>>,
    pub singleton_class_ref: RefCell<Option<Rc<RClass>>>,
    pub is_singleton: bool,
    pub extended_modules: RefCell<Vec<Rc<RModule>>>,
}

impl RClass {
    pub fn new(
        name: &str,
        super_class: Option<Rc<RClass>>,
        parent_module: Option<Rc<RModule>>,
    ) -> Self {
        let module = Rc::new(RModule::new(name));
        let singleton_class_ref = RefCell::new(None);
        if let Some(parent) = parent_module {
            module.parent.replace(Some(parent));
        }
        RClass {
            attached: RefCell::new(None),
            instance_type: Cell::new(None),
            module,
            super_class,
            singleton_class_ref,
            is_singleton: false,
            extended_modules: RefCell::new(Vec::new()),
        }
    }

    pub fn new_singleton(
        name: &str,
        super_class: Option<Rc<RClass>>,
        parent_module: Option<Rc<RModule>>,
    ) -> Self {
        let module = Rc::new(RModule::new(name));
        let singleton_class_ref = RefCell::new(None);
        if let Some(parent) = parent_module {
            module.parent.replace(Some(parent));
        }
        RClass {
            attached: RefCell::new(None),
            instance_type: Cell::new(None),
            module,
            super_class,
            singleton_class_ref,
            is_singleton: true,
            extended_modules: RefCell::new(Vec::new()),
        }
    }

    pub fn getmcnst(&self, name: &str) -> Option<Rc<RObject>> {
        self.module.getmcnst(name)
    }

    // find_method will search method from self to superclass
    pub fn find_method(&self, name: &str) -> Option<RProc> {
        // First check this class's module
        if let Some(p) = self.module.find_method(name) {
            return Some(p);
        }

        // For singleton classes, check extended modules
        if self.is_singleton {
            let extended = self.extended_modules.borrow();
            for module in extended.iter() {
                if let Some(p) = module.find_method(name) {
                    return Some(p);
                }
            }
        }

        // Finally check superclass
        match &self.super_class {
            Some(sc) => sc.find_method(name),
            None => None,
        }
    }

    pub fn full_name(&self) -> String {
        self.module.full_name()
    }

    pub(crate) fn update_module_weakref(self: &Rc<Self>) {
        self.module
            .underlying
            .borrow_mut()
            .replace(Rc::downgrade(self));
    }
}

fn collect_class_chain(
    class: &Rc<RClass>,
    chain: &mut Vec<Rc<RModule>>,
    visited: &mut RHashSet<usize>,
) {
    collect_module_chain(&class.module, chain, visited);

    // For singleton classes, include extended modules
    if class.is_singleton {
        let extended = class.extended_modules.borrow();
        for module in extended.iter() {
            collect_module_chain(module, chain, visited);
        }
    }

    if let Some(super_class) = &class.super_class {
        collect_class_chain(super_class, chain, &mut RHashSet::default());
    }
}

pub(crate) fn build_lookup_chain(class: &Rc<RClass>) -> Vec<Rc<RModule>> {
    let mut chain = Vec::new();
    let mut visited = RHashSet::default();
    collect_class_chain(class, &mut chain, &mut visited);
    chain
}

pub(crate) fn build_module_lookup_chain(module: &Rc<RModule>) -> Vec<Rc<RModule>> {
    let mut chain = Vec::new();
    let mut visited = RHashSet::default();
    collect_module_chain(module, &mut chain, &mut visited);
    chain
}

pub(crate) fn resolve_method(self_class: &Rc<RClass>, name: &str) -> Option<(Rc<RModule>, RProc)> {
    lookup_in(build_lookup_chain(self_class), name)
}

pub(crate) fn resolve_next_method(
    self_class: &Rc<RClass>,
    name: &str,
    current_owner: &Rc<RModule>,
) -> Option<(Rc<RModule>, RProc)> {
    let chain = build_lookup_chain(self_class);
    let mut chain = chain.into_iter();
    chain.find(|m| Rc::ptr_eq(m, current_owner))?;
    lookup_in(chain, name)
}

// Provide convenient accessors to module fields
impl std::ops::Deref for RClass {
    type Target = RModule;
    fn deref(&self) -> &Self::Target {
        &self.module
    }
}

/// Backing storage for Ruby object instances (instance variables).
#[derive(Debug, Clone)]
pub struct RInstance {
    pub class: Rc<RClass>,
    pub ref_count: usize,
}

type RDataContainer = Box<dyn Any>;

/// Backing storage for Ruby object instances (instance variables w/ data).
#[derive(Debug, Clone)]
pub struct RData {
    pub class: Rc<RClass>,
    pub data: RefCell<Option<Rc<RDataContainer>>>,
    pub ref_count: usize,
}

/// Attribute access carried by attr_reader/attr_writer methods; a send-site
/// cache hit whose resolved method carries one runs the ivar access inline.
#[derive(Debug, Clone)]
pub struct InlineAttr {
    pub key: Rc<str>,
    pub hash: u64,
    pub setter: bool,
}

/// Numeric operations the send dispatch can execute inline. The tag travels
/// on the [`RProc`], so a redefinition replaces the method and its tag
/// together. Only value-pure methods are tagged; the Comparable family is
/// not, because it dispatches `<=>` dynamically and would bypass overrides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FastOp {
    Operator(super::prelude::numeric::NumericOp),
    /// `Integer#%`
    IntMod,
    /// `Integer#**`
    IntPow,
    /// `Float#**`
    FloatPow,
    /// `Object#<=>` on numeric operands
    NumCmp,
    /// `Object#!=` on same-kind numeric operands
    NumNe,
}

/// Ruby procedure (so-called `Proc`) representation (Ruby-defined or native function pointer).
#[derive(Debug, Clone)]
pub struct RProc {
    /// The send first given this block, used by non-local break.
    pub break_scope: Option<Rc<std::cell::OnceCell<Weak<super::vm::Breadcrumb>>>>,
    pub lexical_target: Option<super::vm::TargetContext>,
    /// Classes and modules opened syntactically around this body, outermost first.
    pub lexical_nesting: Rc<[Rc<RModule>]>,
    /// Blocks share visibility changes with the body where they were created.
    pub visibility_scope: Option<Rc<Cell<Visibility>>>,
    pub definition_target: Option<super::vm::TargetContext>,
    /// Lambda returns (and breaks) terminate its own invocation.
    pub is_lambda: bool,
    /// Defining invocation for a block return; None for methods/lambdas.
    pub return_target: Option<usize>,
    pub unimplemented: bool,
    pub is_rb_func: bool,
    pub is_fnblock: bool,
    /// Owned host callback, shared when the Proc itself is copied.
    pub native_callback: Option<NativeCallback>,
    pub sym_id: Option<RSym>,
    pub next: Option<Rc<RProc>>,
    pub irep: Option<Rc<IREP>>,
    pub func: Option<usize>,
    pub environ: Option<Rc<ENV>>,
    pub block_self: Option<Rc<RObject>>,
    pub inline_attr: Option<Rc<InlineAttr>>,
    pub fast_op: Option<FastOp>,
}

/// Native Rust callable used to implement Ruby methods in the VM.
pub type RFn = Box<dyn Fn(&mut VM, &[Rc<RObject>]) -> Result<Rc<RObject>, Error>>;

#[derive(Clone)]
pub struct NativeCallback(pub(crate) Rc<RFn>);

impl std::fmt::Debug for NativeCallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NativeCallback({:p})", Rc::as_ptr(&self.0))
    }
}

/// Interned symbol name used across the VM to identify methods and constants.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RSym {
    pub name: String,
}

impl RSym {
    pub fn new(name: String) -> Self {
        Self { name }
    }
}

impl From<&'static str> for RSym {
    fn from(value: &'static str) -> Self {
        Self {
            name: value.to_string(),
        }
    }
}

/// Constant pool entry emitted by mruby bytecode.
/// Strings or binary blobs is supported for now.
#[derive(Debug, Clone)]
pub enum RPool {
    Str(String),
    Data(Vec<u8>),
    BigInt,
    Int(i64),
    Float(f64),
}

impl RPool {
    pub fn as_str(&self) -> &str {
        match self {
            RPool::Str(s) => s,
            _ => unreachable!("RPool is not a string...?"),
        }
    }
}

/// Runtime exception object storing class, error payload, and backtrace info.
#[derive(Debug)]
pub struct RException {
    pub class: Rc<RClass>,
    pub error_type: RefCell<Error>,
    pub message: RefCell<String>,
    pub(crate) has_message: Cell<bool>,
    pub(crate) raised_trace: RefCell<Option<Vec<String>>>,
    pub name: RefCell<Option<Rc<RObject>>>,
    pub args: RefCell<Option<Rc<RObject>>>,
    pub backtrace: Vec<String>,
}

impl RClass {
    pub fn from_error(vm: &mut VM, e: &Error) -> Rc<Self> {
        match e {
            Error::General => vm.get_class_by_name("Exception"),
            Error::Internal(_) => vm.get_class_by_name("InternalError"),
            Error::InvalidOpCode => vm.get_class_by_name("LoadError"),
            Error::RuntimeError(_) => vm.get_class_by_name("RuntimeError"),
            Error::ArgumentError(_) => vm.get_class_by_name("ArgumentError"),
            Error::RangeError(_) => vm.get_class_by_name("RangeError"),
            Error::TypeMismatch => vm.get_class_by_name("TypeError"),
            Error::NoMethodError(_) => vm.get_class_by_name("NoMethodError"),
            Error::NameError(_) => vm.get_class_by_name("NameError"),
            Error::ZeroDivisionError => vm.get_class_by_name("ZeroDivisionError"),

            Error::TaggedError(tag, _) => vm
                .get_const_by_name(tag)
                .and_then(|obj| {
                    if let RValue::Class(c) = &obj.value {
                        Some(c.clone())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| vm.get_class_by_name("Exception")),

            Error::Break(_) => vm.get_class_by_name("_Break"),
            Error::BlockReturn(_, _) => vm.get_class_by_name("_BlockReturn"),
            Error::UnwindJump(_) => vm.get_class_by_name("_UnwindJump"),
        }
    }
}

impl RException {
    pub fn from_error(vm: &mut VM, e: &Error) -> Self {
        RException {
            class: RClass::from_error(vm, e),
            error_type: RefCell::new(e.clone()),
            has_message: Cell::new(true),
            raised_trace: RefCell::new(None),
            message: RefCell::new(match e {
                Error::ArgumentError(s) => s.clone(),
                Error::NameError(s)
                    if s.starts_with("wrong constant name ")
                        || s.starts_with("uninitialized constant ")
                        || s.starts_with("constant ") =>
                {
                    s.clone()
                }
                Error::NoMethodError(s) => s.clone(),
                Error::TaggedError(tag, s) if vm.builtin_class_table.contains_key(tag.as_str()) => {
                    s.clone()
                }
                _ => e.message(),
            }),
            name: RefCell::new(match e {
                Error::NameError(s) => {
                    Some(RObject::symbol(RSym::new(s.clone())).to_refcount_assigned())
                }
                _ => None,
            }),
            args: RefCell::new(None),
            backtrace: if e.is_control_flow() {
                Vec::new()
            } else {
                vm.backtrace()
            },
        }
    }
}
