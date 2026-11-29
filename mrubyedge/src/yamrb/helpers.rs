use std::rc::Rc;

use crate::{Error, yamrb::vm::Breadcrumb};

use super::{
    optable::{kwarg_op_enter, kwarg_op_return, push_callinfo},
    value::{
        AsModule, FastOp, InlineAttr, RClass, RFn, RModule, RObject, RProc, RSym, RValue,
        resolve_method,
    },
    vm::{TargetContext, VM},
};

fn call_block(
    vm: &mut VM,
    block: RProc,
    recv: Rc<RObject>,
    args: &[Rc<RObject>],
    passed_block: Option<Rc<RObject>>,
    method_info: Option<(RSym, Rc<RModule>)>,
    return_register: usize,
) -> Result<Rc<RObject>, Error> {
    let irep = block
        .irep
        .clone()
        .ok_or_else(|| Error::RuntimeError("No IREP".to_string()))?;
    let is_method = method_info.is_some();
    let frame_depth = vm.frames.len();
    let prev_upper = vm.upper.clone();
    let (method_id, method_owner) = match method_info {
        Some((id, owner)) => (id, Some(owner)),
        None => (RSym::new("<block>".to_string()), None),
    };
    let prev_n_args = vm.current_n_args.get();
    push_callinfo(vm, method_id, args.len(), method_owner, return_register);

    vm.enter_proc_scope(&block);
    if !is_method {
        let frame = vm.frames.last_mut().unwrap();
        frame.is_lambda = block.is_lambda;
        frame.break_scope = block
            .break_scope
            .as_ref()
            .and_then(|cell| cell.get())
            .cloned();
        if let Some(env) = &block.environ {
            frame.special = env.special.clone();
        }
        frame.return_target = block.return_target.unwrap_or(frame.id);
    }

    if let Some(ci) = &vm.current_callinfo {
        ci.has_block.set(
            passed_block
                .as_ref()
                .is_some_and(|b| !matches!(b.value, RValue::Nil)),
        );
    }
    let old_callinfo = vm.current_callinfo.take();
    if let Some(ci) = &old_callinfo {
        vm.suspended_callinfos.push(ci.clone());
    }

    // Native-to-Ruby calls have no bytecode send register to reuse. Place
    // the callee after the caller's live window so nested calls and open
    // closures always see their own locals.
    vm.current_regs_offset += vm.current_irep.nregs.max(2);
    let window = irep.nregs.max(args.len() + 2);
    vm.ensure_registers(window);
    let regs = &mut vm.regs[vm.current_regs_offset..][..window];
    regs.fill(None);
    regs[0] = Some(recv);
    for (slot, arg) in regs[1..].iter_mut().zip(args) {
        *slot = Some(arg.clone());
    }
    regs[args.len() + 1] = Some(passed_block.unwrap_or_else(RObject::nil_rc));

    vm.pc.set(0);
    vm.current_irep = irep;
    vm.initialize_locals(args.len() + 2);
    // The callee's environ becomes the active upper env, but the caller's must
    // be restored on return. Deriving the restore from the callee's environ
    // chain used to clobber `vm.upper` to `None` after native->Ruby calls,
    // corrupting the upvar chain of enclosing blocks.
    vm.upper = block.environ;

    let res = vm.run_internal();
    while vm.frames.len() > frame_depth {
        vm.leave_frame();
    }
    if res.is_err() {
        vm.pending_exception = vm
            .exception
            .clone()
            .filter(|exception| !exception.error_type.borrow().is_control_flow());
    }
    if old_callinfo.is_some() {
        vm.suspended_callinfos.pop();
    }

    vm.regs[vm.current_regs_offset..][..window].fill(None);
    vm.current_n_args.set(prev_n_args);

    if let Some(ci) = old_callinfo {
        if let Some(prev) = &ci.prev {
            vm.current_callinfo.replace(prev.clone());
        }
        vm.current_irep = ci.pc_irep.clone();
        vm.pc.set(ci.pc);
        vm.current_regs_offset = ci.current_regs_offset;
        vm.target_class = ci.target_class.clone();
    }
    vm.upper = prev_upper;

    match &res {
        Ok(res) => Ok(res.clone()),
        Err(e) => {
            let err = if let Some(e) = e.downcast_ref::<Error>() {
                e.clone()
            } else {
                // TODO: Rust level error
                Error::RuntimeError(format!("{:?}", e.as_ref()))
            };
            Err(err)
        }
    }
}

