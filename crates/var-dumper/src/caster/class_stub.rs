//! Port of Symfony\Component\VarDumper\Caster\ClassStub.php: a class name
//! (or `Class::method`) shown with an ellipsis on its namespace and a link
//! to where the class is declared.
//!
//! The declaring file and line, and a method's signature, come from
//! [`crate::reflection`] (`register_class()`, `register_function()`).
//! The callable may be a `[class, method]` pair ([`with_method`]); a
//! closure, an invokable object or a function name, and
//! `wrapCallable()`, are not ported.
//!
//! Upstream: symfony/var-dumper Caster/ClassStub.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{PhpString, Value};

use super::{const_stub, exception_caster};
use crate::cloner::stub::{Kind, StubObject};
use crate::reflection::{self, ClassLocation, FunctionInfo};

/// `new ClassStub($identifier)`.
pub fn new(identifier: &str) -> Arc<StubObject> {
    build(identifier, None)
}

/// `new ClassStub($identifier, [$class, $method])`: the method's
/// signature is added to the identifier (or replaces its `()`), and the
/// link goes to the method, else to the class.
pub fn with_method(identifier: &str, class: &str, method: &str) -> Arc<StubObject> {
    build(identifier, Some((class, method)))
}

/// What `new \ReflectionMethod(...)`, else `new \ReflectionClass(...)`,
/// found.
enum Reflected {
    Method(FunctionInfo),
    Class(ClassLocation),
}

/// `ReflectionMethod`, else `ReflectionClass`, of `class` (and `method`);
/// `None` is the `ReflectionException`.
fn reflect(class: &str, method: Option<&str>) -> Option<Reflected> {
    method
        .and_then(|m| reflection::function(Some(class), m))
        .map(Reflected::Method)
        .or_else(|| reflection::class_location(class).map(Reflected::Class))
}

fn build(identifier: &str, callable: Option<(&str, &str)>) -> Arc<StubObject> {
    let mut stub = const_stub::stub(identifier, None);
    stub.class = Value::from("");
    let mut value = identifier.to_owned();

    let r = callable.map_or_else(
        || {
            identifier
                .find("::")
                .filter(|i| *i > 0)
                .or_else(|| identifier.find("->").filter(|i| *i > 0))
                .map_or_else(
                    || reflect(identifier, None),
                    |i| reflect(&identifier[..i], Some(&identifier[i + 2..])),
                )
        },
        |(class, method)| reflect(class, Some(method)),
    );

    if let Some(r) = &r {
        if identifier.contains("@anonymous\0") {
            value = anonymous_class_names(identifier);
        }
        if let (Some(_), Reflected::Method(function)) = (callable, r) {
            let signature = exception_caster::signature(function);
            match value.strip_suffix("()") {
                Some(head) => value = format!("{head}{signature}"),
                None => value.push_str(&signature),
            }
        }
    }

    // finally
    if let Some(i) = value.rfind('\\').filter(|i| *i > 0) {
        let len = i64::try_from(value.len() - i).unwrap_or(i64::MAX);
        stub.attr.insert("ellipsis", Value::Int(len));
        stub.attr.insert("ellipsis-type", Value::from("class"));
        stub.attr.insert("ellipsis-tail", Value::Int(1));
    }
    stub.value = Value::from(value.as_str());

    let location = match r {
        Some(Reflected::Method(function)) => function.location,
        Some(Reflected::Class(location)) => Some(location),
        None => None,
    };
    if let Some(location) = location {
        stub.attr.insert(
            "file",
            Value::String(PhpString::from(location.file.as_slice())),
        );
        stub.attr.insert("line", Value::Int(location.line));
    }
    StubObject::new(Kind::ClassStub, stub)
}

/// The `preg_replace_callback()` of the constructor: each declared
/// anonymous class name (`Parent@anonymous\0file.php:12$0`) becomes
/// `Parent@anonymous`. PHP names an anonymous class after its parent
/// class, else its first interface, else `class`: what upstream reads
/// back with `get_parent_class()` and `class_implements()`.
pub(crate) fn anonymous_class_names(identifier: &str) -> String {
    static ANONYMOUS: LazyLock<Option<Pcre>> = LazyLock::new(|| {
        Pcre::new(
            b"/[a-zA-Z_\\x7f-\\xff][\\\\a-zA-Z0-9_\\x7f-\\xff]*+@anonymous\\x00.*?\\.php(?:0x?|:[0-9]++\\$)?[0-9a-fA-F]++/",
        )
        .ok()
    });
    let Some(pattern) = ANONYMOUS.as_ref() else {
        return identifier.to_owned();
    };
    pattern
        .replace_callback(identifier.as_bytes(), |m| {
            let name = m[0].unwrap_or_default();
            let class = String::from_utf8_lossy(name);
            if reflection::class_location(&class).is_none() {
                return name.to_vec();
            }
            let parent = class.split("@anonymous").next().unwrap_or_default();
            format!("{parent}@anonymous").into_bytes()
        })
        .map_or_else(
            |_| identifier.to_owned(),
            |out| String::from_utf8_lossy(&out).into_owned(),
        )
}
