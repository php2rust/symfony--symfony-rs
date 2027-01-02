//! The class of a controller that is an object of PHP-style code: an
//! application's own service, which has its methods by name
//! ([`PhpObject::call_method`](php2rs_compatibility_tools::value::PhpObject::call_method)).
//!
//! What reflection reports of the methods (parameters, visibility, return
//! type) comes from the class table of `symfony/type-info`. A method that
//! the table does not have is public, and its parameters are not known.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::types::Type;
use php2rs_compatibility_tools::value::reflection::{
    self, MethodInfo, ParameterInfo, ParameterKind,
};
use php2rs_compatibility_tools::value::{Object, Thrown, Value};
use symfony_type_info::class_table;

use crate::controller::{Controller, ControllerResult, Parameter};
use crate::controller_resolver::{Class, Method, Visibility};

/// The class of `object` with its methods; `None` for an object without
/// methods.
pub(crate) fn class_of(object: &Object) -> Option<Class> {
    let name = object.class();
    let mut methods = object.methods();
    if methods.is_empty() {
        return None;
    }
    let declared = class_table::get(name);
    let mut class = Class::new(name);
    if let Some(declared) = &declared {
        if let Some(parent) = declared.info.parent() {
            class = class.extends(parent);
        }
        class = class.implements(class_table::class_implements(name));
        for method in &declared.info.methods {
            if !methods
                .iter()
                .any(|known| known.eq_ignore_ascii_case(&method.name))
            {
                methods.push(method.name.clone());
            }
        }
    }
    Some(methods.into_iter().fold(class, |class, method| {
        class.with_method(method_of(object, method))
    }))
}

fn method_of(object: &Object, name: String) -> Method {
    let info = class_table::method(object.class(), &name);
    let (object, called) = (object.clone(), name.clone());
    let body = Controller::new(move |arguments| {
        object
            .call_method(&called, arguments)
            .unwrap_or_else(|| Err(undefined(&object, &called)))
            .map(ControllerResult::Value)
            .map_err(|thrown| Arc::new(thrown) as _)
    });
    let Some(info) = info else {
        return Method::new(name, body);
    };
    let visibility = match info.visibility {
        reflection::Visibility::Public => Visibility::Public,
        reflection::Visibility::Protected => Visibility::Protected,
        reflection::Visibility::Private => Visibility::Private,
    };
    let is_static = info.is_static();
    let method = Method::new(name, declared(body, info)).with_visibility(visibility);
    if is_static {
        return method.into_static();
    }
    method
}

fn undefined(object: &Object, method: &str) -> Thrown {
    let class = object.class();
    Thrown::new(
        "Error",
        format!("Call to undefined method {class}::{method}()"),
        0,
    )
}

/// The controller with what the declaration of the method says.
fn declared(body: Controller, info: MethodInfo) -> Controller {
    let body = body.with_parameters(info.parameters.iter().map(parameter));
    let body = match &info.return_type {
        Some(Type::Named(name)) if name == "void" => body.returning_void(),
        _ => body,
    };
    body.with_reflection(info)
}

fn parameter(info: &ParameterInfo) -> Parameter {
    let mut parameter = Parameter::new(&info.name);
    if let Some(declared) = &info.ty {
        parameter = parameter.typed(without_null(declared).to_string());
        if declared.allows_null() {
            parameter = parameter.nullable();
        }
    }
    match info.kind {
        ParameterKind::Required => parameter,
        ParameterKind::Variadic => parameter.variadic(),
        ParameterKind::Optional => {
            parameter.with_default(info.default.clone().unwrap_or(Value::Null))
        }
    }
}

/// `T` of `?T`.
fn without_null(declared: &Type) -> Type {
    let Type::Union(types) = declared else {
        return declared.clone();
    };
    let is_null = |one: &Type| matches!(one, Type::Named(name) if name == "null");
    let mut types: Vec<Type> = types.iter().filter(|one| !is_null(one)).cloned().collect();
    match types.len() {
        1 => types.remove(0),
        _ => Type::Union(types),
    }
}
