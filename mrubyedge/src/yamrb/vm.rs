use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::MaybeUninit;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{array, env};

use crate::Error;
use crate::rite::{Irep, Rite, insn};

use super::op::Op;
use super::prelude::prelude;
use super::value::RHashMap;
use super::value::*;
use super::{op, optable::*};

// Keep code identities unique across separately loaded scripts. Execution
// frames use their own IDs so recursive calls never share return targets.
static NEXT_IREP_ID: AtomicUsize = AtomicUsize::new(1);

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ENGINE: &str = "mruby/edge";

/// FNV-1a 64 of a byte slice, matching `FnvBuildHasher` over the same bytes.
pub(crate) fn fnv_hash(name: &str) -> u64 {
    use std::hash::Hasher;
    let mut h = fnv::FnvHasher::default();
    h.write(name.as_bytes());
    h.finish()
}

const INITIAL_REGISTERS: usize = 256;

#[derive(Debug, Clone)]
pub enum TargetContext {
    Class(Rc<RClass>),
    Module(Rc<RModule>),
}

impl TargetContext {
    pub fn name(&self) -> String {
        match self {
            TargetContext::Class(c) => c.full_name(),
            TargetContext::Module(m) => m.full_name(),
        }
    }
}

#[derive(Debug)]
pub struct Breadcrumb {
    pub event: &'static str, // TODO: be enum
    pub caller: Option<String>,
    pub return_reg: Option<usize>,
    pub upper: Option<Rc<Breadcrumb>>,
}

/// Name-keyed dispatch cache for `mrb_funcall`. Key: (method version, class
/// identity, fnv of the method name).
type MethodNameCache = HashMap<(u64, usize, u64), (Rc<RModule>, RProc)>;

#[derive(Debug)]
pub struct KArgs {
    /// Ruby keyword dictionaries retain key types and insertion order.
    pub args: Option<Rc<RObject>>,
    pub upper: Option<Rc<KArgs>>,
}

impl Breadcrumb {
    #[cfg(feature = "mrubyedge-debug")]
    pub fn display_breadcrumb_for_debug(&self, level: usize, max_level: usize) -> bool {
        if level > max_level {
            return false;
        }
        eprintln!(
            "{}- Breadcrumb: event='{}', caller={}, return_reg={:?}",
            "  ".repeat(level),
            self.event,
            self.caller.as_deref().unwrap_or("(none)"),
            self.return_reg
        );
        if let Some(upper) = &self.upper {
            upper.display_breadcrumb_for_debug(level + 1, max_level);
        }
        true
    }
}

#[derive(Debug)]
pub(crate) struct ExecutionFrame {
    pub id: usize,
    pub return_target: usize,
    pub is_lambda: bool,
    pub break_scope: Option<std::rc::Weak<Breadcrumb>>,
    pub special: Rc<RefCell<Option<Rc<RObject>>>>,
    caller_upper: Option<Rc<ENV>>,
    caller_keywords: Option<Rc<KArgs>>,
    caller_visibility: Rc<Cell<Visibility>>,
    caller_nesting: Rc<[Rc<RModule>]>,
    caller_lexical_scope: TargetContext,
    caller_n_args: usize,
}

pub struct VM {
    pub(crate) heap: Rc<super::prelude::gc::Heap>,
    pub irep: Rc<IREP>,

    pub id: usize,
    pub bytecode: Vec<u8>,
    pub current_irep: Rc<IREP>,
    pub pc: Cell<usize>,
    pub regs: Vec<Option<Rc<RObject>>>,
    pub current_regs_offset: usize,
    pub current_callinfo: Option<Rc<CALLINFO>>,
    /// Argument count of the running frame. `call_block` hides the callinfo
    /// while the callee runs, so `op_enter` cannot read it from there for
    /// funcall-invoked methods.
    pub current_n_args: Cell<usize>,
    pub(crate) frames: Vec<ExecutionFrame>,
    next_frame_id: usize,
    pub current_breadcrumb: Option<Rc<Breadcrumb>>,
    /// Landing pad captured by `OP_BREAK`: the nearest `do_op_send` breadcrumb
    /// and its return register. Held by `Rc` so breadcrumbs popped during
    /// unwinding cannot invalidate it; the unwinder delivers the break value
    /// when the frame owning that crumb returns.
    pub break_landing: RefCell<Option<(Rc<Breadcrumb>, usize)>>,
    pub kargs: RefCell<Option<Rc<RObject>>>,
    pub current_kargs: RefCell<Option<Rc<KArgs>>>,
    pub(crate) native_block: Option<Rc<RObject>>,
    pub(crate) collection_recursion: Vec<(usize, usize, &'static str)>,
    pub(crate) default_visibility: Rc<Cell<Visibility>>,
    pub(crate) lexical_nesting: Rc<[Rc<RModule>]>,
    pub(crate) copying_object: Option<Rc<RObject>>,
    pub lexical_scope: TargetContext,
    pub target_class: TargetContext,
    pub exception: Option<Rc<RException>>,
    /// Bumped on every constant assignment; per-site constant caches are
    /// valid only while their recorded version matches.
    pub(crate) const_version: Cell<u64>,
    // call_block temporarily detaches callinfos to establish an execution
    // boundary. Keep them visible to debug stack traversal.
    pub(crate) suspended_callinfos: Vec<Rc<CALLINFO>>,
    pub(crate) pending_exception: Option<Rc<RException>>,

    pub flag_preemption: Cell<bool>,

    #[cfg(feature = "insn-limit")]
    pub insn_count: Cell<usize>,
    #[cfg(feature = "insn-limit")]
    pub insn_limit: usize,

    // common class
    pub object_class: Rc<RClass>,
    pub builtin_class_table: RHashMap<&'static str, Rc<RClass>>,
    pub class_object_table: RHashMap<usize, Rc<RObject>>,

    pub globals: RHashMap<String, Rc<RObject>>,
    pub consts: RHashMap<String, Rc<RObject>>,

    pub upper: Option<Rc<ENV>>,
    // TODO: using fixed array?
    /// Captured environments keyed by live execution frame ID.
    pub cur_env: RHashMap<usize, Rc<ENV>>,
    pub has_env_ref: RHashMap<usize, bool>,

    pub fn_table: RFnTable,
    pub fn_block_stack: RFnStack,

    /// Global method-definition version. Every definition, alias, undef or
    /// include bumps it, so dispatch caches stamp entries with it and go cold
    /// when it moves.
    pub method_version: Cell<u64>,
    /// Inline attribute accesses served from send-site cache hits; tests
    /// assert it moves to prove the inline path runs.
    pub attr_inline_hits: Cell<u64>,
    /// Numeric fast-path handlings; tests assert it moves to prove the path runs.
    pub fast_native_hits: Cell<u64>,
    pub(crate) numeric_operator_cache: [[(u64, bool); 9]; 2],
    /// Class object of `Hash`; the index fast paths require this exact class.
    pub hash_class: Rc<RClass>,
    /// `func` ids of the pristine `Hash#[]` / `Hash#[]=`; a redefinition
    /// replaces them and disables the index fast paths.
    pub hash_index_func: Cell<Option<usize>>,
    pub hash_aset_func: Cell<Option<usize>>,
    /// Cached "Hash index fast path is safe" verdicts, reset on a version bump.
    pub hash_index_fast: Cell<Option<bool>>,
    pub hash_aset_fast: Cell<Option<bool>>,
    /// Hash index reads/writes served by the inline fast path; tests assert it
    /// moves to prove the path runs.
    pub hash_fast_hits: Cell<u64>,
    /// Name-keyed dispatch cache for `mrb_funcall` (no bytecode call site).
    pub method_name_cache: RefCell<MethodNameCache>,
}

pub struct RFnTable {
    pub size: Cell<usize>,
    pub table: [MaybeUninit<Rc<RFn>>; 4096],
}

impl RFnTable {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            size: Cell::new(0),
            table: array::from_fn(|_| MaybeUninit::uninit()),
        }
    }

    pub fn set(&mut self, f: Rc<RFn>) {
        let i = self.size.get();
        if i >= self.table.len() {
            panic!("RFnTable overflow");
        }

        self.table[i].write(f);
        let size = self.size.get();
        if i >= size {
            self.size.set(i + 1);
        }
    }

    pub fn get(&self, i: usize) -> Option<Rc<RFn>> {
        if i >= self.size.get() {
            return None;
        }

        unsafe { self.table[i].assume_init_ref() }.clone().into()
    }

    pub fn len(&self) -> usize {
        self.size.get()
    }

    pub fn is_empty(&self) -> bool {
        self.size.get() == 0
    }
}

