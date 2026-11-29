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
    for name in ["[]", "slice", "slice!", "byteslice"] {
        mrb_define_cmethod(
            vm,
            string_class.clone(),
            name,
            Box::new(move |vm, args| slice(vm, args, name)),
        );
    }
    mrb_define_cmethod(vm, string_class.clone(), "[]=", Box::new(assign));
    mrb_define_cmethod(vm, string_class.clone(), "bytesplice", Box::new(bytesplice));
    mrb_define_cmethod(vm, string_class.clone(), "getbyte", Box::new(getbyte));
    mrb_define_cmethod(vm, string_class.clone(), "setbyte", Box::new(setbyte));
    for name in ["index", "rindex", "byteindex", "byterindex"] {
        mrb_define_cmethod(
            vm,
            string_class.clone(),
            name,
            Box::new(move |vm, args| search(vm, args, name)),
        );
    }
    for name in ["start_with?", "end_with?", "include?"] {
        mrb_define_cmethod(
            vm,
            string_class.clone(),
            name,
            Box::new(move |vm, args| contains(vm, args, name)),
        );
    }
    mrb_define_cmethod(vm, string_class.clone(), "split", Box::new(split));
    mrb_define_cmethod(vm, string_class.clone(), "each_line", Box::new(each_line));
    for name in [
        "upcase",
        "downcase",
        "capitalize",
        "reverse",
        "chop",
        "chomp",
        "lstrip",
        "rstrip",
        "strip",
    ] {
        for bang in [false, true] {
            let method = if bang {
                format!("{name}!")
            } else {
                name.to_owned()
            };
            mrb_define_cmethod(
                vm,
                string_class.clone(),
                &method,
                Box::new(move |vm, args| transform(vm, args, name, bang)),
            );
        }
    }
    for name in ["sub", "gsub", "sub!", "gsub!"] {
        mrb_define_cmethod(
            vm,
            string_class.clone(),
            name,
            Box::new(move |vm, args| substitute(vm, args, name)),
        );
    }
    mrb_define_cmethod(vm, string_class.clone(), "to_i", Box::new(to_i));
    mrb_define_cmethod(vm, string_class.clone(), "to_f", Box::new(to_f));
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

// Returns self with UTF-8 flag set to false (binary encoding).
fn mrb_string_to_sym(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let this: String = vm.getself()?.as_ref().try_into()?;
    Ok(Rc::new(RObject::symbol(RSym::new(this))))
}

/// Returns an array of characters.
/// If UTF-8 flag is true, splits by runes (UTF-8 characters).
/// If UTF-8 flag is false, splits by bytes.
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

fn slice(vm: &mut VM, args: &[Value], name: &str) -> ResultValue {
    let this = vm.getself()?;
    let s = data(&this)?;
    let utf8 = this.string_is_utf8()?;
    let raw = name == "byteslice";
    if name == "slice!" {
        this.check_frozen()?;
    }
    let Some(span) = selection(&s, utf8 && !raw, args, !raw, false)? else {
        return Ok(RObject::nil_rc());
    };
    let result = string(s[span.clone()].to_vec(), utf8);
    if name == "slice!" {
        this.string_borrow_mut()?.drain(span);
    }
    Ok(result)
}

fn index_error() -> Error {
    Error::TaggedError("IndexError".into(), "index out of string".into())
}

fn assign(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 2, 3)?;
    let this = vm.getself()?;
    let replacement = args.last().unwrap();
    let bytes = data(replacement)?;
    let span = selection(
        &data(&this)?,
        this.string_is_utf8()?,
        &args[..args.len() - 1],
        true,
        true,
    )?
    .ok_or_else(index_error)?;
    this.string_borrow_mut()?.splice(span, bytes);
    Ok(replacement.clone())
}

fn bytesplice(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 2, 5)?;
    let this = vm.getself()?;
    let range = matches!(args[0].value, RValue::Range(..));
    let n = if range { 1 } else { 2 };
    if args.len() <= n {
        return Err(Error::ArgumentError("missing replacement string".into()));
    }
    let span = selection(&data(&this)?, false, &args[..n], false, true)?.ok_or_else(index_error)?;
    let bytes = data(&args[n])?;
    let src = match &args[n + 1..] {
        [] => 0..bytes.len(),
        tail => selection(&bytes, false, tail, false, true)?.ok_or_else(index_error)?,
    };
    this.string_borrow_mut()?
        .splice(span, bytes[src].iter().copied());
    Ok(this)
}

