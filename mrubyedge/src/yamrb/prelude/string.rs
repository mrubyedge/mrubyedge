use super::module::arity;
use super::numeric::arg;
use super::numeric::as_integer;
use crate::yamrb::helpers::mrb_call_block;
use crate::yamrb::helpers::mrb_call_block_breakable;
use std::ops::Range;
use std::rc::Rc;

use crate::{
    Error,
    yamrb::{
        helpers::{mrb_define_class_cmethod, mrb_define_cmethod},
        prelude::object,
        value::{RObject, RSym, RValue},
        vm::VM,
    },
};

use super::array::mrb_array_push;

// Initializes String class and its methods.
type Value = Rc<RObject>;
type ResultValue = Result<Value, Error>;
type StringMethod = fn(&mut VM, &[Value]) -> ResultValue;

pub(crate) fn initialize_string(vm: &mut VM) {
    let string_class = vm.define_standard_class("String");

    mrb_define_cmethod(vm, string_class.clone(), "[]", Box::new(mrb_string_slice));
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "chomp",
        Box::new(mrb_string_chomp),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "chomp!",
        Box::new(mrb_string_chomp_self),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "getbyte",
        Box::new(mrb_string_getbyte),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "setbyte",
        Box::new(mrb_string_setbyte),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "index",
        Box::new(mrb_string_index),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "slice",
        Box::new(mrb_string_slice),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "slice!",
        Box::new(mrb_string_slice_self),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "split",
        Box::new(mrb_string_split),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "lstrip",
        Box::new(mrb_string_lstrip),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "lstrip!",
        Box::new(mrb_string_lstrip_self),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "rstrip",
        Box::new(mrb_string_rstrip),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "rstrip!",
        Box::new(mrb_string_rstrip_self),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "strip",
        Box::new(mrb_string_strip),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "strip!",
        Box::new(mrb_string_strip_self),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "to_sym",
        Box::new(mrb_string_to_sym),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "intern",
        Box::new(mrb_string_to_sym),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "start_with?",
        Box::new(mrb_string_start_with),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "end_with?",
        Box::new(mrb_string_end_with),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "include?",
        Box::new(mrb_string_include),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "upcase",
        Box::new(mrb_string_upcase),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "upcase!",
        Box::new(mrb_string_upcase_self),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "downcase",
        Box::new(mrb_string_downcase),
    );
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "downcase!",
        Box::new(mrb_string_downcase_self),
    );
    mrb_define_cmethod(vm, string_class.clone(), "to_i", Box::new(mrb_string_to_i));
    mrb_define_cmethod(vm, string_class.clone(), "to_f", Box::new(mrb_string_to_f));
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "unpack",
        Box::new(mrb_string_unpack),
    );
    mrb_define_cmethod(vm, string_class.clone(), "size", Box::new(mrb_string_size));
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "inspect",
        Box::new(mrb_string_inspect),
    );
    super::module::mrb_include_module(&string_class, vm.get_module_by_name("Comparable")).unwrap();
    mrb_define_cmethod(
        vm,
        vm.object_class.clone(),
        "__ENCODING__",
        Box::new(|_, _| Ok(text("UTF-8"))),
    );
    mrb_define_cmethod(vm, string_class.clone(), "initialize", Box::new(initialize));
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "initialize_copy",
        Box::new(replace),
    );
    mrb_define_cmethod(vm, string_class.clone(), "replace", Box::new(replace));
    mrb_define_cmethod(vm, string_class.clone(), "<=>", Box::new(compare));
    mrb_define_cmethod(vm, string_class.clone(), "==", Box::new(equal));
    mrb_define_cmethod(vm, string_class.clone(), "eql?", Box::new(equal));
    mrb_define_cmethod(vm, string_class.clone(), "hash", Box::new(hash));
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "to_s",
        Box::new(super::object::mrb_self),
    );
    mrb_define_cmethod(vm, string_class.clone(), "b", Box::new(binary));
    mrb_define_cmethod(vm, string_class.clone(), "+", Box::new(add));
    mrb_define_cmethod(vm, string_class.clone(), "*", Box::new(multiply));
    mrb_define_cmethod(vm, string_class.clone(), "<<", Box::new(append));
    mrb_define_cmethod(vm, string_class.clone(), "clear", Box::new(clear));
    mrb_define_cmethod(vm, string_class.clone(), "empty?", Box::new(empty));
    mrb_define_cmethod(
        vm,
        string_class.clone(),
        "length",
        Box::new(mrb_string_size),
    );
    mrb_define_cmethod(vm, string_class.clone(), "bytesize", Box::new(bytesize));
    mrb_define_cmethod(vm, string_class.clone(), "bytes", Box::new(bytes));
    mrb_define_cmethod(vm, string_class.clone(), "chars", Box::new(chars));
    mrb_define_cmethod(vm, string_class.clone(), "ord", Box::new(ord));
}

