use super::module::{arity, body_visibility, scope};
use crate::{
    Error,
    yamrb::{
        helpers::{
            mrb_call_block_under, mrb_define_cmethod, mrb_define_cmethod_attr, mrb_funcall,
            mrb_funcall_with_block,
        },
        value::*,
        vm::VM,
    },
};
use std::rc::Rc;

type Value = Rc<RObject>;
type ResultValue = Result<Value, Error>;

pub(crate) fn initialize_class(vm: &mut VM) {
    let module_class = vm.get_class_by_name("Module");

    let class_class = vm.define_standard_class_with_superclass("Class", module_class);
    mrb_define_cmethod(
        vm,
        class_class.clone(),
        "inherited",
        Box::new(|_, _| Ok(RObject::nil_rc())),
    );

    // Create singleton class for Object class
    RObject::class(vm.object_class.clone(), vm).initialize_or_get_singleton_class_for_class(vm);

    mrb_define_cmethod(
        vm,
        class_class.clone(),
        "superclass",
        Box::new(|vm, _| {
            let obj = vm.getself()?;
            let RValue::Class(c) = &obj.value else {
                return Err(Error::TypeMismatch);
            };
            Ok(c.super_class
                .clone()
                .map_or_else(RObject::nil_rc, |parent| RObject::class(parent, vm)))
        }),
    );
    mrb_define_cmethod(vm, class_class.clone(), "new", Box::new(mrb_class_new));
    mrb_define_cmethod(
        vm,
        class_class.clone(),
        "attr_reader",
        Box::new(mrb_class_attr_reader),
    );
    mrb_define_cmethod(
        vm,
        class_class.clone(),
        "attr_writer",
        Box::new(mrb_class_attr_writer),
    );
    mrb_define_cmethod(
        vm,
        class_class.clone(),
        "attr_accessor",
        Box::new(mrb_class_attr_acceccor),
    );
    mrb_define_cmethod(
        vm,
        class_class.clone(),
        "attr",
        Box::new(mrb_class_attr_acceccor),
    );
    mrb_define_cmethod(vm, class_class, "ancestors", Box::new(mrb_class_ancestors));
}

fn mrb_class_new(vm: &mut VM, args: &[Value]) -> ResultValue {
    let receiver = vm.getself()?;
    let RValue::Class(c) = &receiver.value else {
        return Err(Error::TypeMismatch);
    };
    let block = vm.native_block.clone();
    let args = vm.native_args(args);
    if c.is_singleton {
        return Err(Error::TypeMismatch);
    }
    let obj = if Rc::ptr_eq(c, &vm.get_class_by_name("Class")) {
        arity(args.len(), 0, 1)?;
        let parent = match args.first().map(|a| &a.value) {
            None => vm.object_class.clone(),
            Some(RValue::Class(c))
                if !c.is_singleton && !Rc::ptr_eq(c, &vm.get_class_by_name("Class")) =>
            {
                c.clone()
            }
            _ => return Err(Error::TypeMismatch),
        };
        let child = Rc::new(RClass::new("", Some(parent.clone()), None));
        child.update_module_weakref();
        let obj = RObject::class(child, vm);
        obj.initialize_or_get_singleton_class_for_class(vm);
        let parent = RObject::class(parent, vm);
        mrb_funcall(vm, Some(parent), "inherited", std::slice::from_ref(&obj))?;
        obj
    } else if Rc::ptr_eq(c, &vm.get_class_by_name("Module")) {
        arity(args.len(), 0, 0)?;
        RObject::class_or_module(Rc::new(RModule::new("")), vm)
    } else {
        let value = match instance_type(c) {
            Some(RType::Array) => RObject::array(Vec::new()).with_class(c.clone()),
            Some(RType::Hash) => RObject::hash(RHash::default()).with_class(c.clone()),
            Some(RType::String) => RObject::string(String::new()).with_class(c.clone()),
            Some(RType::Exception) => super::exception::allocate(c.clone()),
            _ => RObject::instance(c.clone()),
        };
        let obj = value.to_refcount_assigned();
        vm.forward_keywords();
        mrb_funcall_with_block(vm, Some(obj.clone()), "initialize", args, block)?;
        return Ok(obj);
    };
    if let Some(block) = block {
        mrb_call_block_under(
            vm,
            block,
            obj.clone(),
            std::slice::from_ref(&obj),
            scope(&obj.namespace()?),
        )?;
    }
    Ok(obj)
}

fn mrb_class_attr_reader(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let class_ = vm.getself()?;
    let class = match &class_.value {
        RValue::Class(c) => c.clone(),
        _ => {
            return Err(Error::RuntimeError(
                "Class#attr_reader must be called from class".to_string(),
            ));
        }
    };
    for arg in args.iter() {
        match arg.value {
            RValue::Symbol(ref sym) => {
                let sym_id: &'static str = sym.name.clone().leak();
                // Shared key and FNV hash built once; the closure (cold path)
                // and the send-site inline path (warm) both reuse them.
                let key: Rc<str> = format!("@{}", sym_id).into();
                let hash = crate::yamrb::vm::fnv_hash(&key);
                let attr = InlineAttr {
                    key: key.clone(),
                    hash,
                    setter: false,
                };
                let method = move |vm: &mut VM, _args: &[Rc<RObject>]| {
                    let this = vm.getself()?;
                    Ok(this.get_ivar_hashed(&key, hash))
                };
                mrb_define_cmethod_attr(vm, class.clone(), sym_id, attr, Box::new(method));
            }
            RValue::Nil => {
                // skip
            }
            _ => {
                return Err(Error::RuntimeError(
                    "Class#attr_reader must be called with symbols".to_string(),
                ));
            }
        }
    }
    Ok(RObject::nil_rc())
}