pub struct RFnStack {
    pub size: Cell<usize>,
    pub stack: [Option<Rc<RFn>>; 64],
}

impl RFnStack {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            size: Cell::new(0),
            stack: array::from_fn(|_| None),
        }
    }

    pub fn push(&mut self, f: Rc<RFn>) -> Result<(), Error> {
        let i = self.size.get();
        if i >= self.stack.len() {
            return Err(Error::internal("RFnStack overflow"));
        }

        self.stack[i] = Some(f);
        let size = self.size.get();
        if i >= size {
            self.size.set(i + 1);
        }
        Ok(())
    }

    pub fn pop(&self) -> Result<Rc<RFn>, Error> {
        let i = self.size.get();
        if i == 0 {
            return Err(Error::internal("RFnStack underflow"));
        }

        self.size.set(i - 1);

        self.stack[i - 1]
            .as_ref()
            .cloned()
            .ok_or_else(|| Error::internal("RFnStack invalid state"))
    }

    pub fn len(&self) -> usize {
        self.size.get()
    }

    pub fn is_empty(&self) -> bool {
        self.size.get() == 0
    }
}

impl VM {
    /// Builds a VM from a parsed Rite chunk, consuming the bytecode and
    /// preparing the VM so it can be executed via [`VM::run`].
    pub fn open(rite: &mut Rite) -> VM {
        let irep = rite_to_irep(rite);

        VM::new_by_raw_irep(irep)
    }

    /// Returns a VM backed by an empty IREP that immediately executes a
    /// `STOP` instruction. Useful for tests or placeholder VMs.
    pub fn empty() -> VM {
        let irep = IREP {
            __id: 0,
            nlocals: 0,
            nregs: 0,
            rlen: 0,
            code: vec![op::Op {
                code: insn::OpCode::STOP,
                operand: insn::Fetched::Z,
                pos: 18,
                len: 1,
            }],
            syms: Vec::new(),
            pool: Vec::new(),
            reps: Vec::new(),
            lv: None,
            debug_info: None,
            const_cache: RefCell::new(Vec::new()),
            catch_handlers: Vec::new(),
            send_cache: RefCell::new(vec![None; 1]),
        };
        Self::new_by_raw_irep(irep)
    }