pub fn mrb_string_inspect(vm: &mut VM, _: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    Ok(text(&inspect_bytes(&data(&this)?, this.string_is_utf8()?)))
}

pub fn mrb_string_new(_vm: &mut VM, args: &[Value]) -> ResultValue {
    match args {
        [] => Ok(text("")),
        [s] => Ok(string(data(s)?, s.string_is_utf8()?)),
        _ => Err(Error::ArgumentError("expected 0..1 arguments".into())),
    }
}

fn bytes_of<const N: usize>(value: &[u8], cursor: usize) -> Result<[u8; N], Error> {
    if value.len() < cursor + N {
        return Err(Error::RuntimeError("Not enough bytes".to_string()));
    }
    value[cursor..cursor + N]
        .try_into()
        .map_err(|_| Error::RuntimeError(format!("Bit size mismatch: {}", N)))
}

// Represents Ruby's String#unpack method.
// We just support Ruby#pack's format of:
//   - Q: 64-bit unsigned (unsigned long long)
//   - q: 64-bit signed (signed long long)
//   - L: 32-bit unsigned (unsigned long)
//   - l: 32-bit signed (signed long)
//   - I: 32-bit unsigned (unsigned int)
//   - i: 32-bit signed (signed int)
//   - S: 16-bit unsigned (unsigned short)
//   - s: 16-bit signed (signed short)
//   - C: 8-bit unsigned (unsigned char)
//   - c: 8-bit signed (signed char)
// for now.
fn mrb_string_unpack(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let value: Vec<u8> = this.as_ref().try_into()?;
    let format: Vec<u8> = args[0].as_ref().try_into()?;
    let mut cursor: usize = 0;
    let result = Rc::new(RObject::array(Vec::new()));

    for c in format.iter() {
        let value = match c {
            b'Q' => {
                let value = u64::from_le_bytes(bytes_of::<8>(&value, cursor)?);
                cursor += 8;
                value as i64
            }
            b'q' => {
                let value = i64::from_le_bytes(bytes_of::<8>(&value, cursor)?);
                cursor += 8;
                value as i64
            }
            b'L' | b'I' => {
                let value = u32::from_le_bytes(bytes_of::<4>(&value, cursor)?);
                cursor += 4;
                value as i64
            }
            b'l' | b'i' => {
                let value = i32::from_le_bytes(bytes_of::<4>(&value, cursor)?);
                cursor += 4;
                value as i64
            }
            b'S' => {
                let value = u16::from_le_bytes(bytes_of::<2>(&value, cursor)?);
                cursor += 2;
                value as i64
            }
            b's' => {
                let value = i16::from_le_bytes(bytes_of::<2>(&value, cursor)?);
                cursor += 2;
                value as i64
            }
            b'C' => {
                let value = u8::from_le_bytes(bytes_of::<1>(&value, cursor)?);
                cursor += 1;
                value as i64
            }
            b'c' => {
                let value = i8::from_le_bytes(bytes_of::<1>(&value, cursor)?);
                cursor += 1;
                value as i64
            }
            b' ' => {
                // ignore space
                continue;
            }
            _ => {
                return Err(Error::RuntimeError("Unsupported format".to_string()));
            }
        };
        mrb_array_push(result.clone(), &[RObject::integer_rc(value as i64)])?;
    }

    Ok(result)
}