fn getbyte(vm: &mut VM, args: &[Value]) -> ResultValue {
    let this = vm.getself()?;
    let s = borrowed_bytes(&this)?;
    Ok(normal(as_integer(arg(args)?)?, s.len())
        .and_then(|p| s.get(p))
        .map_or_else(RObject::nil_rc, |b| RObject::integer_rc(i64::from(*b))))
}

fn setbyte(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 2, 2)?;
    let this = vm.getself()?;
    let v = as_integer(&args[1])?;
    let mut bytes = this.string_borrow_mut()?;
    let pos = normal(as_integer(&args[0])?, bytes.len())
        .and_then(|p| bytes.get_mut(p))
        .ok_or_else(index_error)?;
    *pos = v as u8;
    Ok(RObject::integer_rc(v))
}

fn search(vm: &mut VM, args: &[Value], name: &str) -> ResultValue {
    arity(args.len(), 1, 2)?;
    let this = vm.getself()?;
    let bytes = borrowed_bytes(&this)?;
    let needle = borrowed_bytes(&args[0])?;
    let utf8 = this.string_is_utf8()?;
    let offsets = boundaries(&bytes, utf8);
    let raw = name.contains("byte");
    let reverse = name.contains('r');
    let len = if raw { bytes.len() } else { offsets.len() - 1 };
    let pos = args
        .get(1)
        .map(|v| as_integer(v))
        .transpose()?
        .unwrap_or(if reverse { len as i64 } else { 0 });
    let Some(pos) = normal(if reverse { pos.min(len as i64) } else { pos }, len) else {
        return Ok(RObject::nil_rc());
    };
    let start = if raw {
        offsets.binary_search(&pos).map_err(|_| index_error())?
    } else {
        pos
    };
    if utf8 && std::str::from_utf8(&needle).is_err() {
        return Ok(RObject::nil_rc());
    }
    let matches = |i: usize| bytes[offsets[i]..].starts_with(&needle);
    let index = if reverse {
        (0..=start).rev().find(|&i| matches(i))
    } else {
        (start..offsets.len()).find(|&i| matches(i))
    };
    Ok(index.map_or_else(RObject::nil_rc, |i| {
        RObject::integer_rc(if raw { offsets[i] } else { i } as i64)
    }))
}

fn contains(vm: &mut VM, args: &[Value], name: &str) -> ResultValue {
    let this = vm.getself()?;
    let bytes = borrowed_bytes(&this)?;
    let needle = borrowed_bytes(arg(args)?)?;
    let found = match name {
        "start_with?" => bytes.starts_with(&needle),
        "end_with?" => bytes.ends_with(&needle),
        _ => needle.is_empty() || bytes.windows(needle.len()).any(|w| w == needle.as_slice()),
    };
    Ok(RObject::boolean_rc(found))
}

fn ascii_space(c: u8) -> bool {
    c == b' ' || (b'\t'..=b'\r').contains(&c)
}

fn split(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 0, 2)?;
    let this = vm.getself()?;
    let s = data(&this)?;
    let utf8 = this.string_is_utf8()?;
    let separator = args
        .first()
        .filter(|s| !s.is_nil())
        .map(|s| data(s))
        .transpose()?;
    let limit = args.get(1).map(|n| as_integer(n)).transpose()?.unwrap_or(0);
    let mut fields = Vec::new();
    let mut start = 0;
    let whitespace = separator.as_deref().is_none_or(|s| s == b" ");
    let sep = separator.as_deref().unwrap_or(b" ");
    if !s.is_empty() {
        if limit == 1 {
            fields.push(&s[..]);
        } else {
            let mut cursor = 0;
            if whitespace {
                while s.get(cursor).is_some_and(|&b| ascii_space(b)) {
                    cursor += 1;
                }
                start = cursor;
            }
            while cursor < s.len() && (limit <= 0 || fields.len() + 1 < limit as usize) {
                let end = cursor + width(&s[cursor..], utf8);
                if whitespace && ascii_space(s[cursor]) {
                    fields.push(&s[start..cursor]);
                    while s.get(cursor).is_some_and(|&b| ascii_space(b)) {
                        cursor += 1;
                    }
                } else if !whitespace && sep.is_empty() {
                    fields.push(&s[start..end]);
                    cursor = end;
                } else if !whitespace && s[cursor..].starts_with(sep) {
                    fields.push(&s[start..cursor]);
                    cursor += sep.len();
                } else {
                    cursor = end;
                    continue;
                }
                start = cursor;
            }
            fields.push(&s[start..]);
            if limit == 0 {
                while fields.last().is_some_and(|s| s.is_empty()) {
                    fields.pop();
                }
            }
        }
    }
    Ok(RObject::array(
        fields
            .into_iter()
            .map(|f| string(f.to_vec(), utf8))
            .collect(),
    )
    .to_refcount_assigned())
}