/// Calls a Ruby block (Proc) with the given receiver and arguments.
///
/// # Arguments
///
/// * `vm` - The virtual machine instance
/// * `block` - The block object to call (must be a Proc)
/// * `recv` - Optional receiver object. If None, uses the block's self
/// * `args` - Array of arguments to pass to the block
///
/// # Returns
///
/// Returns the result of the block execution or an error if the call fails.
pub fn mrb_call_block(
    vm: &mut VM,
    block: Rc<RObject>,
    recv: Option<Rc<RObject>>,
    args: &[Rc<RObject>],
    return_register: usize,
) -> Result<Rc<RObject>, Error> {
    invoke_block(vm, block, recv, args, None, return_register, None)
}

pub(crate) fn mrb_call_block_under(
    vm: &mut VM,
    block: Rc<RObject>,
    recv: Rc<RObject>,
    args: &[Rc<RObject>],
    target: TargetContext,
) -> Result<Rc<RObject>, Error> {
    invoke_block(vm, block, Some(recv), args, None, 0, Some(target))
}

pub(crate) fn invoke_block(
    vm: &mut VM,
    block: Rc<RObject>,
    recv: Option<Rc<RObject>>,
    args: &[Rc<RObject>],
    passed_block: Option<Rc<RObject>>,
    return_register: usize,
    target: Option<TargetContext>,
) -> Result<Rc<RObject>, Error> {
    let mut block = match &block.value {
        RValue::Proc(p) => p.clone(),
        _ => return Err(Error::TypeMismatch),
    };
    let old_visibility = vm.default_visibility.clone();
    if let Some(target) = target {
        block.definition_target = Some(target);
        block.visibility_scope = Some(Rc::default());
    }
    let recv = match recv {
        Some(r) => r,
        None => block
            .block_self
            .clone()
            .ok_or_else(|| Error::RuntimeError("No block self assigned".to_string()))?,
    };
    let upper = vm.current_breadcrumb.take();
    let new_breadcrumb = Rc::new(Breadcrumb {
        upper,
        event: "block_call",
        caller: None,
        return_reg: None,
    });
    vm.current_breadcrumb.replace(new_breadcrumb);
    let res = if block.is_rb_func {
        call_block(vm, block, recv, args, passed_block, None, return_register)
    } else if let Some(callback) = block.native_callback {
        let mut native_args = args.to_vec();
        if let Some(explicit) = &passed_block {
            native_args.push(explicit.clone());
        }
        let previous_self = vm.current_regs()[0].replace(recv);
        kwarg_op_enter(vm);
        let result = vm.invoke_native(&callback.0, &native_args, passed_block);
        kwarg_op_return(vm);
        vm.current_regs()[0] = previous_self;
        result
    } else if block.is_fnblock {
        let func = vm.pop_fnblock()?;
        let res = func(vm, args);
        vm.push_fnblock(func)?;
        res
    } else {
        Err(Error::RuntimeError(
            "Cannot call non-block RProc".to_string(),
        ))
    };
    let cur = vm.current_breadcrumb.take().expect("not found breadcrumb");
    if let Some(upper) = &cur.as_ref().upper {
        vm.current_breadcrumb.replace(upper.clone());
    }
    vm.default_visibility = old_visibility;
    res
}

/// Creates a Proc whose Rust closure and captures live as long as the Proc.
/// An explicit block is appended to the arguments, as for native methods.
pub fn mrb_native_proc(vm: &mut VM, callback: RFn) -> Result<Rc<RObject>, Error> {
    let proc = RProc {
        break_scope: None,
        lexical_target: None,
        lexical_nesting: Rc::default(),
        visibility_scope: None,
        definition_target: None,
        is_lambda: false,
        return_target: None,
        unimplemented: false,
        is_rb_func: false,
        is_fnblock: true,
        native_callback: Some(super::value::NativeCallback(Rc::new(callback))),
        sym_id: None,
        next: None,
        irep: None,
        func: None,
        environ: None,
        block_self: Some(vm.getself()?),
        fast_op: None,
        inline_attr: None,
    };
    Ok(RObject::proc(proc).to_refcount_assigned())
}