#[test]
fn test_mrb_string_unpack() {
    use crate::yamrb::*;

    let mut vm = VM::empty();
    prelude::prelude(&mut vm);

    let data = Rc::new(RObject::string_from_vec(vec![
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x04, 0x04, 0x03, 0x03, 0x02, 0x02, 0x00, 0x00,
    ]));
    let format = Rc::new(RObject::string("c s l q".to_string()));
    let arg = vec![format];

    let ret = helpers::mrb_funcall(&mut vm, Some(data), "unpack", &arg).expect("unpack failed");

    let answers = [
        0x01,
        0x02 | 0x03 << 8,
        0x04 | 0x05 << 8 | 0x06 << 16 | 0x07 << 24,
        (0x04 | 0x04 << 8 | 0x03 << 16 | 0x03 << 24 | 0x02 << 32 | 0x02 << 40),
    ];

    for (i, expected) in answers.iter().enumerate() {
        let args = vec![Rc::new(RObject::integer(i as i64))];
        let value =
            prelude::array::mrb_array_get_index(ret.clone(), &args).expect("getting index failed");
        let value: i64 = value.as_ref().try_into().expect("value is not integer");
        assert_eq!(value, *expected);
    }
}

fn mrb_string_size(vm: &mut VM, _: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let RValue::String(s, utf8) = &this.value else {
        return Err(Error::TypeMismatch);
    };
    let bytes = s.borrow();
    if !utf8.get() || bytes.is_ascii() {
        return Ok(RObject::integer_rc(bytes.len() as i64));
    }
    let mut n = 0;
    let mut i = 0;
    while i < bytes.len() {
        i += width(&bytes[i..], utf8.get());
        n += 1;
    }
    Ok(RObject::integer_rc(n))
}

fn mrb_string_slice(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let chars: Vec<char> = this.chars().collect();

    if args.is_empty() {
        return Err(Error::ArgumentError(
            "wrong number of arguments".to_string(),
        ));
    }

    let index: i64 = args[0].as_ref().try_into()?;
    let len = chars.len() as i64;
    let idx = if index < 0 { len + index } else { index };

    if idx < 0 || idx >= len {
        return Ok(RObject::nil_rc());
    }

    if args.len() == 1 {
        Ok(Rc::new(RObject::string(chars[idx as usize].to_string())))
    } else {
        let length: i64 = args[1].as_ref().try_into()?;
        if length < 0 {
            return Ok(RObject::nil_rc());
        }
        let end = (idx + length).min(len);
        let result: String = chars[idx as usize..end as usize].iter().collect();
        Ok(Rc::new(RObject::string(result)))
    }
}

fn mrb_string_slice_self(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let s: String = this.as_ref().try_into()?;
    let chars: Vec<char> = s.chars().collect();

    if args.is_empty() {
        return Err(Error::ArgumentError(
            "wrong number of arguments".to_string(),
        ));
    }

    let index: i64 = args[0].as_ref().try_into()?;
    let len = chars.len() as i64;
    let idx = if index < 0 { len + index } else { index };

    if idx < 0 || idx >= len {
        return Ok(RObject::nil_rc());
    }

    let (removed, remaining) = if args.len() == 1 {
        let removed = chars[idx as usize].to_string();
        let mut remaining_chars = chars.clone();
        remaining_chars.remove(idx as usize);
        let remaining: String = remaining_chars.iter().collect();
        (removed, remaining)
    } else {
        let length: i64 = args[1].as_ref().try_into()?;
        if length < 0 {
            return Ok(RObject::nil_rc());
        }
        let end = (idx + length).min(len);
        let removed: String = chars[idx as usize..end as usize].iter().collect();
        let mut remaining_chars = chars.clone();
        remaining_chars.drain(idx as usize..end as usize);
        let remaining: String = remaining_chars.iter().collect();
        (removed, remaining)
    };

    *this.string_borrow_mut()? = remaining.as_bytes().to_vec();
    Ok(Rc::new(RObject::string(removed)))
}

