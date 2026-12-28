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
    /// `$cascadeCurrentGroup`: whether the group being stepped through is
    /// also cascaded to referenced objects, on top of "Default". It only
    /// applies to a sequence declared on a class.
    pub cascade_current_group: bool,
}

impl GroupSequence {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\GroupSequence";

    /// `new GroupSequence($groups)`.
    pub fn new(groups: impl IntoIterator<Item = impl Into<Step>>) -> Self {
        Self {
            groups: groups.into_iter().map(Into::into).collect(),
            cascade_current_group: false,
        }
    }

    /// The `cascadeCurrentGroup:` argument of the constructor.
    #[must_use]
    pub const fn with_cascade_current_group(mut self, cascade_current_group: bool) -> Self {
        self.cascade_current_group = cascade_current_group;
        self
    }
}

impl GroupSequence {
    /// `new GroupSequence($groups)` from a PHP array of group names and
    /// arrays of group names (what `getGroupSequence()` may return).
    pub fn from_value(groups: &php2rs_compatibility_tools::value::Value) -> Option<Self> {
        let php2rs_compatibility_tools::value::Value::Array(array) = groups else {
            return None;
        };
        let mut steps = Vec::new();
        for (_, item) in array.iter() {
            match item {
                php2rs_compatibility_tools::value::Value::Array(inner) => {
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

    /// The sequence whose properties are `properties`, as `unserialize()`
    /// restores it: without `cascadeCurrentGroup` (data written before the
    /// flag existed), the flag keeps its default.
    pub(crate) fn from_properties(
        properties: &php2rs_compatibility_tools::value::PhpArray,
    ) -> Option<Self> {
        let get = |name: &str| properties.get(&php2rs_compatibility_tools::value::Key::from(name));
        let sequence = Self::from_value(get("groups")?)?;
        Some(
            sequence.with_cascade_current_group(
                get("cascadeCurrentGroup")
                    .is_some_and(php2rs_compatibility_tools::value::Value::is_truthy),
            ),
        )
    }
}

/// A `GroupSequence` as a PHP object, so that a group sequence provider
/// can return one.
impl php2rs_compatibility_tools::value::PhpObject for GroupSequence {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        let mut groups = php2rs_compatibility_tools::value::PhpArray::new();
        for step in &self.groups {
            match step {
                Step::Group(name) => {
                    groups
                        .push(php2rs_compatibility_tools::value::Value::string(
                            name.as_str(),
                        ))
                        .ok();
                }
                Step::Groups(names) => {
                    let list = php2rs_compatibility_tools::value::PhpArray::list(
                        names
                            .iter()
                            .map(|n| php2rs_compatibility_tools::value::Value::string(n.as_str())),
                    );
                    groups
                        .push(php2rs_compatibility_tools::value::Value::Array(list))
                        .ok();
                }
            }
        }
        let mut properties = php2rs_compatibility_tools::value::PhpArray::new();
        properties.insert(
            "groups",
            php2rs_compatibility_tools::value::Value::Array(groups),
        );
        properties.insert(
            "cascadeCurrentGroup",
            php2rs_compatibility_tools::value::Value::Bool(self.cascade_current_group),
        );
        properties
    }
}