fn each_line(vm: &mut VM, args: &[Value]) -> ResultValue {
    let args = vm.native_args(args);
    arity(args.len(), 0, 1)?;
    let this = vm.getself()?;
    let bytes = data(&this)?;
    let block = vm
        .native_block
        .clone()
        .ok_or_else(|| Error::TaggedError("LocalJumpError".into(), "no block given".into()))?;
    let sep = match args.first() {
        Some(v) if v.is_nil() => None,
        Some(v) => Some(data(v)?),
        None => Some(vec![b'\n']),
    };
    let utf8 = this.string_is_utf8()?;
    let mut start = 0;
    let mut cursor = 0;
    while cursor < bytes.len() {
        let end = match &sep {
            Some(s) if s.is_empty() && bytes[cursor..].starts_with(b"\n\n") => {
                let mut end = cursor + 2;
                while bytes.get(end) == Some(&b'\n') {
                    end += 1;
                }
                end
            }
            Some(s) if !s.is_empty() && bytes[cursor..].starts_with(s) => cursor + s.len(),
            _ => {
                cursor += width(&bytes[cursor..], utf8);
                if cursor < bytes.len() {
                    continue;
                }
                cursor
            }
        };
        let line = string(bytes[start..end].to_vec(), utf8);
        if let Some(value) = mrb_call_block_breakable(vm, block.clone(), None, &[line])? {
            return Ok(value);
        }
        cursor = end;
        start = end;
    }
    Ok(this)
}

fn case_map(s: &[u8], utf8: bool, name: &str) -> Result<Vec<u8>, Error> {
    if !utf8 {
        return Ok(s
            .iter()
            .enumerate()
            .map(|(i, b)| {
                if name == "upcase" || (name == "capitalize" && i == 0) {
                    b.to_ascii_uppercase()
                } else {
                    b.to_ascii_lowercase()
                }
            })
            .collect());
    }
    let input =
        std::str::from_utf8(s).map_err(|_| Error::ArgumentError("input string invalid".into()))?;
    let mut mapped = String::with_capacity(s.len());
    for (i, c) in input.chars().enumerate() {
        if name == "capitalize" && i == 0 {
            let title = unicode_case_mapping::to_titlecase(c);
            if title[0] == 0 {
                mapped.push(c);
            } else {
                mapped.extend(
                    title
                        .into_iter()
                        .take_while(|&n| n != 0)
                        .filter_map(char::from_u32),
                );
            }
        } else if name == "upcase" {
            mapped.extend(c.to_uppercase());
        } else {
            mapped.extend(c.to_lowercase());
        }
    }
    Ok(mapped.into_bytes())
}

fn chomp(s: &[u8], utf8: bool, sep: Option<&[u8]>) -> usize {
    match sep {
        None => s.len(),
        Some(b"\n") if s.ends_with(b"\r\n") => s.len() - 2,
        Some(b"\n") if matches!(s.last(), Some(b'\r' | b'\n')) => s.len() - 1,
        Some(b"") => {
            let mut tail = s;
            while let Some(rest) = tail.strip_suffix(b"\n") {
                tail = rest.strip_suffix(b"\r").unwrap_or(rest);
            }
            tail.len()
        }
        Some(sep) if s.ends_with(sep) => {
            let index = s.len() - sep.len();
            if boundaries(s, utf8).binary_search(&index).is_ok() {
                index
            } else {
                s.len()
            }
        }
        _ => s.len(),
    }
}