// Returns self with UTF-8 flag set to false (binary encoding).
fn mrb_string_chomp(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let result = this
        .strip_suffix("\r\n")
        .or_else(|| this.strip_suffix('\n'))
        .or_else(|| this.strip_suffix('\r'))
        .unwrap_or(&this);
    Ok(Rc::new(RObject::string(result.to_string())))
}

fn mrb_string_chomp_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let s: String = this.as_ref().try_into()?;
    let result = s
        .strip_suffix("\r\n")
        .or_else(|| s.strip_suffix('\n'))
        .or_else(|| s.strip_suffix('\r'))
        .unwrap_or(&s);

    if result.len() != s.len() {
        *this.string_borrow_mut()? = result.as_bytes().to_vec();
        Ok(this)
    } else {
        Ok(RObject::nil_rc())
    }
}

fn mrb_string_getbyte(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: Vec<u8> = vm.getself()?.as_ref().try_into()?;
    let index: i64 = args[0].as_ref().try_into()?;
    let len = this.len() as i64;
    let idx = if index < 0 { len + index } else { index };

    if idx < 0 || idx >= len {
        return Ok(RObject::nil_rc());
    }
    Ok(RObject::integer_rc(this[idx as usize] as i64))
}

fn mrb_string_setbyte(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let mut bytes: Vec<u8> = this.as_ref().try_into()?;
    let index: i64 = args[0].as_ref().try_into()?;
    let value: i64 = args[1].as_ref().try_into()?;

    let len = bytes.len() as i64;
    let idx = if index < 0 { len + index } else { index };

    if idx < 0 || idx >= len {
        return Err(Error::ArgumentError(format!(
            "index {} out of string",
            index
        )));
    }

    if !(0..=255).contains(&value) {
        return Err(Error::ArgumentError(format!("{} out of char range", value)));
    }

    bytes[idx as usize] = value as u8;
    *this.string_borrow_mut()? = bytes;

    Ok(RObject::integer_rc(value))
}

fn mrb_string_index(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let search: String = args[0].as_ref().try_into()?;

    match this.find(&search) {
        Some(pos) => Ok(RObject::integer_rc(pos as i64)),
        None => Ok(RObject::nil_rc()),
    }
}

fn mrb_string_split(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;

    let result = if args.is_empty() {
        // Split by whitespace
        this.split_whitespace()
            .map(|s| Rc::new(RObject::string(s.to_string())))
            .collect()
    } else {
        let separator: String = args[0].as_ref().try_into()?;
        this.split(&separator)
            .map(|s| Rc::new(RObject::string(s.to_string())))
            .collect()
    };

    Ok(Rc::new(RObject::array(result)))
}

fn mrb_string_lstrip(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    Ok(Rc::new(RObject::string(this.trim_start().to_string())))
}

fn mrb_string_lstrip_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let s: String = this.as_ref().try_into()?;
    let result = s.trim_start();

    if result.len() != s.len() {
        *this.string_borrow_mut()? = result.as_bytes().to_vec();
        Ok(this)
    } else {
        Ok(RObject::nil_rc())
    }
}

fn mrb_string_rstrip(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    Ok(Rc::new(RObject::string(this.trim_end().to_string())))
}