    /// Creates a VM directly from a raw [`IREP`] tree without going through the
    /// Rite loader. This wires up the register file, globals, and builtin
    /// tables and runs the prelude to seed standard classes.
    pub fn new_by_raw_irep(irep: IREP) -> VM {
        // Fresh shared immediates: a previous VM on this thread may have
        // written state (ivars) onto them.
        RObject::reset_flyweights();
        let irep = Rc::new(irep);
        let globals = RHashMap::default();
        let consts = RHashMap::default();
        let builtin_class_table = RHashMap::default();
        let class_object_table = RHashMap::default();

        let basic = Rc::new(RClass::new("BasicObject", None, None));
        basic.update_module_weakref();
        let object_class = Rc::new(RClass::new("Object", Some(basic), None));
        object_class.update_module_weakref();

        let id = 1; // TODO generator
        let bytecode = Vec::new();
        let current_irep = irep.clone();
        let pc = Cell::new(0);
        let regs = vec![None; INITIAL_REGISTERS.max(irep.nregs + 2)];
        let current_regs_offset = 0;
        let current_callinfo = None;
        let current_n_args = Cell::new(0);
        let current_breadcrumb = Some(Rc::new(Breadcrumb {
            upper: None,
            event: "root",
            caller: None,
            return_reg: None,
        }));
        let break_landing = RefCell::new(None);
        let kargs = RefCell::new(None);
        let current_kargs = RefCell::new(None);
        let target_class = TargetContext::Class(object_class.clone());
        let exception = None;
        let const_version = Cell::new(0u64);
        let flag_preemption = Cell::new(false);
        let fn_table = RFnTable::new();
        let fn_block_stack = RFnStack::new();
        let upper = None;
        let cur_env = RHashMap::default();
        let has_env_ref = RHashMap::default();

        #[cfg(feature = "insn-limit")]
        let insn_count = Cell::new(0);
        #[cfg(feature = "insn-limit")]
        let insn_limit = {
            let limit_str = env!(
                "MRUBYEDGE_INSN_LIMIT",
                "MRUBYEDGE_INSN_LIMIT must be set when insn-limit feature is enabled"
            );
            limit_str
                .parse::<usize>()
                .expect("MRUBYEDGE_INSN_LIMIT must be a valid number")
        };

        let mut vm = VM {
            heap: Default::default(),
            id,
            bytecode,
            irep,
            current_irep,
            pc,
            regs,
            current_regs_offset,
            current_callinfo,
            current_n_args,
            frames: Vec::new(),
            next_frame_id: 0,
            native_block: None,
            collection_recursion: Vec::new(),
            default_visibility: Rc::new(Cell::new(Visibility::Public)),
            lexical_nesting: Rc::default(),
            copying_object: None,
            current_breadcrumb,
            break_landing,
            kargs,
            current_kargs,
            lexical_scope: target_class.clone(),
            target_class,
            exception,
            const_version,
            suspended_callinfos: Vec::new(),
            pending_exception: None,
            flag_preemption,
            #[cfg(feature = "insn-limit")]
            insn_count,
            #[cfg(feature = "insn-limit")]
            insn_limit,
            object_class,
            builtin_class_table,
            class_object_table,
            globals,
            consts,
            upper,
            cur_env,
            has_env_ref,
            fn_table,
            fn_block_stack,
            method_version: Cell::new(0),
            attr_inline_hits: Cell::new(0),
            fast_native_hits: Cell::new(0),
            numeric_operator_cache: [[(u64::MAX, false); 9]; 2],
            hash_class: Rc::new(RClass::new("Object", None, None)),
            hash_index_func: Cell::new(None),
            hash_aset_func: Cell::new(None),
            hash_index_fast: Cell::new(None),
            hash_aset_fast: Cell::new(None),
            hash_fast_hits: Cell::new(0),
            method_name_cache: RefCell::new(HashMap::new()),
        };

        prelude(&mut vm);

        vm.hash_class = vm.get_class_by_name("Hash");
        vm.hash_index_func
            .set(resolve_method(&vm.hash_class, "[]").and_then(|(_, m)| m.func));
        vm.hash_aset_func
            .set(resolve_method(&vm.hash_class, "[]=").and_then(|(_, m)| m.func));

        let mut core = crate::rite::load(include_bytes!(concat!(env!("OUT_DIR"), "/mrblib.mrb")))
            .expect("load built-in Ruby methods");
        #[cfg(feature = "insn-limit")]
        let user_limit = std::mem::replace(&mut vm.insn_limit, usize::MAX);
        vm.eval_rite(&mut core)
            .expect("initialize built-in Ruby methods");
        #[cfg(feature = "insn-limit")]
        {
            vm.insn_limit = user_limit;
            vm.reset_insn_count();
        }
        vm.current_irep = vm.irep.clone();
        vm.pc.set(0);
        vm.regs.fill(None);
        vm
    }

    /// Invalidates every dispatch cache: any method definition, alias, undef
    /// or include changes what send sites may resolve to.
    pub fn bump_method_version(&self) {
        self.method_version
            .set(self.method_version.get().wrapping_add(1));
        self.method_name_cache.borrow_mut().clear();
        self.hash_index_fast.set(None);
        self.hash_aset_fast.set(None);
    }

    /// Resolves a method by (class, name) through the name-keyed cache used
    /// by `mrb_funcall`. Entries are keyed on the method version and class
    /// identity, so a stale hit can never outlive a redefinition.
    pub fn resolve_method_cached(
        &self,
        klass: &Rc<RClass>,
        name: &str,
    ) -> Option<(Rc<RModule>, RProc)> {
        let version = self.method_version.get();
        let key = (version, Rc::as_ptr(klass) as usize, fnv_hash(name));
        if let Some((owner, method)) = self.method_name_cache.borrow().get(&key) {
            return Some((owner.clone(), method.clone()));
        }
        let resolved = resolve_method(klass, name);
        if let Some((owner, method)) = &resolved {
            self.method_name_cache
                .borrow_mut()
                .insert(key, (owner.clone(), method.clone()));
        }
        resolved
    }

    /// Captures Ruby source frames, innermost first, before stack unwinding.
    pub fn backtrace(&self) -> Vec<String> {
        let mut trace = Vec::new();
        let mut irep = self.current_irep.clone();
        let mut pc = self.pc.get();
        let chains = std::iter::once(self.current_callinfo.clone())
            .chain(self.suspended_callinfos.iter().rev().cloned().map(Some));
        for mut chain in chains {
            while let Some(ci) = chain {
                if let Some(location) = Self::frame_location(&irep, pc, Some(&ci.method_id.name)) {
                    trace.push(location);
                }
                irep = ci.pc_irep.clone();
                pc = ci.pc;
                chain = ci.prev.clone();
            }
        }
        if let Some(location) = Self::frame_location(&irep, pc, None) {
            trace.push(location);
        }
        trace
    }

    fn frame_location(irep: &IREP, next_pc: usize, method: Option<&str>) -> Option<String> {
        // The interpreter increments its instruction index before dispatch.
        // DBG indexes bytes, so resolve through the previous Op's position.
        let op = irep.code.get(next_pc.checked_sub(1)?)?;
        let filename = irep.debug_filename(op.pos)?;
        let line = irep.debug_line(op.pos).unwrap_or(0);
        let mut location = format!("{}:{}", filename.to_string_lossy(), line);
        if let Some(method) = method {
            location.push_str(":in ");
            location.push_str(method);
        }
        Some(location)
    }

    /// Invalidates every per-site constant cache in the VM.
    pub(crate) fn bump_const_version(&self) {
        self.const_version
            .set(self.const_version.get().wrapping_add(1));
    }

    pub(crate) fn prepare_exception(&mut self, error: &Error, native_method: Option<&str>) {
        if native_method.is_some() && error.is_control_flow() {
            return;
        }
        if self
            .pending_exception
            .as_ref()
            .is_some_and(|exception| *exception.error_type.borrow() == *error)
        {
            return;
        }
        let mut exception = RException::from_error(self, error);
        if let Some(name) = native_method {
            let location = Self::frame_location(&self.current_irep, self.pc.get(), Some(name))
                .unwrap_or_else(|| format!("(unknown):0:in {name}"));
            exception.backtrace.insert(0, location);
        }
        self.pending_exception = Some(Rc::new(exception));
    }

