//! Port of Symfony\Component\Validator\Constraints\GroupSequence.php: a
//! sequence of groups, validated one step at a time until a step fails.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/GroupSequence.php

/// One step of a sequence: a group, or several groups validated together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Group(String),
    Groups(Vec<String>),
}

impl Step {
    /// `(array) $groupInSequence`.
    pub fn groups(&self) -> Vec<String> {
        match self {
            Self::Group(group) => vec![group.clone()],
            Self::Groups(groups) => groups.clone(),
        }
    }
}

impl From<&str> for Step {
    fn from(group: &str) -> Self {
        Self::Group(group.to_owned())
    }
}

impl From<String> for Step {
    fn from(group: String) -> Self {
        Self::Group(group)
    }
}

impl<const N: usize> From<[&str; N]> for Step {
    fn from(groups: [&str; N]) -> Self {
        Self::Groups(groups.into_iter().map(str::to_owned).collect())
    }
}

/// `GroupSequence`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSequence {
    pub groups: Vec<Step>,
    /// `$cascadedGroup`, unset until a caller sets it.
    pub cascaded_group: Option<String>,
}

impl GroupSequence {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\GroupSequence";

    /// `new GroupSequence($groups)`.
    pub fn new(groups: impl IntoIterator<Item = impl Into<Step>>) -> Self {
        Self {
            groups: groups.into_iter().map(Into::into).collect(),
            cascaded_group: None,
        }
    }
}

impl GroupSequence {
    /// `new GroupSequence($groups)` from a PHP array of group names and
    /// arrays of group names (what `getGroupSequence()` may return).
    pub fn from_value(groups: &php_value::Value) -> Option<Self> {
        let php_value::Value::Array(array) = groups else {
            return None;
        };
        let mut steps = Vec::new();
        for (_, item) in array.iter() {
            match item {
                php_value::Value::Array(inner) => {
                    let mut names = Vec::new();
                    for (_, name) in inner.iter() {
                        names.push(name.to_php_string()?.to_string_lossy().into_owned());
                    }
                    steps.push(Step::Groups(names));
                }
                other => steps.push(Step::Group(
                    other.to_php_string()?.to_string_lossy().into_owned(),
                )),
            }
        }
        Some(Self::new(steps))
    }
}

/// A `GroupSequence` as a PHP object, so that a group sequence provider
/// can return one.
impl php_value::PhpObject for GroupSequence {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> php_value::PhpArray {
        let mut groups = php_value::PhpArray::new();
        for step in &self.groups {
            match step {
                Step::Group(name) => {
                    groups.push(php_value::Value::string(name.as_str())).ok();
                }
                Step::Groups(names) => {
                    let list = php_value::PhpArray::list(
                        names.iter().map(|n| php_value::Value::string(n.as_str())),
                    );
                    groups.push(php_value::Value::Array(list)).ok();
                }
            }
        }
        let mut properties = php_value::PhpArray::new();
        properties.insert("groups", php_value::Value::Array(groups));
        if let Some(cascaded) = &self.cascaded_group {
            properties.insert("cascadedGroup", php_value::Value::string(cascaded.as_str()));
        }
        properties
    }
}
