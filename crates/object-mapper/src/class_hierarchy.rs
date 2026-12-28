//! Port of
//! Symfony\Component\ObjectMapper\ClassHierarchyTrait.php:
//! the properties of a class and its parents.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper ClassHierarchyTrait.php

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, Type};

use crate::php;

/// `getAllProperties()`: the properties of the class
/// and its parents (a parent's private ones included), the nearest
/// declaration of each name first.
pub fn get_all_properties(refl: &ClassInfo) -> Vec<PropertyInfo> {
    let mut properties = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut current = Some(refl.clone());
    while let Some(info) = current {
        for property in php::properties(&info) {
            if seen.contains(&property.name) {
                continue;
            }
            seen.push(property.name.clone());
            properties.push(property);
        }
        current = php::parent_info(&info);
    }
    properties
}

/// `getPropertyFromHierarchy()`.
pub fn get_property_from_hierarchy(refl: &ClassInfo, name: &str) -> Option<PropertyInfo> {
    let mut current = Some(refl.clone());
    while let Some(info) = current {
        if let Some(property) = php::property(&info, name) {
            return Some(property);
        }
        current = php::parent_info(&info);
    }
    None
}

/// `$property->getType()->getName()` of a `ReflectionNamedType`: `Foo` or
/// `?Foo`.
pub fn named_type(ty: &Type) -> Option<&Type> {
    match ty {
        Type::Named(_) => Some(ty),
        Type::Union(members) => match members.as_slice() {
            [Type::Named(null), member @ Type::Named(_)]
            | [member @ Type::Named(_), Type::Named(null)]
                if null == "null" =>
            {
                Some(member)
            }
            _ => None,
        },
        Type::Intersection(_) => None,
    }
}

/// `getPropertyClass()`: the class a property is typed with; `self` and
/// `parent` are those of the class that declares the property.
pub fn get_property_class(refl: &ClassInfo, name: &str) -> Option<String> {
    let property = get_property_from_hierarchy(refl, name)?;
    let ty = property.ty.as_ref().and_then(named_type)?;
    let Type::Named(class) = ty else { return None };
    if class.eq_ignore_ascii_case("self") {
        return Some(property.class);
    }
    if class.eq_ignore_ascii_case("parent") {
        let parent =
            php::class_info(&property.class).and_then(|info| info.parent().map(str::to_owned));
        return Some(parent.unwrap_or_else(|| class.clone()));
    }
    (!ty.is_builtin()).then(|| class.clone())
}