    /// Resets the instruction counter. Only available when the `insn-limit` feature is enabled.
    #[cfg(feature = "insn-limit")]
    pub fn reset_insn_count(&mut self) {
        self.insn_count.set(0);
    }

    /// Returns the current instruction count. Only available when the `insn-limit` feature is enabled.
    #[cfg(feature = "insn-limit")]
    pub fn get_insn_count(&self) -> usize {
        self.insn_count.get()
    }

    pub(crate) fn enter_frame(&mut self) {
        self.next_frame_id += 1;
        let id = self.next_frame_id;
        self.frames.push(ExecutionFrame {
            id,
            return_target: id,
            is_lambda: false,
            break_scope: None,
            special: Default::default(),
            caller_upper: self.upper.take(),
            caller_keywords: self.current_kargs.get_mut().take(),
            caller_visibility: self.default_visibility.clone(),
            caller_nesting: self.lexical_nesting.clone(),
            caller_lexical_scope: self.lexical_scope.clone(),
            caller_n_args: self.current_n_args.get(),
        });
    }

    pub(crate) fn lexical_method(&self) -> Option<Rc<CALLINFO>> {
        let current = self
            .current_callinfo
            .as_ref()
            .or_else(|| self.suspended_callinfos.last());
        if let Some(method) = current.filter(|ci| ci.method_owner.is_some()) {
            return Some(method.clone());
        }
        self.upper.as_ref().and_then(|env| env.method.clone())
    }

    pub(crate) fn frame_id(&self) -> usize {
        self.frames.last().expect("active execution frame").id
    }

    pub(crate) fn return_target(&self) -> usize {
        self.frames
            .last()
            .expect("active execution frame")
            .return_target
    }

    /// The last-line special is local to a method and shared by the blocks
    /// created in that scope, including after the method has returned.
    pub fn last_line(&self) -> Rc<RObject> {
        self.frames
            .last()
            .and_then(|f| f.special.borrow().clone())
            .unwrap_or_else(RObject::nil_rc)
    }

    pub fn set_last_line(&self, value: Rc<RObject>) {
        if let Some(frame) = self.frames.last() {
            *frame.special.borrow_mut() = (!value.is_nil()).then_some(value);
        }
    }

    pub(crate) fn capture_env(&mut self) -> Rc<ENV> {
        let id = self.frame_id();
        if let Some(env) = self.cur_env.get(&id) {
            return env.clone();
        }
        let env = Rc::new(ENV {
            // The lexical home survives return, but a closure must not retain
            // the dynamic call stack of the invocation that created it.
            method: self.lexical_method().map(|ci| {
                Rc::new(CALLINFO {
                    prev: None,
                    ..(*ci).clone()
                })
            }),
            special: self.frames.last().unwrap().special.clone(),
            nlocals: self.current_irep.nlocals,
            __irep_id: self.current_irep.__id,
            upper: self.upper.clone(),
            current_regs_offset: self.current_regs_offset,
            is_expired: Cell::new(false),
            captured: RefCell::new(None),
        });
        self.cur_env.insert(id, env.clone());
        self.has_env_ref.insert(id, true);
        env
    }

    pub(crate) fn leave_frame(&mut self) {
        let frame = self.frames.pop().expect("active execution frame");
        if let Some(env) = self.cur_env.remove(&frame.id) {
            env.capture_no_clone(self.current_regs()[..env.nlocals].to_vec());
            env.expire();
        }
        self.has_env_ref.remove(&frame.id);
        self.upper = frame.caller_upper;
        // A frame can exit by returning, raising, or transferring control from
        // a block. Restore the caller even if this IREP never executed ENTER.
        *self.current_kargs.get_mut() = frame.caller_keywords;
        self.kargs.get_mut().take();
        self.default_visibility = frame.caller_visibility;
        self.lexical_nesting = frame.caller_nesting;
        self.lexical_scope = frame.caller_lexical_scope;
        self.current_n_args.set(frame.caller_n_args);
    }

    /// Executes the current IREP until completion, returning the value in
    /// register 0 or propagating any raised exception as an error. The
    /// top-level `self` is initialized automatically before evaluation.
    pub fn run(&mut self) -> Result<Rc<RObject>, Box<dyn std::error::Error>> {
        let depth = self.frames.len();
        self.enter_frame();
        self.current_irep = self.irep.clone();
        self.pc.set(0);
        self.initialize_locals(1);

        let upper = self.current_breadcrumb.take();
        let new_breadcrumb = Rc::new(Breadcrumb {
            upper,
            event: "run",
            caller: None,
            return_reg: None,
        });
        self.current_breadcrumb.replace(new_breadcrumb);
        let result = self.__run();
        while self.frames.len() > depth {
            self.leave_frame();
        }
        result
    }

    /// Internal run method that manages breadcrumb stack for internal calls.
    pub fn run_internal(&mut self) -> Result<Rc<RObject>, Box<dyn std::error::Error>> {
        let upper = self.current_breadcrumb.take();
        let new_breadcrumb = Rc::new(Breadcrumb {
            upper,
            event: "run_internal",
            caller: None,
            return_reg: None,
        });
        self.current_breadcrumb.replace(new_breadcrumb);
        self.__run()
    }

    pub fn eval_rite(
        &mut self,
        rite: &mut Rite,
    ) -> Result<Rc<RObject>, Box<dyn std::error::Error>> {
        let depth = self.frames.len();
        self.enter_frame();
        let irep = rite_to_irep(rite);
        self.pc.set(0);
        self.current_irep = Rc::new(irep);

        // Each script evaluates against a fresh top-level self; a stale
        // Class/Module in regs[0] would make top-level constant assignments
        // land in the previous script's namespace.
        self.current_regs()[0] = None;
        self.initialize_locals(1);

        let upper = self.current_breadcrumb.take();
        let new_breadcrumb = Rc::new(Breadcrumb {
            upper,
            event: "eval",
            caller: None,
            return_reg: None,
        });
        self.current_breadcrumb.replace(new_breadcrumb);
        let result = self.__run();
        while self.frames.len() > depth {
            self.leave_frame();
        }
        result
    }