fn mrb_string_rstrip_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let s: String = this.as_ref().try_into()?;
    let result = s.trim_end();

    if result.len() != s.len() {
        *this.string_borrow_mut()? = result.as_bytes().to_vec();
        Ok(this)
    } else {
        Ok(RObject::nil_rc())
    }
}

fn mrb_string_strip(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    Ok(Rc::new(RObject::string(this.trim().to_string())))
}

fn mrb_string_strip_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let s: String = this.as_ref().try_into()?;
    let result = s.trim();

    if result.len() != s.len() {
        *this.string_borrow_mut()? = result.as_bytes().to_vec();
        Ok(this)
    } else {
        Ok(RObject::nil_rc())
    }
}

fn mrb_string_to_sym(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    Ok(Rc::new(RObject::symbol(RSym::new(this))))
}

fn mrb_string_start_with(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let prefix: String = args[0].as_ref().try_into()?;
    Ok(RObject::boolean_rc(this.starts_with(&prefix)))
}

fn mrb_string_end_with(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let suffix: String = args[0].as_ref().try_into()?;
    Ok(RObject::boolean_rc(this.ends_with(&suffix)))
}

fn mrb_string_include(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let search: String = args[0].as_ref().try_into()?;
    Ok(RObject::boolean_rc(this.contains(&search)))
}

/// Returns an array of characters.
/// If UTF-8 flag is true, splits by runes (UTF-8 characters).
/// If UTF-8 flag is false, splits by bytes.
fn mrb_string_upcase(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    Ok(Rc::new(RObject::string(this.to_uppercase())))
}

fn mrb_string_upcase_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let s: String = this.as_ref().try_into()?;
    let result = s.to_uppercase();

    if result != s {
        *this.string_borrow_mut()? = result.as_bytes().to_vec();
        Ok(this)
    } else {
        Ok(RObject::nil_rc())
    }
}

fn mrb_string_downcase(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    Ok(Rc::new(RObject::string(this.to_lowercase())))
}

fn mrb_string_downcase_self(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this = vm.getself()?;
    let s: String = this.as_ref().try_into()?;
    let result = s.to_lowercase();

    if result != s {
        *this.string_borrow_mut()? = result.as_bytes().to_vec();
        Ok(this)
    } else {
        Ok(RObject::nil_rc())
    }
}

fn mrb_string_to_i(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let trimmed = this.trim();
    let result = trimmed.parse::<i64>().unwrap_or(0);
    Ok(RObject::integer_rc(result))
}

fn mrb_string_to_f(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    let trimmed = this.trim();
    let result = trimmed.parse::<f64>().unwrap_or(0.0);
    Ok(Rc::new(RObject::float(result)))
}

#[test]
fn test_mrb_string_size() {
    use crate::yamrb::*;

    let mut vm = VM::empty();

    let data = Rc::new(RObject::string("".into()));
    let ret = helpers::mrb_funcall(&mut vm, Some(data), "size", &[]).expect("size failed");
    let ret: i64 = ret.as_ref().try_into().expect("size is not integer");
    assert_eq!(ret, 0);

    let data = Rc::new(RObject::string("Hello, World".into()));
    let ret = helpers::mrb_funcall(&mut vm, Some(data), "length", &[]).expect("size failed");
    let ret: i64 = ret.as_ref().try_into().expect("size is not integer");
    assert_eq!(ret, 12);
}

fn text(s: &str) -> Value {
    RObject::string(s.to_owned()).to_refcount_assigned()
}

fn string(data: Vec<u8>, utf8: bool) -> Value {
    RObject::string_from_bytes(data, utf8).to_refcount_assigned()
}

fn data(s: &RObject) -> Result<Vec<u8>, Error> {
    s.try_into()
}

fn borrowed_bytes(value: &RObject) -> Result<std::cell::Ref<'_, Vec<u8>>, Error> {
    match &value.value {
        RValue::String(bytes, _) => Ok(bytes.borrow()),
        _ => Err(Error::TypeMismatch),
    }
}

