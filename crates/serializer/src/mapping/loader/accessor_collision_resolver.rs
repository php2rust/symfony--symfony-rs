//! Port of Symfony\Component\Serializer\Mapping\Loader\AccessorCollisionResolverTrait.php:
//! which attribute an accessor or mutator method stands for, and whether
//! another property or accessor claims the same name.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Mapping/Loader/AccessorCollisionResolverTrait.php

use php2rs_compatibility_tools::value::reflection::{ClassInfo, MethodInfo, Type, Visibility};

use crate::attribute::NAMESPACE;
use crate::php::{self, attribute};

/// `lcfirst($string)`.
pub fn lcfirst(string: &str) -> String {
    let mut chars = string.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_lowercase().to_string() + chars.as_str()
    })
}

/// `ucfirst($string)`.
pub fn ucfirst(string: &str) -> String {
    let mut chars = string.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    })
}

/// `(string) $method->getReturnType()` is `void` or `never`.
fn returns_nothing(method: &MethodInfo) -> bool {
    matches!(&method.return_type, Some(Type::Named(n)) if n == "void" || n == "never")
}

/// `$method->getNumberOfRequiredParameters()`.
pub fn required_parameters(method: &MethodInfo) -> usize {
    method.number_of_required_parameters()
}

/// `$method->getNumberOfParameters()`.
pub const fn number_of_parameters(method: &MethodInfo) -> usize {
    method.parameters.len()
}

/// `$method->getAttributes(Ignore::class)` is not empty.
pub fn has_ignore(method: &MethodInfo) -> bool {
    attribute::get(&method.class)
        .method(&method.name)
        .iter()
        .any(|a| php::is_a(&a.name, &format!("{NAMESPACE}Ignore")))
}

/// `getAttributeNameFromAccessor($class, $method, $andMutator)`.
pub fn get_attribute_name_from_accessor(
    class: &ClassInfo,
    method: &MethodInfo,
    and_mutator: bool,
) -> Option<String> {
    let name = method.name.as_str();
    let bytes = name.as_bytes();
    let i = match bytes.first()? {
        b's' if and_mutator && name.starts_with("set") => 3,
        b'g' if name.starts_with("get") => 3,
        b'h' if name.starts_with("has") => 3,
        b'c' if name.starts_with("can") => 3,
        b'i' if name.starts_with("is") => 2,
        _ => return None,
    };
    // ctype_lower check to find out if method looks like accessor but actually is not, e.g. hash, cancel
    if bytes.get(i).copied().unwrap_or(b'a').is_ascii_lowercase()
        || (!and_mutator && method.is_static())
    {
        return None;
    }
    let not_accessor = if bytes[0] == b's' {
        number_of_parameters(method) == 0
    } else {
        required_parameters(method) > 0 || returns_nothing(method)
    };
    if not_accessor {
        return None;
    }
    let attribute_name = &name[i..];
    if class.has_property(attribute_name) {
        Some(attribute_name.to_owned())
    } else {
        Some(lcfirst(attribute_name))
    }
}

/// `$class->hasProperty($name)`: a declared property, a parent's private
/// one included (its objects hold it).
fn has_property(class: &ClassInfo, name: &str) -> bool {
    class.has_property(name)
        || class
            .parent_private_properties
            .iter()
            .any(|p| p.name == name)
}

/// `hasPropertyForAccessor($class, $propName)`: the class or one of its
/// parents declares the property.
pub fn has_property_for_accessor(class: &ClassInfo, prop_name: &str) -> bool {
    if has_property(class, prop_name) {
        return true;
    }
    class
        .parents
        .iter()
        .filter_map(|parent| php::class_info(parent))
        .any(|parent| has_property(&parent, prop_name))
}

/// `hasPublicPropertyForAccessor($class, $propName)`.
pub fn has_public_property_for_accessor(class: &ClassInfo, prop_name: &str) -> bool {
    class
        .get_property(prop_name)
        .is_some_and(|p| p.visibility == Visibility::Public)
}

/// `hasAttributeNameCollision($class, $attributeName, $methodName)`.
pub fn has_attribute_name_collision(
    class: &ClassInfo,
    attribute_name: &str,
    method_name: &str,
) -> bool {
    if has_property_for_accessor(class, attribute_name) {
        return true;
    }
    if let Some(candidate) = class.get_method(attribute_name)
        && candidate.name != method_name
        && is_readable_accessor_method(candidate)
    {
        return true;
    }
    let uc_attribute_name = ucfirst(attribute_name);
    for prefix in ["get", "is", "has", "can"] {
        let candidate_name = format!("{prefix}{uc_attribute_name}");
        if candidate_name == method_name {
            continue;
        }
        let Some(candidate) = class.get_method(&candidate_name) else {
            continue;
        };
        if is_readable_accessor_method(candidate) {
            return true;
        }
    }
    false
}

/// `isReadableAccessorMethod($method)`.
pub fn is_readable_accessor_method(method: &MethodInfo) -> bool {
    method.visibility == Visibility::Public
        && !method.is_static()
        && !has_ignore(method)
        && required_parameters(method) == 0
        && !returns_nothing(method)
}

/// `$method->getDeclaringClass()`: the description of the class that
/// declares `method`.
pub fn declaring_class(class: &ClassInfo, method: &MethodInfo) -> ClassInfo {
    if method.class.eq_ignore_ascii_case(&class.name) || method.class.is_empty() {
        return class.clone();
    }
    php::class_info(&method.class).unwrap_or_else(|| class.clone())
}