    fn __run(&mut self) -> Result<Rc<RObject>, Box<dyn std::error::Error>> {
        let class = self.object_class.clone();
        // Insert top_self
        let top_self = RObject {
            tt: RType::Instance,
            value: RValue::Instance(RInstance {
                class,
                ref_count: 1,
            }),
            object_id: 0.into(),
            singleton_class: RefCell::new(None),
            ivar: RefCell::new(IvarMap::new()),
        }
        .to_refcount_assigned();
        if self.current_regs()[0].is_none() {
            self.current_regs()[0].replace(top_self.clone());
        }
        let _heap = super::prelude::gc::ActiveHeap::enter(&self.heap);
        let mut unwinding = false;

        loop {
            if unwinding && let Some(e) = self.exception.clone() {
                // A break lands on the send recorded by OP_BREAK (see
                // `break_landing`): unwind until the frame owning that crumb
                // returns, then deliver the value into its return register.
                // Without a landing pad it unwinds like any other error.
                let break_landing: Option<(Rc<Breadcrumb>, usize)> =
                    if matches!(e.error_type.borrow().clone(), Error::Break(_)) {
                        self.break_landing.borrow().clone()
                    } else {
                        None
                    };
                let error = e.error_type.borrow().clone();
                if let Some(pos) = self.find_unwind_handler(&error) {
                    // The handler runs as ordinary code; EXCEPT picks the
                    // exception up from here.
                    self.pc.set(pos);
                    unwinding = false;
                    continue;
                }

                if let Error::UnwindJump(target) = error {
                    self.exception.take();
                    self.pc.set(target);
                    unwinding = false;
                    continue;
                }

                if let Error::BlockReturn(id, v) = e.error_type.borrow().clone()
                    && self.frame_id() == id
                {
                    self.exception.take();
                    super::optable::do_return(self, Some(v))?;
                    if self.flag_preemption.get() {
                        break;
                    }
                    unwinding = false;
                    continue;
                }

                // Deliver after the Ruby frame owning the anchored send has
                // returned. Native sends remove their own breadcrumbs before
                // propagating control flow into this loop.
                let crumb_before = self.current_breadcrumb.clone();
                let landed_on_anchor = break_landing.as_ref().is_some_and(|(target, _)| {
                    crumb_before.as_ref().is_some_and(|b| Rc::ptr_eq(b, target))
                });
                let receiver = self.current_regs()[0].clone();
                if super::optable::do_return(self, receiver).is_err() {
                    // The native caller restores its own register window and
                    // propagates the transfer. Never unwind through it here.
                    break;
                }
                if landed_on_anchor
                    && let Some((_, treg)) = break_landing.as_ref()
                    && let Error::Break(brkval) = e.error_type.borrow().clone()
                {
                    self.current_regs()[*treg].replace(brkval);
                    self.exception.take();
                    self.break_landing.take();
                }
                if self.flag_preemption.get() {
                    break;
                } else {
                    continue;
                }
            }

            self.heap.step();
            let pc = self.pc.get();
            if pc >= self.current_irep.code.len() {
                // reached end of the IREP
                break;
            }
            let op = self.current_irep.code[pc];
            let operand = op.operand;
            self.pc.set(pc + 1);

            #[cfg(feature = "insn-limit")]
            {
                let count = self.insn_count.get();
                if count >= self.insn_limit {
                    return Err(Error::internal(format!(
                        "instruction limit exceeded: {} instructions",
                        self.insn_limit
                    ))
                    .into());
                }
                self.insn_count.set(count + 1);
            }

            #[cfg(feature = "mrubyedge-debug")]
            if let Ok(v) = env::var("MRUBYEDGE_DEBUG") {
                let level: i32 = v.parse().unwrap_or(1);
                if level >= 2 {
                    self.debug_dump_to_stdout(32);
                }
                eprintln!(
                    "{:?}: {:?} (pos={} len={})",
                    op.code, operand, op.pos, op.len
                );
            }

            // Only an exception propagated by this dispatch may be reused.
            // Host calls can leave a pending exception after returning Err.
            self.pending_exception = None;
            match consume_expr(self, op.code, &operand, op.pos, op.len) {
                Ok(_) => {}
                Err(e) => {
                    self.prepare_exception(&e, None);
                    self.exception = self.pending_exception.take();
                    unwinding = true;
                    continue;
                }
            }

            if self.flag_preemption.get() {
                break;
            }
        }

        self.flag_preemption.set(false);

        if let Some(e) = self.exception.clone() {
            return Err(e.error_type.borrow().clone().into());
        }

        let retval = match self.current_regs()[0].take() {
            Some(v) => Ok(v),
            None => Ok(Rc::new(RObject::nil())),
        };
        self.current_regs()[0].replace(top_self.clone());

        retval
    }

    pub(crate) fn find_unwind_handler(&self, error: &Error) -> Option<usize> {
        // PC points after the interrupted instruction. Jumps only run handlers
        // whose protected range they leave; returns and breaks skip rescues.
        let pc = self.pc.get();
        self.current_irep
            .catch_handlers
            .iter()
            .rev()
            .find(|ch| {
                (!error.is_control_flow() || ch.type_ == CATCH_TYPE_ENSURE)
                    && ch.begin < pc
                    && pc <= ch.end
                    && !matches!(error, Error::UnwindJump(target)
                    if ch.begin <= *target && *target < ch.end)
            })
            .map(|ch| ch.target)
    }

    pub(crate) fn ensure_registers(&mut self, count: usize) {
        let end = self.current_regs_offset + count;
        if end > self.regs.len() {
            self.regs.resize(end.max(self.regs.len() * 2), None);
        }
    }

    pub(crate) fn current_regs(&mut self) -> &mut [Option<Rc<RObject>>] {
        self.ensure_registers(self.current_irep.nregs + 2);
        &mut self.regs[self.current_regs_offset..]
    }

    /// Locals without explicit assignments start at nil, even when a new
    /// frame reuses registers previously occupied by another method.
    pub(crate) fn initialize_locals(&mut self, supplied: usize) {
        let nlocals = self.current_irep.nlocals;
        if supplied < nlocals {
            self.current_regs()[supplied..nlocals].fill(Some(RObject::nil_rc()));
        }
    }

    pub(crate) fn get_current_regs_cloned(&mut self, i: usize) -> Result<Rc<RObject>, Error> {
        self.current_regs()
            .get(i)
            .map(|slot| slot.clone().unwrap_or_else(RObject::nil_rc))
            .ok_or_else(|| Error::internal(format!("invalid register {i}")))
    }

