//! How `symfony-var-exporter` exports the metadata objects to the PHP file
//! of the cache warmer.
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::value::Object;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_var_exporter::Error as ExportError;
use symfony_var_exporter::deep_clone::{
    Build, Describe, Property, Restored, State, register_resolver,
};

use crate::mapping::objects::ClassMetadataObject;
use crate::mapping::serialization::{
    ATTRIBUTE_METADATA, CLASS_DISCRIMINATOR_MAPPING, CLASS_METADATA, class_metadata_of,
};

const PROPERTY_PATH: &str = "Symfony\\Component\\PropertyAccess\\PropertyPath";

/// The classes of the serializer's metadata objects; all their
/// properties are private.
const METADATA_CLASSES: [&str; 4] = [
    CLASS_METADATA,
    ATTRIBUTE_METADATA,
    CLASS_DISCRIMINATOR_MAPPING,
    PROPERTY_PATH,
];

/// Whether `value` is the default value of the property `name` of
/// `class` (`ClassMetadata` and `AttributeMetadata` give their
/// properties defaults; the others are constructor-promoted).
fn is_default(class: &str, name: &[u8], value: &Value) -> bool {
    let empty_array = matches!(value, Value::Array(array) if array.is_empty());
    if class.eq_ignore_ascii_case(CLASS_METADATA) {
        return match name {
            b"attributesMetadata" => empty_array,
            b"classDiscriminatorMapping" => value.is_null(),
            _ => false,
        };
    }
    if class.eq_ignore_ascii_case(ATTRIBUTE_METADATA) {
        return match name {
            b"groups" | b"normalizationContexts" | b"denormalizationContexts" => empty_array,
            b"maxDepth" | b"serializedName" | b"serializedPath" => value.is_null(),
            b"ignore" => matches!(value, Value::Bool(false)),
            _ => false,
        };
    }
    false
}

/// A property name as PHP mangles a private one (`"\0{class}\0{name}"`),
/// split into its scope and name; a plain name is in `class`'s scope.
fn unmangle<'a>(class: &'a str, key: &'a [u8]) -> (String, &'a [u8]) {
    if let [0, rest @ ..] = key
        && let Some(end) = rest.iter().position(|b| *b == 0)
    {
        let scope = String::from_utf8_lossy(&rest[..end]).into_owned();
        let scope = if scope == "*" {
            class.to_owned()
        } else {
            scope
        };
        return (scope, &rest[end + 1..]);
    }
    (class.to_owned(), key)
}

/// `"\0{class}\0{name}"`.
fn mangle(class: &str, name: &[u8]) -> Key {
    let mut bytes = Vec::with_capacity(class.len() + name.len() + 2);
    bytes.push(0);
    bytes.extend_from_slice(class.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(name);
    Key::Str(PhpString::from(bytes))
}

/// How `symfony-var-exporter` exports the serializer's metadata objects
/// (`ClassMetadata`, `AttributeMetadata`, `ClassDiscriminatorMapping`,
/// `PropertyPath`) and builds them back: the objects `unserialize()`
/// would make, a `ClassMetadata` read into a [`ClassMetadataObject`].
/// `ClassMetadata` and `AttributeMetadata` are exported from their
/// `__serialize()` arrays (they have no `__unserialize()`).
pub fn register_exported_classes() {
    static REGISTERED: Once = Once::new();
    REGISTERED.call_once(|| {
        register_resolver(Arc::new(|class: &str| {
            let class = METADATA_CLASSES
                .iter()
                .find(|c| c.eq_ignore_ascii_case(class))?;
            let describe: Describe = Arc::new(move |object: &Object| {
                let properties = object
                    .properties()
                    .iter()
                    .filter_map(|(key, value)| {
                        let bytes = key.bytes();
                        let (scope, name) = unmangle(class, &bytes);
                        (!is_default(class, name, value))
                            .then(|| Property::new(scope, Key::from_bytes(name), value.clone()))
                    })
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

/// The object `deepclone_from_array()` makes of a payload's properties.
fn build(class: &str, restored: Restored) -> Result<Object, ExportError> {
    let plain = class.eq_ignore_ascii_case(CLASS_METADATA)
        || class.eq_ignore_ascii_case(ATTRIBUTE_METADATA);
    let mut properties = PhpArray::new();
    match restored {
        Restored::Unserialize(array) => properties = array,
        Restored::Properties(list) => {
            for property in list {
                let name = property.name.bytes();
                let key = if plain {
                    property.name
                } else {
                    mangle(&property.scope, &name)
                };
                properties.insert(key, property.value);
            }
        }
    }
    let object: Object = Arc::new(GenericObject::new(class, properties));
    if !class.eq_ignore_ascii_case(CLASS_METADATA) {
        return Ok(object);
    }
    let metadata =
        class_metadata_of(&Value::Object(object)).map_err(|e| ExportError(e.to_string()))?;
    Ok(Arc::new(ClassMetadataObject::new(metadata)))
}
