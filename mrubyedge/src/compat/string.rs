// String methods missing from the mrubyedge prelude.

use std::rc::Rc;

use crate::Error;
use crate::compat::util::class_rc;
use crate::yamrb::helpers::{mrb_define_cmethod, mrb_funcall};
use crate::yamrb::value::{RObject, RValue};
use crate::yamrb::vm::VM;

use crate::compat::util::{arg_string, native};

use super::{BlockResult, block_of, call_block_catch_break, pos_args};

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

fn to_display(vm: &mut VM, arg: &Rc<RObject>) -> Result<String, Error> {
    if let RValue::String(b, _) = &arg.value {
        return Ok(String::from_utf8_lossy(&b.borrow()).to_string());
    }
    let s = mrb_funcall(vm, Some(arg.clone()), "to_s", &[])?;
    Ok(String::try_from(s.as_ref()).unwrap_or_default())
}

/// Expands a character-set spec supporting `a-z` style ranges.
fn expand_set(spec: &str) -> Vec<u8> {
    let b = spec.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        if i + 2 < b.len() && b[i + 1] == b'-' {
            let (lo, hi) = if b[i] <= b[i + 2] {
                (b[i], b[i + 2])
            } else {
                (b[i + 2], b[i])
            };
            let mut c = lo;
            loop {
                out.push(c);
                if c == hi {
                    break;
                }
                c += 1;
            }
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

fn self_bytes(vm: &mut VM) -> Result<Vec<u8>, Error> {
    let this = vm.getself()?;
    match &this.value {
        RValue::String(bytes, _) => Ok(bytes.borrow().clone()),
        _ => Err(Error::RuntimeError("receiver is not a String".into())),
    }
}

fn string_out(bytes: Vec<u8>) -> Rc<RObject> {
    Rc::new(RObject::string_from_vec(bytes))
}

// Shared engine of sub/gsub over literal string patterns. Replacement comes
// from the second argument or from a block receiving the matched text.
fn replace_occurrences(
    vm: &mut VM,
    haystack: &str,
    args: &[Rc<RObject>],
    all: bool,
) -> Result<Rc<RObject>, Error> {
    let positional = pos_args(args);
    let pattern = arg_string(positional, 0)?;
    if pattern.is_empty() {
        return Err(Error::ArgumentError(
            "empty pattern is not supported".into(),
        ));
    }
    let block = block_of(args);
    let literal = if block.is_none() {
        Some(arg_string(positional, 1)?)
    } else {
        None
    };
    let mut out = String::new();
    let mut cursor = 0usize;
    while let Some(rel) = haystack[cursor..].find(&pattern) {
        let at = cursor + rel;
        out.push_str(&haystack[cursor..at]);
        let matched = &haystack[at..at + pattern.len()];
        let rep = match &block {
            Some(b) => {
                let m = Rc::new(RObject::string(matched.to_string()));
                match call_block_catch_break(vm, b, std::slice::from_ref(&m))? {
                    BlockResult::Broke(v) => return Ok(v),
                    BlockResult::Value(v) => to_display(vm, &v)?,
                }
            }
            None => literal.clone().unwrap_or_default(),
        };
        out.push_str(&rep);
        cursor = at + pattern.len();
        if !all {
            break;
        }
    }
    out.push_str(&haystack[cursor..]);
    Ok(Rc::new(RObject::string(out)))
}

// String#gsub(pattern, replacement | block): replaces every occurrence of the
// literal pattern.
fn cm_string_gsub(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = self_string(vm)?;
    replace_occurrences(vm, &s, args, true)
}

// String#sub(pattern, replacement | block): replaces the first occurrence of
// the literal pattern.
fn cm_string_sub(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = self_string(vm)?;
    replace_occurrences(vm, &s, args, false)
}

// String#tr(from, to): transliterates set members; missing targets keep the
// last available one; an empty `to` deletes the matched characters.
fn cm_string_tr(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let src = self_bytes(vm)?;
    let from = expand_set(&arg_string(args, 0)?);
    let to = expand_set(&arg_string(args, 1)?);
    let result: Vec<u8> = match to.len() {
        0 => src.into_iter().filter(|c| !from.contains(c)).collect(),
        _ => src
            .into_iter()
            .map(|c| match from.iter().position(|f| *f == c) {
                Some(i) => to[i.min(to.len() - 1)],
                None => c,
            })
            .collect(),
    };
    Ok(string_out(result))
}

// String#delete(set): removes every member of the set.
fn cm_string_delete(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let src = self_bytes(vm)?;
    let set = expand_set(&arg_string(args, 0)?);
    Ok(string_out(
        src.into_iter().filter(|c| !set.contains(c)).collect(),
    ))
}

// String#squeeze(set = nil): collapses runs of repeated characters,
// optionally restricted to a set.
fn cm_string_squeeze(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let src = self_bytes(vm)?;
    let set = match args.first() {
        Some(a) => Some(expand_set(&arg_string(std::slice::from_ref(a), 0)?)),
        None => None,
    };
    let mut out: Vec<u8> = Vec::with_capacity(src.len());
    for c in src {
        if out.last() == Some(&c) && set.as_ref().is_none_or(|s| s.contains(&c)) {
            continue;
        }
        out.push(c);
    }
    Ok(string_out(out))
}

// String#count(set): how many characters belong to the set.
fn cm_string_count(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let src = self_bytes(vm)?;
    let set = expand_set(&arg_string(args, 0)?);
    Ok(RObject::integer_rc(
        src.into_iter().filter(|c| set.contains(c)).count() as i64,
    ))
}

// String#partition(sep): [before, sep, after].
fn cm_string_partition(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let s = self_string(vm)?;
    let sep = arg_string(args, 0)?;
    let (a, b, c) = match s.find(&sep) {
        Some(i) => (
            s[..i].to_string(),
            sep.clone(),
            s[i + sep.len()..].to_string(),
        ),
        None => (s.clone(), String::new(), String::new()),
    };
    Ok(RObject::array(vec![
        Rc::new(RObject::string(a)),
        Rc::new(RObject::string(b)),
        Rc::new(RObject::string(c)),
    ])
    .to_refcount_assigned())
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
    native!(mrb_define_cmethod, vm, string, "gsub", cm_string_gsub);
    native!(mrb_define_cmethod, vm, string, "sub", cm_string_sub);
    native!(mrb_define_cmethod, vm, string, "tr", cm_string_tr);
    native!(mrb_define_cmethod, vm, string, "delete", cm_string_delete);
    native!(mrb_define_cmethod, vm, string, "squeeze", cm_string_squeeze);
    native!(mrb_define_cmethod, vm, string, "count", cm_string_count);
    native!(
        mrb_define_cmethod,
        vm,
        string,
        "partition",
        cm_string_partition
    );
    Ok(())
}