    pub(crate) fn take_current_regs(&mut self, i: usize) -> Result<Rc<RObject>, Error> {
        self.current_regs()
            .get_mut(i)
            .map(|slot| slot.take().unwrap_or_else(RObject::nil_rc))
            .ok_or_else(|| Error::internal(format!("invalid register {i}")))
    }

    /// Returns the current `self` object from register 0, or an error if it has
    /// not been initialized yet.
    pub fn getself(&mut self) -> Result<Rc<RObject>, Error> {
        self.get_current_regs_cloned(0)
    }

    /// Retrieves `self` without error handling, panicking if register 0 is
    /// empty. Prefer [`VM::getself`] when the value may be absent.
    pub fn must_getself(&mut self) -> Rc<RObject> {
        self.current_regs()[0]
            .clone()
            .expect("self is not assigned")
    }

    pub(crate) fn enter_proc_scope(&mut self, proc: &RProc) {
        if let Some(target) = &proc.lexical_target {
            self.lexical_scope = target.clone();
            self.lexical_nesting = proc.lexical_nesting.clone();
        }
        self.default_visibility = proc.visibility_scope.clone().unwrap_or_default();
        if let Some(target) = &proc.definition_target {
            self.target_class = target.clone();
        }
    }

    pub(crate) fn invoke_native(
        &mut self,
        func: &RFn,
        args: &[Rc<RObject>],
        block: Option<Rc<RObject>>,
    ) -> Result<Rc<RObject>, Error> {
        let prev = std::mem::replace(&mut self.native_block, block);
        let result = func(self, args);
        self.native_block = prev;
        result
    }

    pub(crate) fn copying(&self, receiver: &Rc<RObject>) -> bool {
        self.copying_object
            .as_ref()
            .is_some_and(|obj| Rc::ptr_eq(obj, receiver))
    }

    pub(crate) fn keyword_hash(&self) -> Option<Rc<RObject>> {
        self.current_kargs
            .borrow()
            .as_ref()
            .and_then(|kw| kw.args.clone())
    }

    pub(crate) fn forward_keywords(&self) {
        self.kargs.replace(self.keyword_hash());
    }