fn width(s: &[u8], utf8: bool) -> usize {
    if !utf8 {
        return 1;
    }
    let len = match s[0] {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return 1,
    };
    if s.get(..len)
        .is_some_and(|seq| std::str::from_utf8(seq).is_ok())
    {
        len
    } else {
        1
    }
}

fn boundaries(s: &[u8], utf8: bool) -> Vec<usize> {
    let mut cursor = 0;
    let mut result = vec![0];
    while cursor < s.len() {
        cursor += width(&s[cursor..], utf8);
        result.push(cursor);
    }
    result
}

fn replace(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let source = arg(args)?;
    let bytes = data(source)?;
    *this.string_borrow_mut()? = bytes;
    if let RValue::String(_, flag) = &this.value {
        flag.set(source.string_is_utf8()?);
    }
    Ok(this)
}

fn initialize(vm: &mut VM, args: &[Value]) -> ResultValue {
    let args = vm.native_args(args);
    if args.is_empty() {
        return vm.getself();
    }
    replace(vm, args)
}

fn compare(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let other = arg(args)?;
    match (&this.value, &other.value) {
        (RValue::String(a, _), RValue::String(b, _)) => {
            Ok(RObject::integer_rc(a.borrow().cmp(&b.borrow()) as i64))
        }
        _ => Ok(RObject::nil_rc()),
    }
}

fn equal(vm: &mut VM, args: &[Value]) -> ResultValue {
    Ok(RObject::boolean_rc(matches!(
        compare(vm, args)?.value,
        RValue::Integer(0)
    )))
}

fn hash(vm: &mut VM, _: &[Value]) -> ResultValue {
    use std::hash::Hasher;
    let mut hash = fnv::FnvHasher::default();
    let this = vm.getself()?;
    hash.write(&borrowed_bytes(&this)?);
    Ok(RObject::integer_rc(hash.finish() as i64))
}

pub(crate) fn inspect_bytes(bytes: &[u8], utf8: bool) -> String {
    use std::fmt::Write;
    let mut result = String::from("\"");
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        let size = width(&bytes[i..], utf8);
        match byte {
            b'"' => result.push_str("\\\""),
            b'\\' => result.push_str("\\\\"),
            b'\n' => result.push_str("\\n"),
            b'\r' => result.push_str("\\r"),
            b'\t' => result.push_str("\\t"),
            b'#' if matches!(bytes.get(i + 1), Some(b'{' | b'@' | b'$')) => result.push_str("\\#"),
            32..=126 => result.push(char::from(byte)),
            _ if size > 1 => result.push_str(std::str::from_utf8(&bytes[i..i + size]).unwrap()),
            _ => {
                write!(result, "\\x{byte:02X}").unwrap();
            }
        }
        i += size;
    }
    result.push('"');
    result
}

fn binary(vm: &mut VM, _: &[Value]) -> ResultValue {
    Ok(string(data(&*vm.getself()?)?, false))
}

fn add(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let mut bytes = data(&this)?;
    bytes.extend(data(arg(args)?)?);
    Ok(string(bytes, this.string_is_utf8()?))
}

fn multiply(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let bytes = data(&this)?;
    let n = as_integer(arg(args)?)?;
    if n < 0 {
        return Err(Error::ArgumentError("negative argument".into()));
    }
    let size = bytes
        .len()
        .checked_mul(n as usize)
        .filter(|&len| len <= isize::MAX as usize)
        .ok_or_else(|| Error::RangeError("string size too large".into()))?;
    let mut result = Vec::new();
    result
        .try_reserve_exact(size)
        .map_err(|_| Error::RangeError("string size too large".into()))?;
    if size != 0 {
        result.extend_from_slice(&bytes);
        while result.len() < size {
            let n = (size - result.len()).min(result.len());
            result.extend_from_within(..n);
        }
    }
    Ok(string(result, this.string_is_utf8()?))
}

