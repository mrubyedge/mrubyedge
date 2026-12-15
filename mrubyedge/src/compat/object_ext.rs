// Object/Kernel methods missing from the mrubyedge prelude: reflection over
// instance variables, tap/then, Kernel conversions and print.

use std::rc::Rc;

use crate::Error;
use crate::compat::util::{arg_string, class_rc, inherits_from, native};
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall, mrb_funcall_with_block};
use crate::yamrb::value::{RClass, RObject, RSym, RValue};
use crate::yamrb::vm::VM;

use super::{BlockResult, block_of, call_block_catch_break, pos_args};

/// Accepts "x", "@x" or :x / :@x as an ivar name.
fn name_arg(args: &[Rc<RObject>], i: usize) -> Result<String, Error> {
    let a = args
        .get(i)
        .ok_or_else(|| Error::ArgumentError(format!("missing argument {i}")))?;
    match &a.value {
        RValue::Symbol(sym) => Ok(ivar_name(&sym.name)),
        RValue::String(_, _) => arg_string(args, i).map(|s| ivar_name(&s)),
        _ => Err(Error::ArgumentError(format!("bad name at arg {i}"))),
    }
}

fn ivar_name(raw: &str) -> String {
    match raw.strip_prefix('@') {
        Some(stripped) => format!("@{stripped}"),
        None => format!("@{raw}"),
    }
}

// Object#instance_variable_get(name).
fn cm_ivar_get(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let name = name_arg(args, 0)?;
    let this = vm.getself()?;
    Ok(this.get_ivar(&name))
}

// Object#instance_variable_set(name, value).
fn cm_ivar_set(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let name = name_arg(args, 0)?;
    let value = args
        .get(1)
        .cloned()
        .ok_or_else(|| Error::ArgumentError("missing value".into()))?;
    let this = vm.getself()?;
    // Immediates are shared, so writing an ivar on one would leak to every
    // instance; MRI forbids it with FrozenError.
    if this.is_immediate() {
        return Err(Error::TaggedError(
            "FrozenError".to_string(),
            format!("can't modify frozen {}", this.get_class(vm).full_name()),
        ));
    }
    this.set_ivar(name, value.clone())?;
    Ok(value)
}

// Object#instance_variable_defined?(name).
fn cm_ivar_defined(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let name = name_arg(args, 0)?;
    let this = vm.getself()?;
    Ok(RObject::boolean_rc(this.ivar.borrow().contains_key(&name)))
}

// Object#instance_variables.
fn cm_instance_variables(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let mut names: Vec<String> = this.ivar.borrow().keys().map(|n| n.to_string()).collect();
    names.sort();
    let out = names
        .into_iter()
        .map(|n| RObject::symbol_rc(RSym::new(n)))
        .collect();
    Ok(RObject::array(out).to_refcount_assigned())
}

// Object#tap { |x| }: yields self, returns self.
fn cm_tap(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = block_of(args).ok_or_else(|| Error::ArgumentError("no block given".into()))?;
    let this = vm.getself()?;
    match call_block_catch_break(vm, &block, std::slice::from_ref(&this))? {
        BlockResult::Broke(v) => Ok(v),
        BlockResult::Value(_) => Ok(this),
    }
}

// Object#then { |x| } (yield_self): returns the block result.
fn cm_then(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let block = block_of(args).ok_or_else(|| Error::ArgumentError("no block given".into()))?;
    let this = vm.getself()?;
    match call_block_catch_break(vm, &block, std::slice::from_ref(&this))? {
        BlockResult::Broke(v) | BlockResult::Value(v) => Ok(v),
    }
}

// Object#send / __send__: same visibility rules as public_send here.
fn cm_send(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let name = args
        .first()
        .ok_or_else(|| Error::ArgumentError("send requires a method name".into()))?;
    let name = String::try_from(name.as_ref())
        .map_err(|_| Error::ArgumentError("bad method name".into()))?;
    let rest = &args[1..];
    let positional = pos_args(rest).to_vec();
    mrb_funcall_with_block(vm, Some(this), &name, &positional, block_of(rest))
}