fn transform(vm: &mut VM, args: &[Value], name: &str, bang: bool) -> ResultValue {
    arity(args.len(), 0, usize::from(name == "chomp"))?;
    let this = vm.getself()?;
    if bang {
        this.check_frozen()?;
    }
    let s = data(&this)?;
    let utf8 = this.string_is_utf8()?;
    let mapped = match name {
        "upcase" | "downcase" | "capitalize" => case_map(&s, utf8, name)?,
        "reverse" => {
            let mut out = Vec::with_capacity(s.len());
            for p in boundaries(&s, utf8).windows(2).rev() {
                out.extend_from_slice(&s[p[0]..p[1]]);
            }
            out
        }
        "chop" => {
            let n = if s.ends_with(b"\r\n") {
                s.len() - 2
            } else {
                boundaries(&s, utf8).into_iter().rev().nth(1).unwrap_or(0)
            };
            s[..n].to_vec()
        }
        "chomp" => {
            let separator = match args.first() {
                Some(v) if v.is_nil() => None,
                Some(v) => Some(data(v)?),
                None => Some(vec![b'\n']),
            };
            s[..chomp(&s, utf8, separator.as_deref())].to_vec()
        }
        _ => {
            if let Ok(text) = std::str::from_utf8(&s) {
                match name {
                    "lstrip" => text.trim_start(),
                    "rstrip" => text.trim_end(),
                    _ => text.trim(),
                }
                .as_bytes()
                .to_vec()
            } else {
                let first = if name == "rstrip" {
                    0
                } else {
                    s.iter().position(|b| !ascii_space(*b)).unwrap_or(s.len())
                };
                let last = if name == "lstrip" {
                    s.len()
                } else {
                    s.iter()
                        .rposition(|b| !ascii_space(*b))
                        .map_or(first, |i| i + 1)
                };
                s[first..last].to_vec()
            }
        }
    };
    if bang {
        if mapped == s && name != "reverse" {
            return Ok(RObject::nil_rc());
        }
        *this.string_borrow_mut()? = mapped;
        Ok(this)
    } else {
        Ok(string(mapped, utf8))
    }
}

fn expand_replacement(out: &mut Vec<u8>, rep: &[u8], subject: &[u8], span: Range<usize>) {
    let mut it = rep.iter().copied();
    while let Some(b) = it.next() {
        if b != b'\\' {
            out.push(b);
            continue;
        }
        match it.next() {
            Some(b'\\') | None => out.push(b'\\'),
            Some(b'&' | b'0') => out.extend_from_slice(&subject[span.clone()]),
            Some(b'1'..=b'9') => (),
            Some(b'`') => out.extend_from_slice(&subject[..span.start]),
            Some(b'\'') => out.extend_from_slice(&subject[span.end..]),
            Some(ch) => out.extend_from_slice(&[b'\\', ch]),
        }
    }
}

fn substitute(vm: &mut VM, args: &[Value], method: &str) -> ResultValue {
    let args = vm.native_args(args);
    arity(args.len(), 1, 2)?;
    let pattern = data(&args[0])?;
    let replacement = args.get(1).map(|v| data(v)).transpose()?;
    let block = vm.native_block.clone();
    if replacement.is_none() && block.is_none() {
        return Err(Error::ArgumentError("no replacement or block given".into()));
    }
    let this = vm.getself()?;
    let bang = method.ends_with('!');
    if bang {
        this.check_frozen()?;
    }
    let utf8 = this.string_is_utf8()?;
    let bytes = data(&this)?;
    let mut out = Vec::new();
    let mut copied = 0;
    let mut matched = false;
    for cursor in boundaries(&bytes, utf8) {
        if cursor < copied || !bytes[cursor..].starts_with(&pattern) {
            continue;
        }
        let end = cursor + pattern.len();
        matched = true;
        out.extend_from_slice(&bytes[copied..cursor]);
        if let Some(repl) = &replacement {
            expand_replacement(&mut out, repl, &bytes, cursor..end);
        } else if let Some(block) = &block {
            let value = match mrb_call_block(
                vm,
                block.clone(),
                None,
                &[string(pattern.clone(), utf8)],
                0,
            ) {
                Ok(v) => v,
                Err(Error::Break(v)) => {
                    vm.exception.take();
                    vm.break_landing.take();
                    return Ok(v);
                }
                Err(error) => return Err(error),
            };
            let value = if matches!(value.value, RValue::String(..)) {
                value
            } else {
                crate::yamrb::helpers::mrb_funcall(vm, Some(value), "to_s", &[])?
            };
            out.extend(data(&value)?);
        }
        copied = end;
        if !method.starts_with('g') {
            break;
        }
    }
    out.extend_from_slice(&bytes[copied..]);
    if bang {
        if !matched {
            return Ok(RObject::nil_rc());
        }
        *this.string_borrow_mut()? = out;
        Ok(this)
    } else {
        Ok(string(out, utf8))
    }
}

