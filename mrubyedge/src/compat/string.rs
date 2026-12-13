// String methods missing from the mrubyedge prelude.

use std::rc::Rc;

use crate::Error;
use crate::compat::util::class_rc;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall};
use crate::yamrb::value::{RObject, RValue};
use crate::yamrb::vm::VM;

use crate::compat::util::native;

fn self_string(vm: &mut VM) -> Result<String, Error> {
    let this = vm.getself()?;
    match &this.value {
        RValue::String(bytes, _) => Ok(String::from_utf8_lossy(&bytes.borrow()).to_string()),
        _ => Err(Error::RuntimeError("receiver is not a String".into())),
    }
}

fn other_string(arg: Option<&Rc<RObject>>) -> Option<String> {
    match arg.map(|a| &a.value) {
        Some(RValue::String(b, _)) => Some(String::from_utf8_lossy(&b.borrow()).to_string()),
        _ => None,
    }
}

// String#reverse: character-reversed copy (UTF-8 safe).
fn cm_string_reverse(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = self_string(vm)?;
    Ok(Rc::new(RObject::string(
        s.chars().rev().collect::<String>(),
    )))
}

// String#capitalize: first character upcased, the rest downcased.
fn cm_string_capitalize(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = self_string(vm)?;
    let mut chars = s.chars();
    let out = match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars.flat_map(|c| c.to_lowercase()))
            .collect::<String>(),
        None => s,
    };
    Ok(Rc::new(RObject::string(out)))
}

// String#swapcase.
fn cm_string_swapcase(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = self_string(vm)?;
    Ok(Rc::new(RObject::string(
        s.chars()
            .flat_map(|c| {
                if c.is_lowercase() {
                    c.to_uppercase().collect::<Vec<_>>()
                } else {
                    c.to_lowercase().collect::<Vec<_>>()
                }
            })
            .collect::<String>(),
    )))
}

// String#chop: drops the final character (or a trailing "\r\n" as one).
fn cm_string_chop(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = self_string(vm)?;
    let trimmed = s
        .strip_suffix("\r\n")
        .map(str::to_string)
        .unwrap_or_else(|| {
            s.chars()
                .take(s.chars().count().saturating_sub(1))
                .collect()
        });
    Ok(Rc::new(RObject::string(trimmed)))
}

// String#casecmp(other): -1/0/1 ignoring case; nil when other is no String.
fn cm_string_casecmp(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = self_string(vm)?;
    let Some(other) = other_string(args.first()) else {
        return Ok(RObject::nil_rc());
    };
    let ord = s.to_lowercase().cmp(&other.to_lowercase()) as i64;
    Ok(RObject::integer_rc(ord))
}

// String#casecmp?(other).
fn cm_string_casecmp_p(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let eq = cm_string_casecmp(vm, args)?;
    Ok(match &eq.value {
        RValue::Integer(0) => RObject::boolean_rc(true),
        RValue::Nil => RObject::nil_rc(),
        _ => RObject::boolean_rc(false),
    })
}

// String#succ: alphanumeric increment with carry ("az" -> "ba", "z9" -> "aa0").
fn cm_string_succ(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let mut chars: Vec<char> = self_string(vm)?.chars().collect();
    if chars.is_empty() {
        return Ok(Rc::new(RObject::string(String::new())));
    }
    let mut i = chars.len();
    loop {
        if i == 0 {
            // Carry past the head: grow following the first character's class.
            let seed = chars[0];
            let grown = if seed.is_ascii_lowercase() {
                'a'
            } else if seed.is_ascii_uppercase() {
                'A'
            } else if seed.is_ascii_digit() {
                // "9".succ == "10": digits grow with a leading 1.
                '1'
            } else {
                break;
            };
            chars.insert(0, grown);
            break;
        }
        i -= 1;
        let c = chars[i];
        match c {
            'z' => chars[i] = 'a',
            'Z' => chars[i] = 'A',
            '9' => chars[i] = '0',
            _ => {
                if c.is_ascii_alphanumeric() {
                    chars[i] = ((c as u8) + 1) as char;
                }
                break;
            }
        }
    }
    Ok(Rc::new(RObject::string(chars.into_iter().collect())))
}

pub(crate) fn register(vm: &mut VM) -> Result<(), Error> {
    let string = class_rc(vm, "String")?;
    native!(mrb_define_cmethod, vm, string, "reverse", cm_string_reverse);
    native!(
        mrb_define_cmethod,
        vm,
        string,
        "capitalize",
        cm_string_capitalize
    );
    native!(
        mrb_define_cmethod,
        vm,
        string,
        "swapcase",
        cm_string_swapcase
    );
    native!(mrb_define_cmethod, vm, string, "chop", cm_string_chop);
    native!(mrb_define_cmethod, vm, string, "casecmp", cm_string_casecmp);
    native!(
        mrb_define_cmethod,
        vm,
        string,
        "casecmp?",
        cm_string_casecmp_p
    );
    native!(mrb_define_cmethod, vm, string, "succ", cm_string_succ);
    Ok(())
}
