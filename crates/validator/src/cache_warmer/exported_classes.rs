//! How a PHP cache file holds the validator's metadata objects.
//!
//! The objects are exported as `serialize()` sees them: their
//! `__serialize()` arrays, each property in the scope of the class that
//! declares it. A constraint's properties are taken to be public (PHP
//! gives a property its declaring class as scope when it is not public).
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_var_exporter::Error as ExportError;
use symfony_var_exporter::deep_clone::{
    Build, Describe, Property, Restored, State, register_resolver,
};

use crate::constraints::arguments::is_constraint_class;
use crate::mapping::factory::metadata_cache::ClassMetadataObject;
use crate::mapping::serialization::{CLASS_METADATA, GETTER_METADATA, PROPERTY_METADATA};

const GENERIC_METADATA: &str = "Symfony\\Component\\Validator\\Mapping\\GenericMetadata";
const MEMBER_METADATA: &str = "Symfony\\Component\\Validator\\Mapping\\MemberMetadata";
const STD_CLASS: &str = "stdClass";

/// The properties `ClassMetadata` declares (all private).
const CLASS_METADATA_PROPERTIES: [&str; 11] = [
    "name",
    "defaultGroup",
    "members",
    "properties",
    "getters",
    "groupSequence",
    "groupSequenceProvider",
    "groupProvider",
    "cascadingStrategy",
    "traversalStrategy",
    "reflClass",
];
/// The properties `MemberMetadata` declares (all private).
const MEMBER_METADATA_PROPERTIES: [&str; 4] = ["class", "name", "property", "reflMember"];
/// The properties `GenericMetadata` declares (all private).
const GENERIC_METADATA_PROPERTIES: [&str; 5] = [
    "constraints",
    "constraintsByGroup",
    "cascadingStrategy",
    "traversalStrategy",
    "autoMappingStrategy",
];

/// The scope of a property of a `__serialize()` array, as
/// `deepclone_to_array()` finds it: the first class from the object's own
/// up that declares it when it is not public, else `stdClass`.
fn scope(class: &str, name: &str) -> &'static str {
    let declares = |properties: &[&str]| properties.contains(&name);
    if class.eq_ignore_ascii_case(CLASS_METADATA) {
        if declares(&CLASS_METADATA_PROPERTIES) {
            return CLASS_METADATA;
        }
    } else if (class.eq_ignore_ascii_case(PROPERTY_METADATA)
        || class.eq_ignore_ascii_case(GETTER_METADATA))
        && declares(&MEMBER_METADATA_PROPERTIES)
    {
        return MEMBER_METADATA;
    }
    if !is_constraint_class(class) && declares(&GENERIC_METADATA_PROPERTIES) {
        return GENERIC_METADATA;
    }
    STD_CLASS
}

/// How `symfony-var-exporter` exports the validator's metadata objects
/// (`ClassMetadata`, `PropertyMetadata`, `GetterMetadata`) and
/// constraints, and builds them back: the objects `unserialize()` would
/// make, a `ClassMetadata` read into a [`ClassMetadataObject`].
pub fn register_exported_classes() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        register_resolver(Arc::new(|class: &str| {
            let known = [CLASS_METADATA, PROPERTY_METADATA, GETTER_METADATA]
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class))
                || is_constraint_class(class);
            if !known {
                return None;
            }
            let class = class.to_owned();
            let describe_class = class.clone();
            let describe: Describe = Arc::new(move |object: &Object| {
                let properties = object
                    .properties()
                    .iter()
                    .map(|(name, value)| {
                        let text = String::from_utf8_lossy(&name.bytes()).into_owned();
                        Property::new(scope(&describe_class, &text), name.clone(), value.clone())
                    })
                    .collect();
                Some(State::Properties {
                    properties,
                    wakeup: false,
                })
            });
            let build: Build = Arc::new(move |restored: Restored| build(&class, restored));
            Some((describe, build))
        }));
    });
}

/// The object `deepclone_from_array()` makes of a payload's properties.
fn build(class: &str, restored: Restored) -> Result<Object, ExportError> {
    let mut properties = PhpArray::new();
    match restored {
        Restored::Unserialize(array) => properties = array,
        Restored::Properties(list) => {
            for property in list {
                properties.insert(property.name, property.value);
            }
        }
    }
    let object: Object = Arc::new(GenericObject::new(class, properties));
    if !class.eq_ignore_ascii_case(CLASS_METADATA) {
        return Ok(object);
    }
    let metadata = ClassMetadataObject::metadata_of(&Value::Object(object))
        .map_err(|e| ExportError(e.to_string()))?;
    Ok(Arc::new(ClassMetadataObject(metadata)))
}