fn mrb_class_attr_writer(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let class_ = vm.getself()?;
    let class = match &class_.value {
        RValue::Class(c) => c.clone(),
        _ => {
            return Err(Error::RuntimeError(
                "Class#attr_reader must be called from class".to_string(),
            ));
        }
    };
    for arg in args.iter() {
        match arg.value {
            RValue::Symbol(ref sym) => {
                let sym_id: &'static str = sym.name.clone().leak();
                // Shared Rc<str> key and FNV hash built once; the closure
                // (cold path) and the send-site inline path (warm) both reuse
                // them.
                let key: Rc<str> = format!("@{}", sym_id).into();
                let hash = crate::yamrb::vm::fnv_hash(&key);
                let attr = InlineAttr {
                    key: key.clone(),
                    hash,
                    setter: true,
                };
                let method = move |vm: &mut VM, args: &[Rc<RObject>]| {
                    let this = vm.getself()?;
                    let value = args[0].clone();
                    this.set_ivar_hashed(key.clone(), hash, value.clone());
                    Ok(value)
                };
                let sym_id = format!("{}=", sym_id);
                mrb_define_cmethod_attr(vm, class.clone(), &sym_id, attr, Box::new(method));
            }
            RValue::Nil => {
                // skip
            }
            _ => {
                return Err(Error::RuntimeError(
                    "Class#attr_reader must be called with symbols".to_string(),
                ));
            }
        }
    }
    Ok(RObject::nil_rc())
}

fn mrb_class_attr_acceccor(vm: &mut VM, args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    mrb_class_attr_reader(vm, args)?;
    mrb_class_attr_writer(vm, args)
}

fn mrb_class_ancestors(vm: &mut VM, _args: &[Rc<RObject>]) -> Result<Rc<RObject>, Error> {
    let self_module = vm.getself()?;
    let target_class = match &self_module.value {
        RValue::Class(class) => class.clone(),
        _ => {
            return Err(Error::RuntimeError(
                "Module#ancestors must be called on class or module".to_string(),
            ));
        }
    };
    let ancestors: Vec<Rc<RObject>> = build_lookup_chain(&target_class)
        .iter()
        .map(|m| RObject::class_or_module(m.clone(), vm))
        .collect();
    Ok(RObject::array(ancestors).to_refcount_assigned())
}

#[test]
fn test_class_attr_accessor() {
    use crate::yamrb::helpers::*;

    let mut vm = VM::empty();
    let class = vm.define_class("Test", None, None);
    let args = vec![RObject::symbol("foo".into()).to_refcount_assigned()];
    let classobj = RObject::class(class.clone(), &mut vm);
    vm.current_regs()[0].replace(classobj.clone());
    mrb_class_attr_acceccor(&mut vm, &args).expect("mrb_class_attr_acceccor failed");

    let instance = RObject::instance(class).to_refcount_assigned();

    let args = vec![RObject::integer(557188).to_refcount_assigned()];
    mrb_funcall(&mut vm, Some(instance.clone()), "foo=", &args).expect("call obj.foo = failed");

    let ret =
        mrb_funcall(&mut vm, Some(instance.clone()), "foo", &[]).expect("call obj.foo failed");
    let ret: i64 = ret.as_ref().try_into().expect("obj.foo must be integer");
    assert_eq!(ret, 557188);
}

pub(crate) fn inherits(class: &Rc<RClass>, ancestor: &Rc<RClass>) -> bool {
    std::iter::successors(Some(class.clone()), |c| c.super_class.clone())
        .any(|c| Rc::ptr_eq(&c, ancestor))
}

pub(crate) fn instance_type(class: &Rc<RClass>) -> Option<RType> {
    std::iter::successors(Some(class.clone()), |c| c.super_class.clone())
        .find_map(|c| c.instance_type.get())
}

fn attr(vm: &mut VM, args: &[Value], reader: bool, writer: bool) -> ResultValue {
    let recv = vm.getself()?;
    recv.check_frozen()?;
    let module = recv.namespace()?;
    let visibility = body_visibility(vm, &module);
    let mut names = Vec::new();
    for arg in args {
        let name = arg.intern()?.name;
        if !super::object::valid_ivar(&format!("@{name}")) {
            return Err(Error::NameError(format!("invalid attribute name: {name}")));
        }
        for setter in [false, true] {
            if (setter && !writer) || (!setter && !reader) {
                continue;
            }
            let key: Rc<str> = format!("@{name}").into();
            let hash = crate::yamrb::vm::fnv_hash(&key);
            let attr = InlineAttr {
                key: key.clone(),
                hash,
                setter,
            };
            let method_name = if setter {
                format!("{name}=")
            } else {
                name.clone()
            };
            mrb_define_cmethod_attr(
                vm,
                module.clone(),
                &method_name,
                attr,
                Box::new(move |vm, args| {
                    let obj = vm.getself()?;
                    arity(args.len(), usize::from(setter), usize::from(setter))?;
                    if setter {
                        obj.check_frozen()?;
                        obj.set_ivar_hashed(key.clone(), hash, args[0].clone());
                        Ok(args[0].clone())
                    } else {
                        Ok(obj.get_ivar_hashed(&key, hash))
                    }
                }),
            );
            module.visibility.borrow_mut().insert(
                method_name.clone(),
                if visibility == Visibility::ModuleFunction {
                    Visibility::Private
                } else {
                    visibility
                },
            );
            names.push(RObject::symbol(RSym::new(method_name)).to_refcount_assigned());
        }
    }
    Ok(RObject::array(names).to_refcount_assigned())
}