/// Runs one iteration of a block for a native iterator. A `break` inside the
/// block stops the iteration and its value becomes the method's result (Ruby
/// semantics); the pending exception is consumed so it does not re-fire as a
/// phantom error in the enclosing loop. Returns `Ok(Some(value))` when the
/// block broke.
pub fn mrb_call_block_breakable(
    vm: &mut VM,
    block: Rc<RObject>,
    recv: Option<Rc<RObject>>,
    args: &[Rc<RObject>],
) -> Result<Option<Rc<RObject>>, Error> {
    match mrb_call_block(vm, block, recv, args, 0) {
        Ok(_) => Ok(None),
        Err(Error::Break(v)) => {
            if let Some((target, _)) = vm.break_landing.borrow().as_ref()
                && !vm
                    .current_breadcrumb
                    .as_ref()
                    .is_some_and(|here| Rc::ptr_eq(here, target))
            {
                // A forwarded block can break out of a Ruby method above
                // this native iterator. Only its original send consumes it.
                return Err(Error::Break(v));
            }
            vm.exception.take();
            vm.break_landing.take();
            Ok(Some(v))
        }
        Err(e) => Err(e),
    }
}

/// Calls a method on an object by name with the given arguments.
///
/// This is the main function call interface for invoking Ruby methods from Rust code.
///
/// # Arguments
///
/// * `vm` - The virtual machine instance
/// * `top_self` - Optional receiver object. If None, uses the "top self"
/// * `name` - The name of the method to call
/// * `args` - Array of arguments to pass to the method
///
/// # Returns
///
/// Returns the result of the method call or an error if the method is not found or execution fails.
pub fn mrb_funcall(
    vm: &mut VM,
    top_self: Option<Rc<RObject>>,
    name: &str,
    args: &[Rc<RObject>],
) -> Result<Rc<RObject>, Error> {
    mrb_funcall_with_block(vm, top_self, name, args, None)
}

/// Calls a method with positional arguments and a separate optional block.
/// A Proc in `args` is an ordinary positional argument, not an implicit block.
/// Native methods receive the block appended to their argument slice.
pub fn mrb_funcall_with_block(
    vm: &mut VM,
    top_self: Option<Rc<RObject>>,
    name: &str,
    args: &[Rc<RObject>],
    block: Option<Rc<RObject>>,
) -> Result<Rc<RObject>, Error> {
    let recv: Rc<RObject> = match &top_self {
        Some(obj) => obj.clone(),
        None => vm.getself()?,
    };
    let binding = recv.singleton_or_this_class(vm);
    let (owner_module, method) = match vm.resolve_method_cached(&binding, name) {
        Some((owner, method)) => (owner, method),
        None => {
            if name == "method_missing" {
                return Err(Error::Internal(
                    "[BUG] method_missing not defined".to_string(),
                ));
            }

            let mut mm_args = vec![Rc::new(RObject::symbol(RSym::new(name.to_string())))];
            mm_args.extend_from_slice(args);
            return mrb_funcall_with_block(vm, top_self, "method_missing", &mm_args, block);
        }
    };

    let upper = vm.current_breadcrumb.take();
    let new_breadcrumb = Rc::new(Breadcrumb {
        upper,
        event: "funcall",
        caller: Some(name.to_string()),
        return_reg: None,
    });
    vm.current_breadcrumb.replace(new_breadcrumb);

    let res = if method.is_rb_func {
        let method_id = method
            .sym_id
            .clone()
            .unwrap_or_else(|| RSym::new(name.to_string()));
        call_block(
            vm,
            method,
            recv.clone(),
            args,
            block,
            Some((method_id, owner_module)),
            0, // unused
        )
    } else {
        let prev = vm.current_regs()[0].replace(recv.clone());
        let func = vm.fn_table.get(method.func.unwrap()).unwrap();
        let mut native_args = args.to_vec();
        if let Some(block) = &block {
            native_args.push(block.clone());
        }
        kwarg_op_enter(vm);
        let res = vm.invoke_native(&func, &native_args, block);
        kwarg_op_return(vm);
        if let Err(error) = &res {
            vm.prepare_exception(error, Some(name));
        }
        if let Some(prev) = prev {
            vm.current_regs()[0].replace(prev);
        } else {
            vm.current_regs()[0].take();
        }

        res
    };
    let cur = vm.current_breadcrumb.take().expect("not found breadcrumb");
    if let Some(upper) = &cur.as_ref().upper {
        vm.current_breadcrumb.replace(upper.clone());
    }

    res
}

