//! Port of Symfony\Component\Serializer\Attribute\*.php: the attributes
//! that configure (de)normalization (`#[Groups]`, `#[SerializedName]`,
//! ...). Each is built from its constructor's arguments, with the
//! constructor's checks; [`SerializerAttribute::new_instance`] builds one
//! from a declared [`crate::php::attribute::Attribute`], as
//! `ReflectionAttribute::newInstance()` does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Attribute/Context.php Attribute/DiscriminatorMap.php Attribute/ExtendsSerializationFor.php Attribute/Groups.php Attribute/Ignore.php Attribute/MaxDepth.php Attribute/SerializedName.php Attribute/SerializedPath.php

use php_value::{Key, PhpArray, Value};
use symfony_property_access::PropertyPath;

use crate::exception::Error;
use crate::php::attribute::{self, Attribute};
use crate::{Result, php};

/// The namespace of the attribute classes.
pub const NAMESPACE: &str = "Symfony\\Component\\Serializer\\Attribute\\";

/// `#[Context]`.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_field_names,
    reason = "the fields keep the names of the attribute's properties"
)]
pub struct Context {
    pub context: PhpArray,
    pub normalization_context: PhpArray,
    pub denormalization_context: PhpArray,
    pub groups: Vec<String>,
}

fn array_value(value: &Value) -> PhpArray {
    match value {
        Value::Array(array) => array.clone(),
        _ => PhpArray::new(),
    }
}

/// `(array) $value` of a `string|array` argument.
fn string_or_array(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(array) => array.values().cloned().collect(),
        other => vec![other.clone()],
    }
}

impl Context {
    /// `new Context($context, $normalizationContext,
    /// $denormalizationContext, $groups)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when no context is given or a group is
    /// not a string.
    pub fn new(
        context: PhpArray,
        normalization_context: PhpArray,
        denormalization_context: PhpArray,
        groups: &Value,
    ) -> Result<Self> {
        let class = format!("{NAMESPACE}Context");
        if context.is_empty()
            && normalization_context.is_empty()
            && denormalization_context.is_empty()
        {
            return Err(Error::invalid_argument(format!(
                "At least one of the \"context\", \"normalizationContext\", or \"denormalizationContext\" options must be provided as a non-empty array to \"{class}\"."
            )));
        }
        let mut names = Vec::new();
        for group in string_or_array(groups) {
            let Value::String(group) = group else {
                return Err(Error::invalid_argument(format!(
                    "Parameter \"groups\" given to \"{class}\" must be a string or an array of strings, \"{}\" given.",
                    group.debug_type()
                )));
            };
            names.push(group.to_string_lossy().into_owned());
        }
        Ok(Self {
            context,
            normalization_context,
            denormalization_context,
            groups: names,
        })
    }
}

/// `#[DiscriminatorMap]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscriminatorMap {
    pub type_property: String,
    /// type => class.
    pub mapping: Vec<(String, String)>,
    pub default_type: Option<String>,
}

impl DiscriminatorMap {
    /// `new DiscriminatorMap($typeProperty, $mapping, $defaultType)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty type property or mapping,
    /// or a default type that is not mapped.
    pub fn new(
        type_property: &str,
        mapping: &PhpArray,
        default_type: Option<&str>,
    ) -> Result<Self> {
        let class = format!("{NAMESPACE}DiscriminatorMap");
        if type_property.is_empty() || type_property == "0" {
            return Err(Error::invalid_argument(format!(
                "Parameter \"typeProperty\" given to \"{class}\" cannot be empty."
            )));
        }
        if mapping.is_empty() {
            return Err(Error::invalid_argument(format!(
                "Parameter \"mapping\" given to \"{class}\" cannot be empty."
            )));
        }
        if let Some(default_type) = default_type
            && !mapping.contains_key(&Key::from(default_type))
        {
            return Err(Error::invalid_argument(format!(
                "Default type \"{default_type}\" given to \"{class}\" must be present in \"mapping\" types."
            )));
        }
        Ok(Self {
            type_property: type_property.to_owned(),
            mapping: mapping
                .iter()
                .map(|(k, v)| {
                    (
                        key_string(k),
                        v.to_php_string()
                            .map_or_default(|s| s.to_string_lossy().into_owned()),
                    )
                })
                .collect(),
            default_type: default_type.map(str::to_owned),
        })
    }
}

/// An array key as PHP's string conversion writes it.
pub(crate) fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

/// `#[ExtendsSerializationFor]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtendsSerializationFor {
    pub class: String,
}

/// `#[Groups]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Groups {
    pub groups: Vec<String>,
}

impl Groups {
    /// `new Groups($groups)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for no group, or a group that is not a
    /// non-empty string.
    pub fn new(groups: &Value) -> Result<Self> {
        let class = format!("{NAMESPACE}Groups");
        let values = string_or_array(groups);
        if values.is_empty() {
            return Err(Error::invalid_argument(format!(
                "Parameter given to \"{class}\" cannot be empty."
            )));
        }
        let mut names = Vec::new();
        for group in values {
            match group {
                Value::String(s) if !s.as_bytes().is_empty() => {
                    names.push(s.to_string_lossy().into_owned());
                }
                _ => {
                    return Err(Error::invalid_argument(format!(
                        "Parameter given to \"{class}\" must be a string or an array of non-empty strings."
                    )));
                }
            }
        }
        Ok(Self { groups: names })
    }
}

/// `#[MaxDepth]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxDepth {
    pub max_depth: i64,
}

