//! Declares entities for the Symfony components. An entity is declared in
//! persistence's class registry, and its method bodies in the ORM; the
//! validator, the property accessor and the forms read type-info's class
//! table. PHP has one reflection for all of them, so [`declare`] copies
//! the declaration: properties, methods, parents and interfaces. An interface
//! that the class table does not have is declared there too. A form
//! also makes new entities and clones them with the ORM.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::reflection::{
    Binding, ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyKind, Type, Visibility,
};
use php2rust_doctrine_orm::object::{EntityObject, construct, declare_unserialize};
use php2rust_doctrine_persistence::php_reflection::{self, ReflectionProperty};
use symfony_type_info::class_table;

use crate::collection_classes;

/// Declares the entity `class` and its parent classes in the class table.
/// A class that is there already keeps its declaration. The bodies of the
/// entity's methods must be registered with the ORM first.
///
/// `unserialize()` knows the class too: the session gives back the user of
/// an application. The collections that an entity has are declared too.
///
/// `false` when persistence's class registry has no class `class`.
pub fn declare(class: &str) -> bool {
    crate::form::clone_with_orm();
    collection_classes::declare();
    if php_reflection::class_info(class).is_some() {
        declare_unserialize(class);
    }
    describe(class).is_some()
}

/// The declaration in the class table, made when there is none.
fn describe(class: &str) -> Option<ClassInfo> {
    if let Some(entry) = class_table::get(class) {
        return Some(entry.info.clone());
    }
    let declared = php_reflection::class_info(class)?;
    let mut info = ClassInfo::new(declared.name());
    for interface in declared.interfaces() {
        add_interface(&mut info, interface);
    }
    if let Some(parent) = declared.parent() {
        info = match describe(parent) {
            Some(parent) => info.extends(&parent),
            None => info.extends_name(parent),
        };
    }
    for property in declared.properties() {
        if let Ok(property) = ReflectionProperty::new(declared.name(), property.name()) {
            info = info.property(described_property(&property));
        }
    }
    for method in declared.methods() {
        info = info.method(described_method(method));
    }
    for name in bodies(declared.name()) {
        if !info.has_method(&name) {
            info = info.method(undeclared_method(&name));
        }
    }
    class_table::declare_class(info.clone());
    let name = declared.name().to_owned();
    symfony_form::php::register_constructor(declared.name(), move |arguments| {
        construct(&name, arguments)
    });
    Some(info)
}

/// Adds `interface` and the interfaces that it extends.
fn add_interface(info: &mut ClassInfo, interface: &str) {
    let is_known = |known: &String| known.eq_ignore_ascii_case(interface);
    if info.interfaces.iter().any(is_known) {
        return;
    }
    info.interfaces.push(interface.to_owned());
    let declared = php_reflection::class_info(interface);
    let parents: Vec<&str> = declared
        .iter()
        .flat_map(|declared| declared.interfaces())
        .map(AsRef::as_ref)
        .collect();
    // In PHP the interface of a class always exists. The validator reads it.
    if !class_table::exists(interface) {
        class_table::declare_interface(interface, &parents);
    }
    for parent in parents {
        add_interface(info, parent);
    }
}

fn described_property(property: &ReflectionProperty) -> PropertyInfo {
    let mut info = PropertyInfo::new(property.get_name());
    info.visibility = if property.is_private() {
        Visibility::Private
    } else if property.is_protected() {
        Visibility::Protected
    } else {
        Visibility::Public
    };
    if property.is_static() {
        info.kind = PropertyKind::Static;
    } else if property.is_readonly() {
        info.kind = PropertyKind::Readonly;
    }
    info.ty = property.get_type().and_then(|ty| {
        let ty = match ty.get_name() {
            name if !ty.allows_null() || matches!(name, "mixed" | "null") => name.to_owned(),
            name => format!("{name}|null"),
        };
        Type::parse(&ty).ok()
    });
    info.default = property
        .has_default_value()
        .then(|| property.get_default_value());
    info
}

/// The registry has only the number of the required parameters.
fn described_method(method: &php_reflection::MethodInfo) -> MethodInfo {
    let mut info = MethodInfo::new(method.name());
    info.visibility = if method.is_private() {
        Visibility::Private
    } else if method.is_public() {
        Visibility::Public
    } else {
        Visibility::Protected
    };
    if method.is_static() {
        info.binding = Binding::Static;
    }
    for index in 0..method.get_number_of_required_parameters() {
        info = info.parameter(ParameterInfo::new(&format!("arg{index}")));
    }
    info
}

/// The names of the methods that have a body in the ORM.
fn bodies(class: &str) -> Vec<String> {
    EntityObject::object(class).map_or_else(Vec::new, |entity| entity.methods())
}

/// A method that has a body but no declaration. A mutator
/// (`ReflectionExtractor`'s prefixes `set`, `add` and `remove`) takes one
/// value: the property accessor calls no other mutator.
fn undeclared_method(name: &str) -> MethodInfo {
    let method = MethodInfo::new(name);
    let is_mutator = ["set", "add", "remove"].iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(|c: char| !c.is_ascii_lowercase()))
    });
    if is_mutator {
        method.parameter(ParameterInfo::new("value"))
    } else {
        method
    }
}
