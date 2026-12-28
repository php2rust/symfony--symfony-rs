//! `serialize()` and `unserialize()` of the mapping metadata: the
//! `__serialize()` of `ClassMetadata` and `AttributeMetadata` (a list of
//! named entries), and the private properties of
//! `ClassDiscriminatorMapping` and of the `PropertyPath` of a serialized
//! path, as PHP writes an object without `__serialize()`. The bytes are
//! PHP's (checked on a recorded string in the `ClassMetadata` tests), except
//! that the Rust `PropertyPath` has no `elementPositions` property.
//!
//! A PSR-6 pool keeps a [`ClassMetadataObject`]: a PHP object of class
//! `ClassMetadata` with those properties, whose deep copy (what an
//! `ArrayAdapter` keeps) is a copy of the metadata. A pool that gives back
//! the object `unserialize()` made is read with [`class_metadata_of`], as
//! upstream's `__unserialize()` reads it.
//!
//! The `__serialize()`/`__unserialize()` methods of
//! Mapping/{Class,Attribute}Metadata.php, gathered here.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::deep_clone::{DeepCloner, NotInstantiable};
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::serialize::{Classes, Unserializer, serialize};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, PhpString, Value};
use symfony_property_access::PropertyPath;

use crate::exception::Error;
use crate::mapping::{AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata};

/// `ClassMetadata`'s class.
pub const CLASS_METADATA: &str = "Symfony\\Component\\Serializer\\Mapping\\ClassMetadata";
/// `AttributeMetadata`'s class.
pub const ATTRIBUTE_METADATA: &str = "Symfony\\Component\\Serializer\\Mapping\\AttributeMetadata";
/// `ClassDiscriminatorMapping`'s class.
pub const CLASS_DISCRIMINATOR_MAPPING: &str =
    "Symfony\\Component\\Serializer\\Mapping\\ClassDiscriminatorMapping";
/// `PropertyPath`'s class.
const PROPERTY_PATH: &str = "Symfony\\Component\\PropertyAccess\\PropertyPath";

/// The name PHP gives the private property `name` of `class` in
/// serialized data: `"\0{class}\0{name}"`.
fn private(class: &str, name: &str) -> Key {
    let mut bytes = Vec::with_capacity(class.len() + name.len() + 2);
    bytes.push(0);
    bytes.extend_from_slice(class.as_bytes());
    bytes.push(0);
    bytes.extend_from_slice(name.as_bytes());
    Key::Str(PhpString::from(bytes))
}

/// A key as a string.
fn key_string(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

fn strings<'a>(values: impl IntoIterator<Item = &'a str>) -> Value {
    Value::from(PhpArray::list(values.into_iter().map(Value::from)))
}

