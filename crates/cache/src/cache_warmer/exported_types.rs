//! How `symfony-var-exporter` exports `TypeInfo`'s types, so that a PHP
//! file can hold them (the types that `PropertyInfoCacheWarmer` warms up).
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_type_info::{Type, TypeIdentifier, TypeValue};
use symfony_var_exporter::Error;
use symfony_var_exporter::deep_clone::{
    Build, Describe, Property, Restored, State, register_enum, register_resolver,
};

/// Lets the exporter write [`TypeValue`]s, and build them back.
pub fn register_exported_types() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        register_enum(TypeIdentifier::CLASS, Arc::new(TypeIdentifier::php_case));
        register_resolver(Arc::new(|class: &str| {
            let class = Type::PHP_CLASSES
                .iter()
                .find(|c| c.eq_ignore_ascii_case(class))?;
            let describe: Describe = Arc::new(|object: &Object| {
                let value = Value::Object(Arc::clone(object));
                let properties = TypeValue::of(&value)?
                    .php_properties()
                    .into_iter()
                    .map(|(scope, name, value)| Property::new(scope, name, value))
                    .collect();
                Some(State::Properties {
                    properties,
                    wakeup: false,
                })
            });
            let build: Build = Arc::new(move |restored: Restored| build(class, restored));
            Some((describe, build))
        }));
    });
}

/// The type `deepclone_from_array()` makes of a payload's properties.
fn build(class: &str, restored: Restored) -> Result<Object, Error> {
    let mut properties = PhpArray::new();
    match restored {
        Restored::Unserialize(array) => properties = array,
        Restored::Properties(list) => {
            for property in list {
                properties.insert(property.name, property.value);
            }
        }
    }
    let property = |name: &str| properties.get(&Key::from(name)).cloned();
    let ty = Type::from_php_properties(class, &property).map_err(|e| Error(e.to_string()))?;
    Ok(Arc::new(TypeValue(ty)))
}
