//! Port of Symfony\Component\Serializer\Attribute\*.php: the attributes
//! that configure (de)normalization (`#[Groups]`, `#[SerializedName]`,
//! ...). Each is built from its constructor's arguments, with the
//! constructor's checks; [`SerializerAttribute::new_instance`] builds one
//! from a declared [`crate::php::attribute::Attribute`], as
//! `ReflectionAttribute::newInstance()` does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Attribute/Context.php Attribute/DiscriminatorMap.php Attribute/DiscriminatorMapType.php Attribute/ExtendsSerializationFor.php Attribute/Groups.php Attribute/Ignore.php Attribute/MaxDepth.php Attribute/SerializedName.php Attribute/SerializedPath.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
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
    /// `new DiscriminatorMap($typeProperty, $mapping, $defaultType)`: the
    /// mapping is checked by the loader, once the types that
    /// `#[DiscriminatorMapType]` contributes are in it.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty type property.
    pub fn new(
        type_property: &str,
        mapping: &PhpArray,
        default_type: Option<&str>,
    ) -> Result<Self> {
        if is_falsy(type_property) {
            return Err(Error::invalid_argument(format!(
                "Parameter \"typeProperty\" given to \"{NAMESPACE}DiscriminatorMap\" cannot be empty."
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

/// `!$string`.
fn is_falsy(string: &str) -> bool {
    string.is_empty() || string == "0"
}

/// `#[DiscriminatorMapType]`: the type under which a class adds itself to
/// the discriminator map that a parent class or interface declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscriminatorMapType {
    pub r#type: String,
    pub class: String,
}

impl DiscriminatorMapType {
    /// `new DiscriminatorMapType($type, $class)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty type or class.
    pub fn new(r#type: &str, class: &str) -> Result<Self> {
        for (parameter, value) in [("type", r#type), ("class", class)] {
            if is_falsy(value) {
                return Err(Error::invalid_argument(format!(
                    "Parameter \"{parameter}\" given to \"{NAMESPACE}DiscriminatorMapType\" cannot be empty."
                )));
            }
        }
        Ok(Self {
            r#type: r#type.to_owned(),
            class: class.to_owned(),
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

/// The `$groups` of `#[SerializedName]` and `#[SerializedPath]`, checked.
fn name_groups(short: &str, groups: &Value) -> Result<Vec<String>> {
    let values = string_or_array(groups);
    if values.is_empty() {
        return Err(Error::invalid_argument(format!(
            "Parameter \"groups\" given to \"{NAMESPACE}{short}\" must not be empty, omit it to apply to every group."
        )));
    }
    let mut names = Vec::new();
    for group in values {
        match group {
            Value::String(s) if !s.as_bytes().is_empty() => {
                names.push(s.to_string_lossy().into_owned());
            }
            other => {
                return Err(Error::invalid_argument(format!(
                    "Parameter \"groups\" given to \"{NAMESPACE}{short}\" must be a string or an array of non-empty strings, \"{}\" given.",
                    other.debug_type()
                )));
            }
        }
    }
    Ok(names)
}

/// `#[SerializedName]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerializedName {
    pub serialized_name: String,
    pub groups: Vec<String>,
}

impl SerializedName {
    /// `new SerializedName($serializedName)`: the name for every group.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name.
    pub fn new(serialized_name: &str) -> Result<Self> {
        Self::with_groups(serialized_name, &Value::from("*"))
    }

    /// `new SerializedName($serializedName, $groups)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for an empty name, no group, or a group
    /// that is not a non-empty string.
    pub fn with_groups(serialized_name: &str, groups: &Value) -> Result<Self> {
        if serialized_name.is_empty() {
            return Err(Error::invalid_argument(format!(
                "Parameter given to \"{NAMESPACE}SerializedName\" must be a non-empty string."
            )));
        }
        Ok(Self {
            serialized_name: serialized_name.to_owned(),
            groups: name_groups("SerializedName", groups)?,
        })
    }
}

/// `#[SerializedPath]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerializedPath {
    pub serialized_path: PropertyPath,
    pub groups: Vec<String>,
}

impl SerializedPath {
    /// `new SerializedPath($serializedPath)`: the path for every group.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a path that is not a valid property
    /// path.
    pub fn new(serialized_path: &str) -> Result<Self> {
        Self::with_groups(serialized_path, &Value::from("*"))
    }

    /// `new SerializedPath($serializedPath, $groups)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a path that is not a valid property
    /// path, no group, or a group that is not a non-empty string.
    pub fn with_groups(serialized_path: &str, groups: &Value) -> Result<Self> {
        let serialized_path = PropertyPath::new(serialized_path).map_err(|_| {
            Error::invalid_argument(format!(
                "Parameter given to \"{NAMESPACE}SerializedPath\" must be a valid property path."
            ))
        })?;
        Ok(Self {
            serialized_path,
            groups: name_groups("SerializedPath", groups)?,
        })
    }
}

/// An instance of one of the component's attribute classes.
#[derive(Debug, Clone, PartialEq)]
pub enum SerializerAttribute {
    Context(Context),
    DiscriminatorMap(DiscriminatorMap),
    DiscriminatorMapType(DiscriminatorMapType),
    ExtendsSerializationFor(ExtendsSerializationFor),
    Groups(Groups),
    Ignore,
    MaxDepth(MaxDepth),
    SerializedName(SerializedName),
    SerializedPath(SerializedPath),
}

/// The short names of the attribute classes.
const KNOWN: [&str; 9] = [
    "Context",
    "DiscriminatorMap",
    "DiscriminatorMapType",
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
        let every_group = || Some(Value::Array(PhpArray::list([Value::from("*")])));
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
                    ("mapping", "array", empty()),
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
            "DiscriminatorMapType" => {
                let v = bind(&[("type", "string", None), ("class", "string", None)])?;
                Self::DiscriminatorMapType(DiscriminatorMapType::new(
                    &string_argument(&v, 0),
                    &string_argument(&v, 1),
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
                let v = bind(&[
                    ("serializedName", "string", None),
                    ("groups", "string|array", every_group()),
                ])?;
                Self::SerializedName(SerializedName::with_groups(&string_argument(&v, 0), &v[1])?)
            }
            _ => {
                let v = bind(&[
                    ("serializedPath", "string", None),
                    ("groups", "string|array", every_group()),
                ])?;
                Self::SerializedPath(SerializedPath::with_groups(&string_argument(&v, 0), &v[1])?)
            }
        })
    }
}