fn option_string(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

fn mapping_value(mapping: &ClassDiscriminatorMapping) -> Value {
    let mut properties = PhpArray::new();
    let class = CLASS_DISCRIMINATOR_MAPPING;
    properties.insert(
        private(class, "typeProperty"),
        Value::from(mapping.get_type_property()),
    );
    let mut types = PhpArray::new();
    for (ty, mapped) in mapping.get_types_mapping() {
        types.insert(ty.as_str(), Value::from(mapped.as_str()));
    }
    properties.insert(private(class, "typesMapping"), Value::Array(types));
    properties.insert(
        private(class, "defaultType"),
        option_string(mapping.get_default_type()),
    );
    Value::new_object(GenericObject::new(class, properties))
}

fn property_path_value(path: &PropertyPath) -> Value {
    let mut properties = PhpArray::new();
    for (key, value) in path.properties().iter() {
        let name = key_string(key);
        properties.insert(private(PROPERTY_PATH, &name), value.clone());
    }
    Value::new_object(GenericObject::new(PROPERTY_PATH, properties))
}

fn attribute_value(metadata: &AttributeMetadata) -> Value {
    let mut properties = PhpArray::new();
    properties.insert("name", Value::from(metadata.name.as_str()));
    properties.insert(
        "groups",
        strings(metadata.groups.iter().map(String::as_str)),
    );
    properties.insert(
        "maxDepth",
        metadata.max_depth.map_or(Value::Null, Value::Int),
    );
    let mut names = PhpArray::new();
    for (group, name) in &metadata.serialized_names {
        names.insert(group.as_str(), Value::from(name.as_str()));
    }
    properties.insert("serializedNames", Value::Array(names));
    let mut paths = PhpArray::new();
    for (group, path) in &metadata.serialized_paths {
        paths.insert(group.as_str(), property_path_value(path));
    }
    properties.insert("serializedPaths", Value::Array(paths));
    properties.insert("ignore", Value::Bool(metadata.ignore));
    properties.insert(
        "normalizationContexts",
        Value::Array(metadata.normalization_contexts.clone()),
    );
    properties.insert(
        "denormalizationContexts",
        Value::Array(metadata.denormalization_contexts.clone()),
    );
    Value::new_object(GenericObject::new(ATTRIBUTE_METADATA, properties))
}

/// The entries of `ClassMetadata::__serialize()`.
fn class_properties(metadata: &ClassMetadata) -> PhpArray {
    let mut attributes = PhpArray::new();
    for attribute in &metadata.attributes_metadata {
        attributes.insert(attribute.name.as_str(), attribute_value(attribute));
    }
    let mut properties = PhpArray::new();
    properties.insert("name", Value::from(metadata.name.as_str()));
    properties.insert("attributesMetadata", Value::Array(attributes));
    properties.insert(
        "classDiscriminatorMapping",
        metadata
            .class_discriminator_mapping
            .as_ref()
            .map_or(Value::Null, mapping_value),
    );
    properties
}

/// `serialize($classMetadata)`.
pub fn serialize_class_metadata(metadata: &ClassMetadata) -> PhpString {
    serialize(&ClassMetadataObject::value(metadata.clone()))
}

/// `serialize($attributeMetadata)`.
pub fn serialize_attribute_metadata(metadata: &AttributeMetadata) -> PhpString {
    serialize(&attribute_value(metadata))
}

/// `unserialize($data)` with the metadata classes allowed.
fn unserialize_value(data: &[u8]) -> Result<Value, Error> {
    let mut classes = Classes::new();
    for class in [
        CLASS_METADATA,
        ATTRIBUTE_METADATA,
        CLASS_DISCRIMINATOR_MAPPING,
        PROPERTY_PATH,
    ] {
        classes.allow(class);
    }
    let constants = Registry::empty();
    Unserializer::new(&classes, &constants)
        .unserialize(data)
        .map_err(Error::php)?
        .ok_or_else(|| Error::invalid_argument("unserialize(): the data is not a serialized value"))
}

/// `unserialize($data)` of serialized class metadata.
///
/// # Errors
///
/// Data that is not serialized class metadata.
pub fn unserialize_class_metadata(data: &[u8]) -> Result<ClassMetadata, Error> {
    class_metadata_of(&unserialize_value(data)?)
}

/// `unserialize($data)` of serialized attribute metadata.
///
/// # Errors
///
/// Data that is not serialized attribute metadata.
pub fn unserialize_attribute_metadata(data: &[u8]) -> Result<AttributeMetadata, Error> {
    attribute_of(&unserialize_value(data)?)
}

fn invalid(what: &str, value: &Value) -> Error {
    Error::invalid_argument(format!(
        "Expected {what}, \"{}\" given.",
        value.debug_type()
    ))
}

fn object_of<'a>(value: &'a Value, class: &str, what: &str) -> Result<&'a Object, Error> {
    match value {
        Value::Object(object) if object.class().eq_ignore_ascii_case(class) => Ok(object),
        other => Err(invalid(what, other)),
    }
}

fn string_of(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

fn get<'a>(properties: &'a PhpArray, key: &Key) -> Option<&'a Value> {
    properties.get(key).filter(|v| !matches!(v, Value::Null))
}

fn mapping_of(value: &Value) -> Result<ClassDiscriminatorMapping, Error> {
    let properties = object_of(
        value,
        CLASS_DISCRIMINATOR_MAPPING,
        "a class discriminator mapping",
    )?
    .properties();
    let class = CLASS_DISCRIMINATOR_MAPPING;
    let mut types = Vec::new();
    if let Some(Value::Array(mapping)) = get(&properties, &private(class, "typesMapping")) {
        for (ty, mapped) in mapping.iter() {
            types.push((key_string(ty), string_of(Some(mapped)).unwrap_or_default()));
        }
    }
    let type_property =
        string_of(get(&properties, &private(class, "typeProperty"))).unwrap_or_default();
    let default_type = string_of(get(&properties, &private(class, "defaultType")));
    Ok(ClassDiscriminatorMapping::new(
        &type_property,
        types,
        default_type,
    ))
}

