// Symbol methods missing from the mrubyedge prelude, built by round-tripping
// through String.

use std::rc::Rc;

use crate::Error;
use crate::compat::util::class_rc;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall};
use crate::yamrb::prelude::module::mrb_include_module;
use crate::yamrb::value::{RObject, RValue};
use crate::yamrb::vm::VM;

use super::pos_args;

type CMethod = fn(&mut VM, &[Rc<RObject>]) -> Result<Rc<RObject>, Error>;

fn sym_string(vm: &mut VM) -> Result<String, Error> {
    let this = vm.getself()?;
    let s = mrb_funcall(vm, Some(this), "to_s", &[])?;
    String::try_from(s.as_ref()).map_err(|_| Error::RuntimeError("Symbol#to_s failed".into()))
}

fn symbol_arg(args: &[Rc<RObject>]) -> Option<String> {
    match args.first().map(|a| &a.value) {
        Some(RValue::Symbol(s)) => Some(s.name.to_string()),
        _ => None,
    }
}

fn map_to_symbol(vm: &mut VM, method: &str, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = sym_string(vm)?;
    let text = Rc::new(RObject::string(s));
    let out = mrb_funcall(vm, Some(text), method, pos_args(args))?;
    mrb_funcall(vm, Some(out), "to_sym", &[])
}

fn cm_symbol_length(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(RObject::integer_rc(sym_string(vm)?.chars().count() as i64))
}

fn cm_symbol_upcase(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    map_to_symbol(vm, "upcase", args)
}

fn cm_symbol_downcase(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    map_to_symbol(vm, "downcase", args)
}

fn cm_symbol_capitalize(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    map_to_symbol(vm, "capitalize", args)
}

fn cm_symbol_swapcase(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    map_to_symbol(vm, "swapcase", args)
}

fn cm_symbol_succ(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    map_to_symbol(vm, "succ", args)
}

fn cm_symbol_empty(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    Ok(RObject::boolean_rc(sym_string(vm)?.is_empty()))
}

// Symbol#[](idx_or_range): slices return Strings like CRuby.
fn cm_symbol_aref(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = sym_string(vm)?;
    let text = Rc::new(RObject::string(s));
    mrb_funcall(vm, Some(text), "[]", pos_args(args))
}

// Symbol#<=>: nil unless the other side is a Symbol.
fn cm_symbol_spaceship(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let Some(b) = symbol_arg(args) else {
        return Ok(RObject::nil_rc());
    };
    let a = sym_string(vm)?;
    Ok(RObject::integer_rc(a.cmp(&b) as i64))
}

// Symbol#casecmp(other): nil unless the other side is a Symbol.
fn cm_symbol_casecmp(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let Some(b) = symbol_arg(args) else {
        return Ok(RObject::nil_rc());
    };
    let a = sym_string(vm)?;
    Ok(RObject::integer_rc(
        a.to_lowercase().cmp(&b.to_lowercase()) as i64
    ))
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    let symbol = class_rc(vm, "Symbol")?;

    // Comparable gives between?/clamp to symbols.
    if let Some(comparable) = vm.get_const_by_name("Comparable")
        && let RValue::Module(m) = &comparable.value
    {
        mrb_include_module(&symbol, m.clone())?;
    }

    let defs: &[(&str, CMethod)] = &[
        ("length", cm_symbol_length),
        ("size", cm_symbol_length),
        ("upcase", cm_symbol_upcase),
        ("downcase", cm_symbol_downcase),
        ("capitalize", cm_symbol_capitalize),
        ("swapcase", cm_symbol_swapcase),
        ("succ", cm_symbol_succ),
        ("empty?", cm_symbol_empty),
        ("[]", cm_symbol_aref),
        ("<=>", cm_symbol_spaceship),
        ("casecmp", cm_symbol_casecmp),
    ];
    for (name, func) in defs {
        let method = *func;
        crate::compat::util::native!(mrb_define_cmethod, vm, symbol, name, method);
    }
    Ok(())
}
