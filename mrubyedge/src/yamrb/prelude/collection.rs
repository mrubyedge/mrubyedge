use crate::{
    Error,
    yamrb::{
        helpers::{mrb_call_block, mrb_funcall},
        value::{RObject, RValue},
        vm::VM,
    },
};
use std::{cmp::Ordering, rc::Rc};

pub(super) fn iteration_block(vm: &VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    super::module::arity(vm.native_args(args).len(), 0, 0)?;
    vm.native_block
        .clone()
        .ok_or_else(|| Error::TaggedError("LocalJumpError".into(), "no block given".into()))
}

pub(super) fn yielded_element(values: &[Rc<RObject>]) -> Rc<RObject> {
    match values {
        [] => RObject::nil_rc(),
        [value] => value.clone(),
        _ => RObject::array(values.to_vec()).to_refcount_assigned(),
    }
}

pub(super) fn equal(
    vm: &mut VM,
    left: &Rc<RObject>,
    right: &Rc<RObject>,
    method: &str,
) -> Result<bool, Error> {
    if left.same_identity(right) {
        return Ok(true);
    }
    Ok(mrb_funcall(vm, Some(left.clone()), method, std::slice::from_ref(right))?.is_truthy())
}

/// Return None when this operation encounters the same receiver/operand pair
/// again. Callers choose the recursion result appropriate to inspect, hash or equality.
pub(super) fn nonrecursive<T>(
    vm: &mut VM,
    left: &Rc<RObject>,
    right: &Rc<RObject>,
    method: &'static str,
    work: impl FnOnce(&mut VM) -> Result<T, Error>,
) -> Result<Option<T>, Error> {
    let entry = (
        Rc::as_ptr(left) as usize,
        Rc::as_ptr(right) as usize,
        method,
    );
    if vm.collection_recursion.contains(&entry) {
        return Ok(None);
    }
    vm.collection_recursion.push(entry);
    let result = work(vm);
    vm.collection_recursion.pop();
    result.map(Some)
}

pub(super) fn compare(
    vm: &mut VM,
    left: &Rc<RObject>,
    right: &Rc<RObject>,
    block: Option<&Rc<RObject>>,
) -> Result<Ordering, Error> {
    let sign = if let Some(block) = block {
        mrb_call_block(vm, block.clone(), None, &[left.clone(), right.clone()], 0)?
    } else {
        mrb_funcall(vm, Some(left.clone()), "<=>", std::slice::from_ref(right))?
    };
    match &sign.value {
        RValue::Nil => Err(Error::ArgumentError(format!(
            "comparison of {} with {} failed",
            left.get_class(vm).full_name(),
            right.get_class(vm).full_name()
        ))),
        RValue::Integer(n) => Ok(n.cmp(&0)),
        RValue::Float(f) => Ok(f.partial_cmp(&0.0).unwrap_or(Ordering::Equal)),
        _ => {
            let zero = [RObject::integer_rc(0)];
            if mrb_funcall(vm, Some(sign.clone()), ">", &zero)?.is_truthy() {
                Ok(Ordering::Greater)
            } else if mrb_funcall(vm, Some(sign), "<", &zero)?.is_truthy() {
                Ok(Ordering::Less)
            } else {
                Ok(Ordering::Equal)
            }
        }
    }
}