fn numeric_prefix(s: &[u8]) -> (bool, &[u8]) {
    let i = s.iter().position(|b| !ascii_space(*b)).unwrap_or(s.len());
    match s.get(i) {
        Some(b'-') => (true, &s[i + 1..]),
        Some(b'+') => (false, &s[i + 1..]),
        _ => (false, &s[i..]),
    }
}

fn to_i(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 0, 1)?;
    let bytes = data(&*vm.getself()?)?;
    let (negative, mut s) = numeric_prefix(&bytes);
    let mut base = args
        .first()
        .map(|v| as_integer(v))
        .transpose()?
        .unwrap_or(10);
    if base != 0 && !(2..=36).contains(&base) {
        return Err(Error::ArgumentError(format!("invalid radix {base}")));
    }
    if s.first() == Some(&b'0') {
        let detected = match s.get(1).map(u8::to_ascii_lowercase) {
            Some(b'x') => 16,
            Some(b'b') => 2,
            Some(b'd') => 10,
            Some(b'o') => 8,
            _ => 0,
        };
        if detected != 0 && (base == 0 || base == detected) {
            base = detected;
            s = &s[2..];
        } else if base == 0 {
            base = 8;
        }
    }
    if base == 0 {
        base = 10;
    }
    let mut number = 0i64;
    let mut after_digit = false;
    for &b in s {
        if b == b'_' && after_digit {
            after_digit = false;
            continue;
        }
        let Some(digit) = char::from(b).to_digit(base as u32) else {
            break;
        };
        let signed = if negative {
            -(digit as i64)
        } else {
            digit as i64
        };
        number = number
            .checked_mul(base)
            .and_then(|v| v.checked_add(signed))
            .ok_or_else(|| Error::RangeError("integer overflow".into()))?;
        after_digit = true;
    }
    Ok(RObject::integer_rc(number).with_assigned_object_id())
}

fn decimal_digits(s: &[u8], cursor: &mut usize, output: &mut String) {
    while s.get(*cursor).is_some_and(u8::is_ascii_digit) {
        output.push(char::from(s[*cursor]));
        *cursor += 1;
        if s.get(*cursor) == Some(&b'_') && s.get(*cursor + 1).is_some_and(u8::is_ascii_digit) {
            *cursor += 1;
        }
    }
}

fn to_f(vm: &mut VM, args: &[Value]) -> ResultValue {
    arity(args.len(), 0, 0)?;
    let bytes = data(&*vm.getself()?)?;
    let (negative, s) = numeric_prefix(&bytes);
    let mut parsed = String::with_capacity(s.len());
    let mut cursor = 0;
    decimal_digits(s, &mut cursor, &mut parsed);
    if s.get(cursor) == Some(&b'.') {
        cursor += 1;
        parsed.push('.');
        decimal_digits(s, &mut cursor, &mut parsed);
    }
    let mantissa = parsed.len();
    if matches!(s.get(cursor), Some(b'E' | b'e')) {
        cursor += 1;
        parsed.push('e');
        if matches!(s.get(cursor), Some(b'+' | b'-')) {
            parsed.push(char::from(s[cursor]));
            cursor += 1;
        }
        let start = cursor;
        decimal_digits(s, &mut cursor, &mut parsed);
        if start == cursor {
            parsed.truncate(mantissa);
        }
    }
    let number = parsed.parse::<f64>().unwrap_or(0.0);
    Ok(super::numeric::float_value(if negative {
        -number
    } else {
        number
    }))
}