// Object#eql?(other): equality without numeric cross-type coercion; the
// default == is close enough for this engine.
fn cm_eql(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let other = args
        .first()
        .cloned()
        .ok_or_else(|| Error::ArgumentError("eql? requires an argument".into()))?;
    mrb_funcall(vm, Some(this), "==", std::slice::from_ref(&other))
}

// Object#hash: identity-based hash code.
fn cm_object_hash(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    Ok(RObject::integer_rc(this.object_id.get() as i64))
}

// Object#freeze (documented no-op) and #frozen? (always false in this VM).
fn cm_freeze(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    vm.getself()
}

fn cm_frozen(_vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(RObject::boolean_rc(false))
}

// Kernel#print(*args): to_s of every argument, no trailing newline.
fn cm_print(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let mut line = String::new();
    for a in pos_args(args) {
        if let RValue::String(s, _) = &a.value {
            line.push_str(&String::from_utf8_lossy(&s.borrow()));
            continue;
        }
        let text = mrb_funcall(vm, Some(a.clone()), "to_s", &[])?;
        line.push_str(&String::try_from(text.as_ref()).unwrap_or_default());
    }
    print!("{line}");
    Ok(RObject::nil_rc())
}

// Kernel#Integer(value): passthrough numbers, strict decimal strings.
fn cm_kernel_integer(_vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let a = args
        .first()
        .ok_or_else(|| Error::ArgumentError("Integer requires an argument".into()))?;
    match &a.value {
        RValue::Integer(n) => Ok(RObject::integer_rc(*n)),
        RValue::Float(f) => Ok(RObject::integer_rc(*f as i64)),
        #[cfg(feature = "bigint")]
        RValue::BigInt(_) => Ok(a.clone()),
        RValue::String(b, _) => {
            let s = String::from_utf8_lossy(&b.borrow()).trim().to_string();
            s.parse::<i64>()
                .map(RObject::integer_rc)
                .map_err(|_| Error::ArgumentError(format!("invalid value for Integer(): {s}")))
        }
        _ => Err(Error::ArgumentError("invalid value for Integer()".into())),
    }
}

// Kernel#Float(value).
fn cm_kernel_float(_vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let a = args
        .first()
        .ok_or_else(|| Error::ArgumentError("Float requires an argument".into()))?;
    match &a.value {
        RValue::Integer(n) => Ok(Rc::new(RObject::float(*n as f64))),
        RValue::Float(f) => Ok(Rc::new(RObject::float(*f))),
        #[cfg(feature = "bigint")]
        RValue::BigInt(b) => Ok(Rc::new(RObject::float(crate::yamrb::bigint::to_f64(b)))),
        RValue::String(b, _) => {
            let s = String::from_utf8_lossy(&b.borrow()).trim().to_string();
            s.parse::<f64>()
                .map(|f| Rc::new(RObject::float(f)))
                .map_err(|_| Error::ArgumentError(format!("invalid value for Float(): {s}")))
        }
        _ => Err(Error::ArgumentError("invalid value for Float()".into())),
    }
}

// Kernel#String(value): to_s semantics.
fn cm_kernel_string(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let a = args
        .first()
        .cloned()
        .ok_or_else(|| Error::ArgumentError("String requires an argument".into()))?;
    if matches!(a.value, RValue::String(_, _)) {
        return Ok(a);
    }
    let s = mrb_funcall(vm, Some(a), "to_s", &[])?;
    Ok(Rc::new(RObject::string(
        String::try_from(s.as_ref()).unwrap_or_default(),
    )))
}

// Class#< / <= / > / >=: subclass relations over the superclass chain.
fn self_class(vm: &mut VM) -> Result<Rc<RClass>, Error> {
    let this = vm.getself()?;
    match &this.value {
        RValue::Class(c) => Ok(c.clone()),
        _ => Err(Error::RuntimeError("receiver is not a Class".into())),
    }
}