    pub(crate) fn native_args<'a>(&self, args: &'a [Rc<RObject>]) -> &'a [Rc<RObject>] {
        if self.native_block.is_some() && !args.is_empty() {
            &args[..args.len() - 1]
        } else {
            args
        }
    }

    /// Keyword arguments with names, for Rust-defined methods. The Ruby VM
    /// retains the original dictionary, including keys that have no name.
    pub fn get_kwargs(&self) -> Option<RHashMap<String, Rc<RObject>>> {
        let context = self.current_kargs.borrow();
        let keywords = context.as_ref()?.args.as_ref();
        let mut names = RHashMap::default();
        if let Some(hash) = keywords
            && let RValue::Hash(entries) = &hash.value
        {
            for (key, value) in entries.borrow().values() {
                if let Ok(name) = key.intern() {
                    names.insert(name.name, value.clone());
                }
            }
        }
        Some(names)
    }

    pub(crate) fn register_fn(&mut self, f: RFn) -> usize {
        self.fn_table.set(Rc::new(f));
        self.fn_table.len() - 1
    }

    pub(crate) fn push_fnblock(&mut self, f: Rc<RFn>) -> Result<(), Error> {
        self.fn_block_stack.push(f)
    }

    pub(crate) fn pop_fnblock(&mut self) -> Result<Rc<RFn>, Error> {
        self.fn_block_stack.pop()
    }

    pub(crate) fn get_fn(&self, i: usize) -> Option<Rc<RFn>> {
        self.fn_table.get(i)
    }

    /// Looks up a previously defined builtin class by name. Panics if the
    /// class does not exist, which usually signals a missing prelude setup.
    pub fn get_class_by_name(&self, name: &str) -> Rc<RClass> {
        self.builtin_class_table
            .get(name)
            .cloned()
            .unwrap_or_else(|| panic!("Class {} not found", name))
    }

    pub fn get_module_by_name(&self, name: &str) -> Rc<RModule> {
        match self.consts.get(name).cloned() {
            Some(obj) => match &obj.value {
                RValue::Module(m) => m.clone(),
                _ => panic!("Module {} not found", name),
            },
            None => panic!("Module {} not found", name),
        }
    }

    pub fn get_const_by_name(&self, name: &str) -> Option<Rc<RObject>> {
        self.consts.get(name).cloned()
    }

    /// Defines a new class under the optional parent module, inheriting from
    /// `superclass` or `Object` by default, and registers it in the constant
    /// table. The resulting class object is returned for further mutation.
    pub fn define_class(
        &mut self,
        name: &str,
        superclass: Option<Rc<RClass>>,
        parent_module: Option<Rc<RModule>>,
    ) -> Rc<RClass> {
        let superclass = match superclass {
            Some(c) => c,
            None => self.object_class.clone(),
        };
        let class = Rc::new(RClass::new(name, Some(superclass), parent_module.clone()));
        class.update_module_weakref();

        let object = RObject::class(class.clone(), self);
        if parent_module.is_none() {
            self.consts.insert(name.to_string(), object.clone());
        }
        if let Some(parent) = parent_module {
            parent
                .consts
                .borrow_mut()
                .insert(name.to_string(), object.clone());
        } else {
            self.object_class
                .consts
                .borrow_mut()
                .insert(name.to_string(), object);
        }
        class
    }

    /// Defines a new module, optionally nested under another module, and stores
    /// it in the VM's constant table so it becomes accessible to Ruby code.
    /// If a module with the same name already exists, it returns the existing one.
    pub fn define_module(&mut self, name: &str, parent_module: Option<Rc<RModule>>) -> Rc<RModule> {
        let existing = if let Some(ref parent) = parent_module {
            parent.consts.borrow().get(name).cloned()
        } else {
            self.consts.get(name).cloned()
        };
        if let Some(existing) = existing
            && let RValue::Module(ref m) = existing.value
        {
            return m.clone();
        }
        let module = Rc::new(RModule::new(name));
        if let Some(ref parent) = parent_module {
            module.parent.replace(Some(parent.clone()));
        }
        let object = RObject::class_or_module(module.clone(), self);
        if parent_module.is_none() {
            self.consts.insert(name.to_string(), object.clone());
        }
        if let Some(parent) = parent_module {
            parent.consts.borrow_mut().insert(name.to_string(), object);
        } else {
            self.object_class
                .consts
                .borrow_mut()
                .insert(name.to_string(), object);
        }
        module
    }

    pub(crate) fn define_standard_class(&mut self, name: &'static str) -> Rc<RClass> {
        let class = self.define_class(name, None, None);
        self.builtin_class_table.insert(name, class.clone());
        class
    }

    pub(crate) fn define_standard_class_with_superclass(
        &mut self,
        name: &'static str,
        superclass: Rc<RClass>,
    ) -> Rc<RClass> {
        let class = self.define_class(name, Some(superclass.clone()), None);
        self.builtin_class_table.insert(name, class.clone());
        class
    }

    #[allow(dead_code)]
    pub(crate) fn define_standard_class_under(
        &mut self,
        name: &'static str,
        parent: Rc<RModule>,
    ) -> Rc<RClass> {
        let class = self.define_class(name, None, Some(parent));
        self.builtin_class_table.insert(name, class.clone());
        class
    }

    #[allow(dead_code)]
    pub(crate) fn define_standard_class_with_superclass_under(
        &mut self,
        name: &'static str,
        superclass: Rc<RClass>,
        parent: Rc<RModule>,
    ) -> Rc<RClass> {
        let class = self.define_class(name, Some(superclass.clone()), Some(parent));
        self.builtin_class_table.insert(name, class.clone());
        class
    }

    #[allow(unused)]
    pub fn debug_dump_to_stdout(&mut self, max_breadcrumb_level: usize) {
        #[cfg(feature = "mrubyedge-debug")]
        {
            use crate::yamrb::helpers::mrb_call_inspect;
            eprintln!("=== VM Dump ===");
            eprintln!("ID: {}", self.id);
            eprintln!("Current IREP ID: {}", self.current_irep.__id);
            eprintln!("PC: {}", self.pc.get());
            let current_regs_offset = self.current_regs_offset;
            eprintln!("IREPs:");
            self.current_irep
                .code
                .iter()
                .enumerate()
                .for_each(|(i, op)| {
                    eprintln!("{:04} {:?}: {:?}", i, op.code, op.operand);
                });
            eprintln!("Current Regs Offset: {}", current_regs_offset);
            eprintln!("Regs:");
            let size = self.regs.len();
            for i in 0..size {
                let reg = self.regs.get(i).unwrap().clone();
                if let Some(obj) = reg {
                    let inspect: String = mrb_call_inspect(self, obj.clone())
                        .unwrap()
                        .as_ref()
                        .try_into()
                        .unwrap_or_else(|_| "(uninspectable)".into());
                    if i < current_regs_offset {
                        eprintln!("  R{}(--): {}(oid={})", i, inspect, obj.object_id.get());
                    } else {
                        eprintln!(
                            "  R{}(R{}): {}(oid={})",
                            i,
                            i - current_regs_offset,
                            inspect,
                            obj.object_id.get()
                        );
                    }
                } else if i < 16 || i < current_regs_offset {
                    eprintln!("  R{}(--): <None>", i);
                } else {
                    break;
                }
            }
            // eprintln!("Current CallInfo: {:?}", self.current_callinfo);
            eprintln!("Target Class: {}", self.target_class.name());
            eprintln!(
                "Exception: {:?}",
                self.exception
                    .as_deref()
                    .map(|e| e.error_type.borrow().clone())
            );
            eprintln!("--- Breadcrumb ---");
            if let Some(bc) = &self.current_breadcrumb {
                bc.display_breadcrumb_for_debug(0, max_breadcrumb_level);
            } else {
                eprintln!("(none)");
            }
            eprintln!("=== End of VM Dump ===");
        }
    }

    pub fn get_outermost_env(&self) -> Option<Rc<ENV>> {
        let mut env = self.upper.clone();
        while let Some(e) = env.clone() {
            if e.upper.is_none() {
                return env;
            }
            env = e.upper.clone();
        }
        env
    }
}

fn interpret_insn(mut insns: &[u8]) -> Vec<Op> {
    let mut pos: usize = 0;
    let mut ops = Vec::new();
    while !insns.is_empty() {
        let remaining = insns.len();
        let (opcode, fetched) = insn::decode(&mut insns).expect("invalid instruction");
        let len = remaining - insns.len();
        ops.push(Op::new(opcode, fetched, pos, len));
        pos += len;
    }
    ops
}

fn load_irep_1(reps: &mut [Irep], pos: usize) -> (IREP, usize) {
    let irep = &mut reps[pos];
    let mut irep1 = IREP {
        __id: NEXT_IREP_ID.fetch_add(1, Ordering::SeqCst),
        nlocals: irep.nlocals(),
        nregs: irep.nregs(),
        rlen: irep.rlen(),
        code: Vec::new(),
        syms: Vec::new(),
        pool: Vec::new(),
        reps: Vec::new(),
        lv: None,
        debug_info: None,
        const_cache: RefCell::new(Vec::new()),
        catch_handlers: Vec::new(),
        send_cache: RefCell::new(Vec::new()),
    };
    for sym in irep.syms.iter() {
        irep1
            .syms
            .push(RSym::new(sym.to_string_lossy().to_string()));
    }
    for val in irep.pool.iter() {
        match val {
            crate::rite::PoolValue::Str(s) | crate::rite::PoolValue::SStr(s) => {
                irep1.pool.push(match std::str::from_utf8(s) {
                    Ok(text) => RPool::Str(text.to_owned()),
                    Err(_) => RPool::Data(s.clone()),
                });
            }
            crate::rite::PoolValue::Int32(i) => {
                irep1.pool.push(RPool::Int(*i as i64));
            }
            crate::rite::PoolValue::Int64(i) => {
                irep1.pool.push(RPool::Int(*i));
            }
            crate::rite::PoolValue::Float(f) => {
                irep1.pool.push(RPool::Float(*f));
            }
            crate::rite::PoolValue::BigInt(_) => {
                irep1.pool.push(RPool::BigInt);
            }
        }
    }
    let code = interpret_insn(irep.insn);
    let index_of = |pos: usize| {
        code.iter()
            .position(|op| op.pos == pos)
            .unwrap_or(code.len())
    };
    for ch in irep.catch_handlers.iter() {
        irep1.catch_handlers.push(CatchTarget {
            type_: ch.type_,
            begin: index_of(ch.start),
            end: index_of(ch.end),
            target: index_of(ch.target),
        });
    }
    let mut map = RHashMap::default();
    for (reg, name) in irep.lv.iter().enumerate() {
        if let Some(name) = name {
            // lv register index in mruby is 1-based
            map.insert(reg + 1, name.to_string_lossy().to_string());
        }
    }
    if !map.is_empty() {
        irep1.lv = Some(map);
    }

    if !irep.debug_files.is_empty() {
        irep1.debug_info = Some(DebugInfo {
            pc_count: irep.insn.len(),
            files: irep.debug_files.clone(),
        });
    }
    irep1.code = code;
    irep1.send_cache = RefCell::new(vec![None; irep1.code.len()]);
    (irep1, pos + 1)
}

