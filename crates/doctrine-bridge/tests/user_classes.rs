//! The plain PHP classes that the object mapper and serializer tests
//! declare, on symfony-php-classes' class runtime.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, ParameterInfo, engine};
use php2rs_compatibility_tools::value::{Object, Value};
use symfony_object_mapper::php::{self, Body, UserClass};

/// A constructor of `class` with the parameters, and the class with its
/// body; the parameters are promoted to properties.
pub fn with_promoted(info: ClassInfo, parameters: Vec<ParameterInfo>) -> UserClass {
    let names: Vec<String> = parameters.iter().map(|p| p.name.clone()).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    with_constructor(info, parameters, Body::rust(|_, _| Ok(Value::Null))).promoted(&names)
}

/// The class with a constructor.
pub fn with_constructor(info: ClassInfo, parameters: Vec<ParameterInfo>, body: Body) -> UserClass {
    let constructor = parameters
        .into_iter()
        .fold(MethodInfo::new("__construct"), MethodInfo::parameter);
    UserClass::new(info.method(constructor)).body("__construct", body)
}

/// `new $class(...$arguments)`.
#[track_caller]
pub fn new(class: &str, arguments: &[Value]) -> Object {
    php::new_instance(class, arguments).unwrap_or_else(|e| panic!("new {class}: {e:?}"))
}

/// `$object->$property`.
#[track_caller]
pub fn read(object: &Value, property: &str) -> Value {
    let object = object.as_object().expect("an object");
    engine::read_property(object, property).unwrap_or_else(|e| panic!("{property}: {e:?}"))
}
