//! Port of Symfony\Component\DependencyInjection\Compiler\LazyTagAttributesTrait.php:
//! resolves the attributes of a tag that are computed from the class that
//! has the tag.
//!
//! The attributes are `[$closure]` (a closure, wrapped so that
//! `addTag()` takes it) or a `[class-string, method]` callable. The value
//! of a static method comes from the class metadata
//! ([`MethodMetadata::returns`](crate::class_metadata::MethodMetadata::returns)
//! or its Rust implementation).
//!
//! Upstream: symfony/dependency-injection Compiler/LazyTagAttributesTrait.php

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::autowire_required_methods_pass::class_methods;
use crate::class_metadata::{ClassMetadata, ClassRegistry};
use crate::closure::Closure;
use crate::exception::{Error, ErrorKind, Result};
use crate::service_creator::ServiceCreator;

/// The two forms of lazy attributes.
enum Lazy<'a> {
    Closure(&'a Closure),
    Method(String, String),
}

fn text(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    }
}

fn lazy_of<'a>(classes: &ClassRegistry, attributes: &'a PhpArray) -> Option<Lazy<'a>> {
    if !attributes.is_list() {
        return None;
    }
    let first = attributes.get(&Key::Int(0))?;
    match attributes.len() {
        1 => Closure::from_value(first).map(Lazy::Closure),
        2 => {
            let class = text(Some(first))?;
            let method = text(attributes.get(&Key::Int(1)))?;
            classes.class(&class).map(|_| Lazy::Method(class, method))
        }
        _ => None,
    }
}

/// `isLazyTagAttributes($attributes)`.
pub(crate) fn is_lazy_tag_attributes(classes: &ClassRegistry, attributes: &PhpArray) -> bool {
    lazy_of(classes, attributes).is_some()
}

fn php_error(message: String) -> Error {
    Error::new(ErrorKind::Other("Error".to_string()), message)
}

/// `$class::$method()`.
fn call_static(
    creator: &ServiceCreator,
    class: &ClassMetadata,
    declaring: &str,
    method: &crate::class_metadata::MethodMetadata,
) -> Result<Value> {
    if !method.is_static {
        return Err(php_error(format!(
            "Non-static method {declaring}::{}() cannot be called statically",
            method.name
        )));
    }
    if method.is_abstract {
        return Err(php_error(format!(
            "Cannot call abstract method {declaring}::{}()",
            method.name
        )));
    }
    match &method.returns {
        Some(value) => Ok(value.clone()),
        None => creator.call_static(&class.name, &method.name, &PhpArray::new()),
    }
}

/// `resolveTagAttributes($attributes, $class, $tag, $declaredOn)`:
/// `declared_on` (an interface or a method) is for the messages.
pub(crate) fn resolve_tag_attributes(
    creator: &ServiceCreator,
    attributes: &PhpArray,
    class: &str,
    tag: &str,
    declared_on: &str,
) -> Result<PhpArray> {
    let classes = creator.class_registry();
    let (resolved, source) = match lazy_of(classes, attributes) {
        None => return Ok(attributes.clone()),
        Some(Lazy::Closure(closure)) => (
            closure.invoke(&[Value::from(class)])?,
            format!("The closure passed to the \"{tag}\" tag of \"{declared_on}\""),
        ),
        Some(Lazy::Method(declaring_class, method)) => {
            if !classes.is_a(class, &declaring_class) {
                return Err(Error::invalid_argument(format!(
                    "Cannot tag \"{class}\" through \"{declaring_class}::{method}()\" because it is not a subtype of \"{declaring_class}\"."
                )));
            }
            let found = classes
                .class(class)
                .and_then(|c| classes.find_method(&c, &method).map(|m| (c, m)));
            let Some((metadata, (declaring, found))) = found else {
                return Err(Error::invalid_argument(format!(
                    "Cannot tag \"{class}\" through \"{declaring_class}::{method}()\" because that method does not exist."
                )));
            };
            (
                call_static(creator, &metadata, &declaring, &found)?,
                format!(
                    "The \"{declaring_class}::{method}()\" method computing the \"{tag}\" tag attributes"
                ),
            )
        }
    };
    match resolved {
        Value::Array(resolved) => Ok(resolved),
        other => Err(Error::invalid_argument(format!(
            "{source} must return an array of attributes, \"{}\" returned.",
            other.debug_type()
        ))),
    }
}

/// `$r->isAbstract()`: declared abstract, or with an abstract method (an
/// interface with methods).
pub(crate) fn is_abstract(classes: &ClassRegistry, r: &ClassMetadata) -> bool {
    r.is_abstract
        || r.is_interface() && !class_methods(classes, r).is_empty()
        || r.methods.iter().any(|m| m.is_abstract)
}

/// `canComputeTagAttributes($r, $attributes)`: whether lazy attributes can
/// be computed for a class. A closure cannot run on an abstract class or an
/// interface, and a method cannot when it is abstract there.
pub(crate) fn can_compute_tag_attributes(
    classes: &ClassRegistry,
    r: &ClassMetadata,
    attributes: &PhpArray,
) -> bool {
    if r.is_interface() {
        return false;
    }
    match lazy_of(classes, attributes) {
        Some(Lazy::Closure(_)) => !is_abstract(classes, r),
        Some(Lazy::Method(_, method)) => classes
            .find_method(r, &method)
            .is_none_or(|(_, m)| !m.is_abstract),
        None => true,
    }
}
