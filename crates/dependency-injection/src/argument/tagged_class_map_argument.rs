//! Port of Symfony\Component\DependencyInjection\Argument\TaggedClassMapArgument.php:
//! a map of the classes that have a resource tag.
//!
//! Upstream: symfony/dependency-injection Argument/TaggedClassMapArgument.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::iterator_argument::last_segment;
use crate::object::{ObjectData, Shared};

#[derive(Debug, Clone)]
pub struct TaggedClassMapArgumentData {
    values: PhpArray,
    index_attribute: String,
    tag: String,
    exclude: Vec<String>,
}

impl ObjectData for TaggedClassMapArgumentData {
    fn class(&self) -> &'static str {
        TaggedClassMapArgument::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("values", Value::Array(self.values.clone()));
        properties.insert("indexAttribute", Value::from(self.index_attribute.as_str()));
        properties.insert("tag", Value::from(self.tag.as_str()));
        properties.insert(
            "exclude",
            Value::Array(PhpArray::list(
                self.exclude.iter().map(|e| Value::from(e.as_str())),
            )),
        );
        properties
    }
}

/// `TaggedClassMapArgument`: `index => class` for the classes that have a
/// resource tag.
#[derive(Debug, Clone)]
pub struct TaggedClassMapArgument(Shared<TaggedClassMapArgumentData>);

impl TaggedClassMapArgument {
    pub const CLASS: &'static str =
        "Symfony\\Component\\DependencyInjection\\Argument\\TaggedClassMapArgument";

    /// `new TaggedClassMapArgument($tag, $indexAttribute, $exclude)`: the
    /// index attribute defaults to the last segment of the tag.
    pub fn new(tag: &str, index_attribute: Option<&str>, exclude: Vec<String>) -> Self {
        Self(Shared::new(TaggedClassMapArgumentData {
            values: PhpArray::new(),
            index_attribute: index_attribute.map_or_else(|| last_segment(tag), str::to_string),
            tag: tag.to_string(),
            exclude,
        }))
    }

    /// `getTag()`.
    pub fn tag(&self) -> String {
        self.0.read(|a| a.tag.clone())
    }

    /// `getIndexAttribute()`.
    pub fn index_attribute(&self) -> String {
        self.0.read(|a| a.index_attribute.clone())
    }

    /// `getExclude()`.
    pub fn exclude(&self) -> Vec<String> {
        self.0.read(|a| a.exclude.clone())
    }

    /// `getValues()`.
    pub fn values(&self) -> PhpArray {
        self.0.read(|a| a.values.clone())
    }

    /// `setValues($values)`.
    pub fn set_values(&self, values: PhpArray) {
        self.0.write(|a| a.values = values);
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }

    pub fn to_value(&self) -> Value {
        self.0.to_value()
    }

    pub fn from_value(value: &Value) -> Option<Self> {
        Shared::from_value(value).map(Self)
    }
}

impl From<TaggedClassMapArgument> for Value {
    fn from(argument: TaggedClassMapArgument) -> Self {
        argument.to_value()
    }
}