pub fn mrb_call_inspect(vm: &mut VM, recv: Rc<RObject>) -> Result<Rc<RObject>, Error> {
    let binding = recv.get_class(vm);
    let (owner_module, method) = resolve_method(&binding, "inspect")
        .ok_or_else(|| Error::NoMethodError("inspect".to_string()))?;
    if method.is_rb_func {
        let method_id = method
            .sym_id
            .clone()
            .unwrap_or_else(|| RSym::new("inspect".to_string()));
        call_block(
            vm,
            method,
            recv.clone(),
            &[],
            None,
            Some((method_id, owner_module)),
            0, // unused
        )
    } else {
        let old = vm.current_regs()[0].replace(recv.clone());
        let func = vm.fn_table.get(method.func.unwrap()).unwrap();
        let res = func(vm, &[]);
        if let Some(old) = old {
            vm.current_regs()[0].replace(old);
        } else {
            vm.current_regs()[0].take();
        }
        res
    }
}

pub fn mrb_call_p(vm: &mut VM, recv: Rc<RObject>) {
    let inspect = mrb_call_inspect(vm, recv).expect("failed to call inspect");
    let inspect: String = inspect
        .as_ref()
        .try_into()
        .expect("failed to convert to string");
    eprintln!("{}", inspect);
}

fn native_method(vm: &mut VM, name: &str, cmethod: RFn) -> RProc {
    RProc {
        break_scope: None,
        lexical_target: None,
        lexical_nesting: Rc::default(),
        visibility_scope: None,
        definition_target: None,
        is_lambda: false,
        return_target: None,
        unimplemented: false,
        is_rb_func: false,
        is_fnblock: false,
        native_callback: None,
        sym_id: Some(RSym::new(name.to_string())),
        next: None,
        irep: None,
        func: Some(vm.register_fn(cmethod)),
        environ: None,
        block_self: None,
        fast_op: None,
        inline_attr: None,
    }
}

/// Defines a C method (native Rust function) on a Ruby class.
///
/// # Arguments
///
/// * `vm` - The virtual machine instance
/// * `klass` - The class to define the method on
/// * `name` - The name of the method
/// * `cmethod` - The native Rust function to bind as a method
pub fn mrb_define_cmethod(vm: &mut VM, klass: impl AsModule, name: &str, cmethod: RFn) {
    let method = native_method(vm, name, cmethod);
    mrb_define_method(vm, klass, name, method);
}

/// Like [`mrb_define_cmethod`], but tags the method as an attribute accessor
/// so send-site cache hits can run the ivar access inline.
pub fn mrb_define_cmethod_attr(
    vm: &mut VM,
    klass: impl AsModule,
    name: &str,
    attr: InlineAttr,
    cmethod: RFn,
) {
    let mut method = native_method(vm, name, cmethod);
    method.inline_attr = Some(Rc::new(attr));
    mrb_define_method(vm, klass, name, method);
}

/// Like [`mrb_define_cmethod`], but tags the method for the inline numeric
/// send fast path.
pub fn mrb_define_cmethod_fast(
    vm: &mut VM,
    klass: impl AsModule,
    name: &str,
    fast_op: FastOp,
    cmethod: RFn,
) {
    let mut method = native_method(vm, name, cmethod);
    method.fast_op = Some(fast_op);
    mrb_define_method(vm, klass, name, method);
}