impl MaxDepth {
    /// `new MaxDepth($maxDepth)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a depth that is not positive.
    pub fn new(max_depth: i64) -> Result<Self> {
        if max_depth <= 0 {
            return Err(Error::invalid_argument(format!(
                "Parameter given to \"{NAMESPACE}MaxDepth\" must be a positive integer."
            )));
        }
        Ok(Self { max_depth })
    }
}

/// `#[SerializedName]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerializedName {
    pub serialized_name: String,
}

impl SerializedName {
    /// `new SerializedName($serializedName)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name.
    pub fn new(serialized_name: &str) -> Result<Self> {
        if serialized_name.is_empty() {
            return Err(Error::invalid_argument(format!(
                "Parameter given to \"{NAMESPACE}SerializedName\" must be a non-empty string."
            )));
        }
        Ok(Self {
            serialized_name: serialized_name.to_owned(),
        })
    }
}

/// `#[SerializedPath]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerializedPath {
    pub serialized_path: PropertyPath,
}

impl SerializedPath {
    /// `new SerializedPath($serializedPath)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a path that is not a valid property
    /// path.
    pub fn new(serialized_path: &str) -> Result<Self> {
        PropertyPath::new(serialized_path)
            .map(|serialized_path| Self { serialized_path })
            .map_err(|_| {
                Error::invalid_argument(format!(
                    "Parameter given to \"{NAMESPACE}SerializedPath\" must be a valid property path."
                ))
            })
    }
}

/// An instance of one of the component's attribute classes.
#[derive(Debug, Clone, PartialEq)]
pub enum SerializerAttribute {
    Context(Context),
    DiscriminatorMap(DiscriminatorMap),
    ExtendsSerializationFor(ExtendsSerializationFor),
    Groups(Groups),
    Ignore,
    MaxDepth(MaxDepth),
    SerializedName(SerializedName),
    SerializedPath(SerializedPath),
}

/// The short names of the attribute classes.
const KNOWN: [&str; 8] = [
    "Context",
    "DiscriminatorMap",
    "ExtendsSerializationFor",
    "Groups",
    "Ignore",
    "MaxDepth",
    "SerializedName",
    "SerializedPath",
];

fn string_argument(values: &[Value], index: usize) -> String {
    values
        .get(index)
        .and_then(Value::to_php_string)
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

impl SerializerAttribute {
    /// The component's attribute class that `class` is or extends
    /// (short name), if any.
    pub fn known_class(class: &str) -> Option<&'static str> {
        KNOWN
            .into_iter()
            .find(|short| php::is_a(class, &format!("{NAMESPACE}{short}")))
    }

    /// `ReflectionAttribute::newInstance()` for an attribute of one of the
    /// component's classes; `None` for another class.
    ///
    /// # Errors
    ///
    /// What the constructor throws, and PHP's argument errors.
    pub fn new_instance(declared: &Attribute) -> Option<Result<Self>> {
        let short = Self::known_class(&declared.name)?;
        // A user subclass with its own constructor passes its own
        // arguments to the component's constructor.
        if let Some(constructor) = attribute::constructor(&declared.name) {
            let arguments = match constructor(&declared.arguments) {
                Ok(arguments) => arguments,
                Err(thrown) => return Some(Err(Error::php(thrown))),
            };
            return Some(Self::build(
                short,
                &format!("{NAMESPACE}{short}"),
                &arguments,
            ));
        }
        Some(Self::build(short, &declared.name, &declared.arguments))
    }

    fn build(short: &str, class: &str, arguments: &PhpArray) -> Result<Self> {
        let empty = || Some(Value::Array(PhpArray::new()));
        let bind = |parameters: &[attribute::AttributeParameter]| {
            attribute::bind(class, parameters, arguments).map_err(Error::php)
        };
        Ok(match short {
            "Context" => {
                let v = bind(&[
                    ("context", "array", empty()),
                    ("normalizationContext", "array", empty()),
                    ("denormalizationContext", "array", empty()),
                    ("groups", "string|array", empty()),
                ])?;
                Self::Context(Context::new(
                    array_value(&v[0]),
                    array_value(&v[1]),
                    array_value(&v[2]),
                    &v[3],
                )?)
            }
            "DiscriminatorMap" => {
                let v = bind(&[
                    ("typeProperty", "string", None),
                    ("mapping", "array", None),
                    ("defaultType", "?string", Some(Value::Null)),
                ])?;
                let default_type = match &v[2] {
                    Value::Null => None,
                    other => other
                        .to_php_string()
                        .map(|s| s.to_string_lossy().into_owned()),
                };
                Self::DiscriminatorMap(DiscriminatorMap::new(
                    &string_argument(&v, 0),
                    &array_value(&v[1]),
                    default_type.as_deref(),
                )?)
            }
            "ExtendsSerializationFor" => {
                let v = bind(&[("class", "string", None)])?;
                Self::ExtendsSerializationFor(ExtendsSerializationFor {
                    class: string_argument(&v, 0),
                })
            }
            "Groups" => {
                let v = bind(&[("groups", "string|array", None)])?;
                Self::Groups(Groups::new(&v[0])?)
            }
            "Ignore" => {
                bind(&[])?;
                Self::Ignore
            }
            "MaxDepth" => {
                let v = bind(&[("maxDepth", "int", None)])?;
                let depth = match v[0] {
                    Value::Int(i) => i,
                    _ => 0,
                };
                Self::MaxDepth(MaxDepth::new(depth)?)
            }
            "SerializedName" => {
                let v = bind(&[("serializedName", "string", None)])?;
                Self::SerializedName(SerializedName::new(&string_argument(&v, 0))?)
            }
            _ => {
                let v = bind(&[("serializedPath", "string", None)])?;
                Self::SerializedPath(SerializedPath::new(&string_argument(&v, 0))?)
            }
        })
    }
}
