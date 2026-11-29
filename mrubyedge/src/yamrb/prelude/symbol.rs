use crate::yamrb::helpers::mrb_funcall_with_block;
use crate::yamrb::helpers::mrb_native_proc;
use std::rc::Rc;

use crate::Error;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall};

use crate::yamrb::{
    value::{RFn, RObject, RProc},
    vm::VM,
};

pub(crate) fn initialize_symbol(vm: &mut VM) {
    let symbol_class = vm.define_standard_class("Symbol");
    mrb_define_cmethod(vm, symbol_class.clone(), "to_s", Box::new(mrb_symbol_to_s));
    mrb_define_cmethod(
        vm,
        symbol_class.clone(),
        "inspect",
        Box::new(mrb_symbol_inspect),
    );
    mrb_define_cmethod(
        vm,
        symbol_class.clone(),
        "to_proc",
        Box::new(mrb_symbol_to_proc),
    );
    mrb_define_cmethod(
        vm,
        symbol_class.clone(),
        "to_sym",
        Box::new(super::object::mrb_self),
    );
    mrb_define_cmethod(
        vm,
        symbol_class.clone(),
        "name",
        Box::new(|vm, args| {
            let name = mrb_symbol_to_s(vm, args)?;
            name.freeze();
            Ok(name)
        }),
    );
    for name in ["==", "eql?", "==="] {
        mrb_define_cmethod(
            vm,
            symbol_class.clone(),
            name,
            Box::new(|vm, args| {
                Ok(RObject::boolean_rc(
                    vm.getself()?.same_identity(super::numeric::arg(args)?),
                ))
            }),
        );
    }
}

fn mrb_symbol_inspect(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let operators = [
        "+", "-", "*", "**", "/", "%", "<<", ">>", "<", ">", "<=", ">=", "<=>", "==", "===", "!=",
        "=~", "!~", "!", "~", "&", "|", "^", "+@", "-@", "[]", "[]=", "`",
    ];
    let name = this
        .strip_prefix("@@")
        .or_else(|| this.strip_prefix(['@', '$']))
        .unwrap_or(&this);
    let stem = if let Some(s) = name.strip_suffix(['?', '!', '=']) {
        s
    } else {
        name
    };
    let mut chars = stem.chars();
    let ident = chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric());
    let spelling = if ident || operators.contains(&this.as_str()) {
        this
    } else {
        super::string::inspect_bytes(this.as_bytes(), true)
    };
    Ok(RObject::string(format!(":{spelling}")).to_refcount_assigned())
}

fn mrb_symbol_to_s(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let symbol: String = vm.getself()?.as_ref().try_into()?;
    Ok(Rc::new(RObject::string(symbol)))
}

fn mrb_symbol_to_proc(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let method_name: String = vm.getself()?.as_ref().try_into()?;
    let rfn: RFn = Box::new(move |vm: &mut VM, args: &[Rc<RObject>]| {
        let recv = args
            .first()
            .cloned()
            .ok_or_else(|| Error::ArgumentError("no receiver given".to_string()))?;
        let method_args = if args.len() > 1 { &args[1..] } else { &[] };
        mrb_funcall(vm, Some(recv), &method_name, method_args)
    });
    vm.push_fnblock(Rc::new(rfn))?;
    let block = RProc {
        is_fnblock: true,
        block_self: vm.getself().ok(),
        ..RProc::default()
    };
    Ok(RObject::proc(block).to_refcount_assigned())
}