fn property_path_of(value: &Value) -> Result<PropertyPath, Error> {
    if let Value::Object(object) = value
        && let Some(path) = object.downcast_ref::<PropertyPath>()
    {
        return Ok(path.clone());
    }
    let properties = object_of(value, PROPERTY_PATH, "a property path")?.properties();
    let path =
        string_of(get(&properties, &private(PROPERTY_PATH, "pathAsString"))).unwrap_or_default();
    PropertyPath::new(&path).map_err(|e| Error::invalid_argument(e.to_string()))
}

fn attribute_of(value: &Value) -> Result<AttributeMetadata, Error> {
    let properties = object_of(value, ATTRIBUTE_METADATA, "attribute metadata")?.properties();
    let entry = |name: &str| get(&properties, &Key::from(name));
    // `$data['name'] instanceof \Stringable`: the unserialized object is
    // not one of the metadata classes, so no `__toString()` can run
    if let Some(Value::Object(_)) = entry("name") {
        return Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
            "BadMethodCallException",
            format!("Cannot unserialize {ATTRIBUTE_METADATA}"),
            0,
        )));
    }
    let mut metadata = AttributeMetadata::new(&string_of(entry("name")).unwrap_or_default());
    if let Some(Value::Array(groups)) = entry("groups") {
        metadata.groups = groups.values().filter_map(|g| string_of(Some(g))).collect();
    }
    metadata.max_depth = match entry("maxDepth") {
        Some(Value::Int(depth)) => Some(*depth),
        _ => None,
    };
    // a cache warmed before the names and paths became per-group holds the single-value keys
    if properties.contains_key(&Key::from("serializedName")) {
        metadata.set_serialized_name(string_of(entry("serializedName")));
        metadata.set_serialized_path(entry("serializedPath").map(property_path_of).transpose()?);
    } else {
        if let Some(Value::Array(names)) = entry("serializedNames") {
            metadata.serialized_names = names
                .iter()
                .filter_map(|(group, name)| Some((key_string(group), string_of(Some(name))?)))
                .collect();
        }
        if let Some(Value::Array(paths)) = entry("serializedPaths") {
            metadata.serialized_paths = paths
                .iter()
                .map(|(group, path)| Ok((key_string(group), property_path_of(path)?)))
                .collect::<Result<_, Error>>()?;
        }
    }
    metadata.ignore = matches!(entry("ignore"), Some(Value::Bool(true)));
    if let Some(Value::Array(contexts)) = entry("normalizationContexts") {
        metadata.normalization_contexts = contexts.clone();
    }
    if let Some(Value::Array(contexts)) = entry("denormalizationContexts") {
        metadata.denormalization_contexts = contexts.clone();
    }
    Ok(metadata)
}

/// The class metadata a pool gave back: a [`ClassMetadataObject`], or the
/// object `unserialize()` made of one (upstream's `__unserialize()`).
///
/// # Errors
///
/// A value that is not class metadata.
pub fn class_metadata_of(value: &Value) -> Result<ClassMetadata, Error> {
    if let Value::Object(object) = value
        && let Some(object) = object.downcast_ref::<ClassMetadataObject>()
    {
        return Ok(object.0.clone());
    }
    let properties = object_of(value, CLASS_METADATA, "class metadata")?.properties();
    let entry = |name: &str| get(&properties, &Key::from(name));
    let mapping = entry("classDiscriminatorMapping")
        .map(mapping_of)
        .transpose()?;
    let mut metadata = ClassMetadata::new(&string_of(entry("name")).unwrap_or_default(), mapping);
    if let Some(Value::Array(attributes)) = entry("attributesMetadata") {
        for attribute in attributes.values() {
            metadata.attributes_metadata.push(attribute_of(attribute)?);
        }
    }
    Ok(metadata)
}

/// A `ClassMetadata` as the PHP object a pool holds.
#[derive(Debug, Clone)]
pub struct ClassMetadataObject(pub ClassMetadata);

impl ClassMetadataObject {
    /// The metadata as a PHP value.
    pub fn value(metadata: ClassMetadata) -> Value {
        Value::new_object(Self(metadata))
    }
}

impl PhpObject for ClassMetadataObject {
    fn class(&self) -> &str {
        CLASS_METADATA
    }

    /// The entries of upstream's `__serialize()`.
    fn properties(&self) -> PhpArray {
        class_properties(&self.0)
    }

    fn deep_clone(&self, cloner: &mut DeepCloner) -> Result<Object, NotInstantiable> {
        let _ = cloner;
        Ok(Arc::new(self.clone()))
    }
}