fn arg_class(args: &[Rc<RObject>]) -> Result<Rc<RClass>, Error> {
    match args.first().map(|a| &a.value) {
        Some(RValue::Class(c)) => Ok(c.clone()),
        _ => Err(Error::ArgumentError("expected a Class".into())),
    }
}

fn cmp_class(
    vm: &mut VM,
    args: &[Rc<RObject>],
    strict: bool,
    forward: bool,
) -> Result<Rc<RObject>, Error> {
    let me = self_class(vm)?;
    let other = arg_class(args)?;
    let same = Rc::ptr_eq(&me, &other);
    let hit = if same {
        !strict
    } else if forward {
        inherits_from(&me, &other)
    } else {
        inherits_from(&other, &me)
    };
    Ok(RObject::boolean_rc(hit))
}

fn cm_class_lt(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    cmp_class(vm, args, true, true)
}

fn cm_class_le(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    cmp_class(vm, args, false, true)
}

fn cm_class_gt(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    cmp_class(vm, args, true, false)
}

fn cm_class_ge(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    cmp_class(vm, args, false, false)
}

// Class#<=>: -1 when self inherits other, 1 in the mirror case, 0 on identity.
// Never nil so opcode-level dispatch stays boolean-friendly.
fn cm_class_spaceship(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let me = self_class(vm)?;
    let other = arg_class(args)?;
    let ord = if Rc::ptr_eq(&me, &other) {
        0
    } else if inherits_from(&me, &other) {
        -1
    } else {
        1
    };
    Ok(RObject::integer_rc(ord))
}

// Class#name.
fn cm_class_name(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(Rc::new(RObject::string(self_class(vm)?.full_name())))
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    let object = class_rc(vm, "Object")?;
    native!(
        mrb_define_cmethod,
        vm,
        object,
        "instance_variable_get",
        cm_ivar_get
    );
    native!(
        mrb_define_cmethod,
        vm,
        object,
        "instance_variable_set",
        cm_ivar_set
    );
    native!(
        mrb_define_cmethod,
        vm,
        object,
        "instance_variable_defined?",
        cm_ivar_defined
    );
    native!(
        mrb_define_cmethod,
        vm,
        object,
        "instance_variables",
        cm_instance_variables
    );
    native!(mrb_define_cmethod, vm, object, "tap", cm_tap);
    native!(mrb_define_cmethod, vm, object, "then", cm_then);
    native!(mrb_define_cmethod, vm, object, "yield_self", cm_then);
    native!(mrb_define_cmethod, vm, object, "send", cm_send);
    native!(mrb_define_cmethod, vm, object, "__send__", cm_send);
    native!(mrb_define_cmethod, vm, object, "eql?", cm_eql);
    native!(mrb_define_cmethod, vm, object, "hash", cm_object_hash);
    native!(mrb_define_cmethod, vm, object, "freeze", cm_freeze);
    native!(mrb_define_cmethod, vm, object, "frozen?", cm_frozen);
    native!(mrb_define_cmethod, vm, object, "print", cm_print);
    native!(mrb_define_cmethod, vm, object, "Integer", cm_kernel_integer);
    native!(mrb_define_cmethod, vm, object, "Float", cm_kernel_float);
    native!(mrb_define_cmethod, vm, object, "String", cm_kernel_string);

    let class = class_rc(vm, "Class")?;
    native!(mrb_define_cmethod, vm, class, "<", cm_class_lt);
    native!(mrb_define_cmethod, vm, class, "<=", cm_class_le);
    native!(mrb_define_cmethod, vm, class, ">", cm_class_gt);
    native!(mrb_define_cmethod, vm, class, ">=", cm_class_ge);
    native!(mrb_define_cmethod, vm, class, "name", cm_class_name);
    native!(mrb_define_cmethod, vm, class, "<=>", cm_class_spaceship);
    Ok(())
}