fn load_irep_0(reps: &mut [Irep], pos: usize) -> (IREP, usize) {
    let (mut irep0, newpos) = load_irep_1(reps, pos);
    let mut pos = newpos;
    for _ in 0..irep0.rlen {
        let (rep, newpos) = load_irep_0(reps, pos);
        pos = newpos;
        irep0.reps.push(Rc::new(rep));
    }
    (irep0, pos)
}

// This will consume the Rite object and return the IREP
fn rite_to_irep(rite: &mut Rite) -> IREP {
    let (irep0, _) = load_irep_0(&mut rite.irep, 0);
    irep0
}

#[derive(Debug, Clone)]
pub struct IREP {
    pub __id: usize,

    pub nlocals: usize,
    pub nregs: usize, // NOTE: is u8 better?
    pub rlen: usize,
    pub code: Vec<Op>,
    pub syms: Vec<RSym>,
    pub pool: Vec<RPool>,
    pub reps: Vec<Rc<IREP>>,
    pub lv: Option<RHashMap<usize, String>>,
    pub debug_info: Option<DebugInfo>,
    pub catch_handlers: Vec<CatchTarget>,
    /// Per-call-site cache for OP_GETCONST, indexed by instruction byte
    /// offset. A slot is valid while `version` matches the VM's
    /// `const_version` and the resolving namespace identity holds.
    pub const_cache: RefCell<Vec<Option<ConstCacheEntry>>>,
    /// Inline method dispatch cache, one slot per instruction. `do_op_send`
    /// reads and fills its slot at the instruction index; entries go stale
    /// when the global method version moves.
    pub send_cache: RefCell<Vec<Option<SendCacheEntry>>>,
}

#[derive(Debug, Clone)]
pub struct ConstCacheEntry {
    pub version: u64,
    /// Namespace the constant was resolved through, by identity; guards the
    /// same site against seeing a different lexical scope.
    pub ns: Option<Rc<RModule>>,
    pub nesting: Rc<[Rc<RModule>]>,
    pub value: Rc<RObject>,
}

/// One inline cache slot: the last method a bytecode send site resolved to
/// for a given receiver class, stamped with the method version at fill time.
#[derive(Debug, Clone)]
pub struct SendCacheEntry {
    pub version: u64,
    pub klass: Rc<RClass>,
    pub owner: Rc<RModule>,
    pub method: RProc,
}

/// Debug locations use byte offsets in the original instruction sequence.
#[derive(Debug, Clone)]
pub struct DebugInfo {
    pub pc_count: usize,
    pub files: Vec<crate::rite::DebugFile>,
}

impl IREP {
    /// Returns the source line at an instruction byte offset, like mruby's
    /// mrb_debug_get_line. Missing debug data and out-of-range PCs return None.
    pub fn debug_line(&self, pc: usize) -> Option<u32> {
        let file = self.debug_file(pc)?;
        crate::rite::line_at(&file.lines, u32::try_from(pc).ok()?).filter(|line| *line > 0)
    }

    /// Returns the source filename at an instruction byte offset.
    pub fn debug_filename(&self, pc: usize) -> Option<&std::ffi::CStr> {
        Some(self.debug_file(pc)?.filename.as_c_str())
    }

    fn debug_file(&self, pc: usize) -> Option<&crate::rite::DebugFile> {
        let info = self.debug_info.as_ref()?;
        if pc >= info.pc_count {
            return None;
        }
        let pc = u32::try_from(pc).ok()?;
        let index = info.files.partition_point(|file| file.start_pos <= pc);
        info.files.get(index.checked_sub(1)?)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CatchTarget {
    pub type_: u8,
    pub begin: usize,
    pub end: usize,
    pub target: usize,
}

pub const CATCH_TYPE_ENSURE: u8 = 1;

#[derive(Debug, Clone)]
pub struct CALLINFO {
    pub prev: Option<Rc<CALLINFO>>,
    pub method_id: RSym,
    pub pc_irep: Rc<IREP>,
    pub pc: usize,
    pub current_regs_offset: usize,
    pub target_class: TargetContext,
    pub n_args: usize,
    pub return_reg: usize,
    pub method_owner: Option<Rc<RModule>>,
    pub has_block: Cell<bool>,
}

#[derive(Debug, Clone)]
pub struct ENV {
    pub(crate) method: Option<Rc<CALLINFO>>,
    pub special: Rc<RefCell<Option<Rc<RObject>>>>,
    pub nlocals: usize,
    pub __irep_id: usize,
    pub upper: Option<Rc<ENV>>,
    pub captured: RefCell<Option<Vec<Option<Rc<RObject>>>>>,
    pub current_regs_offset: usize,
    pub is_expired: Cell<bool>,
}

impl ENV {
    #[allow(unused)]
    pub(crate) fn has_captured(&self) -> bool {
        self.captured.borrow().is_some()
    }

    #[allow(unused)]
    pub(crate) fn capture(&self, regs: &[Option<Rc<RObject>>]) {
        let mut captured = self.captured.borrow_mut();
        captured.replace(regs.to_vec());
    }

    pub(crate) fn capture_no_clone(&self, regs: Vec<Option<Rc<RObject>>>) {
        let mut captured = self.captured.borrow_mut();
        captured.replace(regs);
    }

    pub(crate) fn expire(&self) {
        self.is_expired.set(true);
    }

    pub(crate) fn expired(&self) -> bool {
        self.is_expired.get()
    }
}
