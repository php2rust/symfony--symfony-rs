//! Port of Symfony\Component\Ldap\Entry.php: a DN and its attributes,
//! read case-sensitively or not.
//!
//! The attributes keep their order, as a PHP array does. Values are PHP
//! strings (bytes): an attribute such as `jpegPhoto` is not text.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ldap Entry.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};

/// `Entry::class`.
pub const CLASS: &str = "Symfony\\Component\\Ldap\\Entry";

/// `class Entry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    dn: String,
    attributes: Vec<(String, Vec<PhpString>)>,
    lower_map: Vec<(String, String)>,
    unchanged_attributes: Vec<String>,
}

impl Entry {
    /// `new Entry($dn, $attributes)`.
    pub fn new<K, V>(
        dn: impl Into<String>,
        attributes: impl IntoIterator<Item = (K, Vec<V>)>,
    ) -> Self
    where
        K: Into<String>,
        V: Into<PhpString>,
    {
        let mut entry = Self {
            dn: dn.into(),
            attributes: Vec::new(),
            lower_map: Vec::new(),
            unchanged_attributes: Vec::new(),
        };
        for (key, values) in attributes {
            entry.set_attribute(key.into(), values.into_iter().map(Into::into).collect());
        }
        entry
    }

    /// `new Entry($dn)`.
    pub fn with_dn(dn: impl Into<String>) -> Self {
        Self::new::<String, PhpString>(dn, [])
    }

    /// `getDn()`.
    pub fn get_dn(&self) -> &str {
        &self.dn
    }

    /// `hasAttribute($name, $caseSensitive)`.
    pub fn has_attribute(&self, name: &str, case_sensitive: bool) -> bool {
        self.get_attribute(name, case_sensitive).is_some()
    }

    /// `getAttribute($name, $caseSensitive)`.
    pub fn get_attribute(&self, name: &str, case_sensitive: bool) -> Option<&[PhpString]> {
        let key = self.get_attribute_key(name, case_sensitive)?;
        self.attributes
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, values)| values.as_slice())
    }

    /// `getAttributes()`.
    pub fn get_attributes(&self) -> &[(String, Vec<PhpString>)] {
        &self.attributes
    }

    /// `setAttribute($name, $value)`.
    pub fn set_attribute(&mut self, name: impl Into<String>, value: Vec<PhpString>) {
        let name = name.into();
        self.unchanged_attributes.retain(|k| *k != name);
        match self.attributes.iter_mut().find(|(k, _)| *k == name) {
            Some((_, values)) => *values = value,
            None => self.attributes.push((name.clone(), value)),
        }
        let lower = name.to_lowercase();
        match self.lower_map.iter_mut().find(|(k, _)| *k == lower) {
            Some((_, original)) => *original = name,
            None => self.lower_map.push((lower, name)),
        }
    }

    /// `removeAttribute($name)`.
    pub fn remove_attribute(&mut self, name: &str) {
        self.attributes.retain(|(k, _)| k != name);
        let lower = name.to_lowercase();
        self.lower_map.retain(|(k, _)| *k != lower);
    }

    /// `getChangedAttributes()`: the attributes that were set since the
    /// entry was fetched, or all attributes of an entry that was not
    /// fetched.
    pub fn get_changed_attributes(&self) -> impl Iterator<Item = &(String, Vec<PhpString>)> {
        self.attributes
            .iter()
            .filter(|(name, _)| !self.unchanged_attributes.contains(name))
    }

    /// `markAsUnchanged()`.
    pub fn mark_as_unchanged(&mut self) {
        self.unchanged_attributes = self.attributes.iter().map(|(k, _)| k.clone()).collect();
    }

    fn get_attribute_key(&self, name: &str, case_sensitive: bool) -> Option<String> {
        if case_sensitive {
            return Some(name.to_owned());
        }
        let lower = name.to_lowercase();
        self.lower_map
            .iter()
            .find(|(k, _)| *k == lower)
            .map(|(_, original)| original.clone())
    }

    /// The attributes as a PHP array of lists.
    pub fn attributes_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        for (name, values) in &self.attributes {
            array.insert(name.as_str(), list(values));
        }
        array
    }

    /// The entry from its private properties (`unserialize()`).
    pub fn from_properties(properties: &PhpArray) -> Option<Self> {
        let property = |name: &str| properties.get(&private(name).as_str().into()).cloned();
        let Some(Value::String(dn)) = property("dn") else {
            return None;
        };
        let mut entry = Self::with_dn(dn.to_string_lossy());
        if let Some(Value::Array(attributes)) = property("attributes") {
            for (key, values) in attributes.iter() {
                let Value::Array(values) = values else {
                    return None;
                };
                let values = values.values().filter_map(Value::to_php_string).collect();
                entry.set_attribute(String::from_utf8_lossy(&key.bytes()).into_owned(), values);
            }
        }
        if let Some(Value::Array(unchanged)) = property("unchangedAttributes") {
            entry.unchanged_attributes = unchanged
                .iter()
                .map(|(key, _)| String::from_utf8_lossy(&key.bytes()).into_owned())
                .collect();
        }
        Some(entry)
    }
}

fn list(values: &[PhpString]) -> Value {
    Value::Array(PhpArray::list(values.iter().cloned().map(Value::String)))
}

/// `"\0Entry\0$name"`.
fn private(name: &str) -> String {
    format!("\0{CLASS}\0{name}")
}

impl PhpObject for Entry {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut lower_map = PhpArray::new();
        for (lower, original) in &self.lower_map {
            lower_map.insert(lower.as_str(), Value::from(original.as_str()));
        }
        let mut properties = PhpArray::new();
        properties.insert(
            private("attributes").as_str(),
            Value::Array(self.attributes_array()),
        );
        properties.insert(private("lowerMap").as_str(), Value::Array(lower_map));
        let mut unchanged = PhpArray::new();
        for name in &self.unchanged_attributes {
            unchanged.insert(name.as_str(), Value::Bool(true));
        }
        properties.insert(
            private("unchangedAttributes").as_str(),
            Value::Array(unchanged),
        );
        properties.insert(private("dn").as_str(), Value::from(self.dn.as_str()));
        properties
    }
}