/// Defines a Ruby method (RProc) on a Ruby class.
///
/// # Arguments
///
/// * `vm` - The virtual machine instance
/// * `klass` - The class to define the method on
/// * `name` - The name of the method
/// * `method` - The Ruby proc to bind as a method
pub fn mrb_define_method(vm: &mut VM, klass: impl AsModule, name: &str, method: RProc) {
    let module = klass.as_module();
    module.undefined.borrow_mut().remove(name);
    module.visibility.borrow_mut().remove(name);
    module.procs.borrow_mut().insert(name.to_owned(), method);
    vm.bump_method_version();
}

pub fn mrb_define_class_cmethod(vm: &mut VM, klass: Rc<RClass>, name: &str, cmethod: RFn) {
    let singleton = RObject::class_singleton(klass, vm);
    mrb_define_cmethod(vm, singleton, name, cmethod);
}

/// Defines a singleton C method (native Rust function) on a specific Ruby object.
///
/// Singleton methods are methods defined on individual objects rather than classes.
///
/// # Arguments
///
/// * `vm` - The virtual machine instance
/// * `dest` - The object to define the singleton method on
/// * `name` - The name of the method
/// * `cmethod` - The native Rust function to bind as a singleton method
pub fn mrb_define_singleton_cmethod(vm: &mut VM, dest: Rc<RObject>, name: &str, cmethod: RFn) {
    let method = native_method(vm, name, cmethod);
    mrb_define_singleton_method(vm, dest, name, method);
}

/// Defines a singleton Ruby method (RProc) on a specific Ruby object.
///
/// Singleton methods are methods defined on individual objects rather than classes.
///
/// # Arguments
///
/// * `vm` - The virtual machine instance
/// * `dest` - The object to define the singleton method on
/// * `name` - The name of the method
/// * `method` - The Ruby proc to bind as a singleton method
pub fn mrb_define_singleton_method(vm: &mut VM, dest: Rc<RObject>, name: &str, method: RProc) {
    let singleton = dest.initialize_or_get_singleton_class(vm);
    mrb_define_method(vm, singleton, name, method);
}

/// Defines a C method (native Rust function) on a Ruby module.
///
/// # Arguments
///
/// * `vm` - The virtual machine instance
/// * `module` - The module to define the method on
/// * `name` - The name of the method
/// * `cmethod` - The native Rust function to bind as a method
pub fn mrb_define_module_cmethod(vm: &mut VM, module: Rc<RModule>, name: &str, cmethod: RFn) {
    mrb_define_cmethod(vm, module, name, cmethod);
}

/// Defines a Ruby method (RProc) on a Ruby module.
///
/// # Arguments
///
/// * `vm` - The virtual machine instance
/// * `module` - The module to define the method on
/// * `name` - The name of the method
/// * `method` - The Ruby proc to bind as a method
pub fn mrb_define_module_method(vm: &mut VM, module: Rc<RModule>, name: &str, method: RProc) {
    mrb_define_method(vm, module, name, method);
}

#[test]
fn test_mrb_inspect() -> Result<(), Box<dyn std::error::Error>> {
    let mut vm = VM::empty();
    let old_top_self = RObject::integer(1).to_refcount_assigned();
    vm.current_regs()[0].replace(old_top_self.clone());

    let class_a = vm.define_class("A", None, None);
    let class_a = RObject::class(class_a, &mut vm);
    let obj_a = mrb_funcall(&mut vm, Some(class_a), "new", &[])?;
    let res = mrb_call_inspect(&mut vm, obj_a.clone()).unwrap();
    let res_str: String = res.as_ref().try_into().unwrap();
    assert_eq!(
        res_str,
        "#<A:0x".to_string() + &format!("{:016x}", obj_a.object_id.get()) + ">"
    );

    // assert not to brake registers
    let updated = vm.get_current_regs_cloned(0)?;
    assert_eq!(updated.object_id.get(), old_top_self.object_id.get());

    Ok(())
}