fn append(vm: &mut VM, args: &[Value]) -> ResultValue {
    let source = data(arg(args)?)?;
    let this = vm.getself()?;
    this.string_borrow_mut()?.extend(source);
    Ok(this)
}

fn clear(vm: &mut VM, _: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    this.string_borrow_mut()?.clear();
    Ok(this)
}

fn empty(vm: &mut VM, _: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    Ok(RObject::boolean_rc(borrowed_bytes(&this)?.is_empty()))
}

fn bytesize(vm: &mut VM, _: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    Ok(RObject::integer_rc(borrowed_bytes(&this)?.len() as i64))
}

fn chars(vm: &mut VM, _: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let bytes = data(&this)?;
    let utf8 = this.string_is_utf8()?;
    Ok(RObject::array(
        boundaries(&bytes, utf8)
            .windows(2)
            .map(|p| string(bytes[p[0]..p[1]].to_vec(), utf8))
            .collect(),
    )
    .to_refcount_assigned())
}

fn bytes(vm: &mut VM, _: &[Value]) -> ResultValue {
    Ok(RObject::array(
        data(&*vm.getself()?)?
            .into_iter()
            .map(|b| RObject::integer_rc(b as i64))
            .collect(),
    )
    .to_refcount_assigned())
}

fn ord(vm: &mut VM, _: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let bytes = borrowed_bytes(&this)?;
    let first = *bytes
        .first()
        .ok_or_else(|| Error::ArgumentError("empty string".into()))?;
    let n = width(&bytes, this.string_is_utf8()?);
    let cp = std::str::from_utf8(&bytes[..n])
        .ok()
        .and_then(|s| s.chars().next())
        .map_or(first as u32, |c| c as u32);
    Ok(RObject::integer_rc(i64::from(cp)))
}

fn normal(index: i64, end: usize) -> Option<usize> {
    let n = if index < 0 {
        (end as i64).checked_add(index)?
    } else {
        index
    };
    usize::try_from(n).ok().filter(|&v| v <= end)
}

fn selection(
    s: &[u8],
    utf8: bool,
    args: &[Value],
    allow_string: bool,
    append: bool,
) -> Result<Option<Range<usize>>, Error> {
    arity(args.len(), 1, 2)?;
    if let [needle] = args
        && let RValue::String(pattern, _) = &needle.value
        && allow_string
    {
        let pattern = pattern.borrow();
        let offsets = boundaries(s, utf8);
        if utf8 && std::str::from_utf8(&pattern).is_err() {
            return Ok(None);
        }
        return Ok(offsets
            .into_iter()
            .find(|&offset| s[offset..].starts_with(&pattern))
            .map(|start| start..start + pattern.len()));
    }
    let offsets = boundaries(s, utf8);
    let len = offsets.len() - 1;
    let (start, end) = match args {
        [range] if matches!(range.value, RValue::Range(..)) => {
            let RValue::Range(first, last, exclude) = &range.value else {
                unreachable!()
            };
            let Some(start) = normal(
                if first.is_nil() {
                    0
                } else {
                    as_integer(first)?
                },
                len,
            ) else {
                return Ok(None);
            };
            let end = if last.is_nil() {
                len as i64
            } else {
                let pos = as_integer(last)?;
                let pos = if pos < 0 { pos + len as i64 } else { pos };
                pos.saturating_add(i64::from(!*exclude))
                    .clamp(start as i64, len as i64)
            };
            (start, end as usize)
        }
        [position, ..] => {
            let Some(start) = normal(as_integer(position)?, len) else {
                return Ok(None);
            };
            let count = if args.len() == 2 {
                as_integer(&args[1])?
            } else {
                1
            };
            if count < 0 || (args.len() == 1 && start == len && !append) {
                return Ok(None);
            }
            (start, start.saturating_add(count as usize).min(len))
        }
        _ => unreachable!(),
    };
    Ok(Some(offsets[start]..offsets[end]))
}
