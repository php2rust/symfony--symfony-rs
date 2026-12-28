//! The validation groups that the validator's methods take
//! (`string|GroupSequence|array|null`).
//!
//! Upstream: symfony/validator Validator/RecursiveContextualValidator.php

use php2rs_compatibility_tools::value::Value;

use crate::Error;
use crate::constraints::group_sequence::GroupSequence;
use crate::exception::Class;

/// One validation group: a name or a group sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Group {
    Name(String),
    Sequence(GroupSequence),
}

impl From<&str> for Group {
    fn from(name: &str) -> Self {
        Self::Name(name.to_owned())
    }
}

impl From<String> for Group {
    fn from(name: String) -> Self {
        Self::Name(name)
    }
}

impl From<GroupSequence> for Group {
    fn from(sequence: GroupSequence) -> Self {
        Self::Sequence(sequence)
    }
}

/// The `$groups` argument: one group (a string or a `GroupSequence`) or
/// an array of them. PHP passes `null` for none, here `Option<Groups>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Groups {
    One(Group),
    List(Vec<Group>),
}

impl Groups {
    /// `normalizeGroups()`: the groups as a list.
    pub fn normalize(self) -> Vec<Group> {
        match self {
            Self::One(group) => vec![group],
            Self::List(groups) => groups,
        }
    }

    /// Whether PHP sees the argument as empty (`$groups ?: ...`): an empty
    /// string or an empty array.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::One(Group::Name(name)) => name.is_empty() || name == "0",
            Self::One(Group::Sequence(_)) => false,
            Self::List(groups) => groups.is_empty(),
        }
    }
}

impl Groups {
    /// The `$groups` argument from a PHP value: a string, a
    /// `GroupSequence`, a `\Stringable` or an array of them; `None` for
    /// `null`. An array entry of another type throws, as
    /// `normalizeGroups()` does.
    pub fn from_value(groups: &Value) -> Result<Option<Self>, Error> {
        match groups {
            Value::Null => Ok(None),
            Value::Array(array) => array
                .iter()
                .map(|(_, group)| {
                    Group::from_value(group).ok_or_else(|| {
                        Error::new(
                            Class::InvalidArgument,
                            format!(
                                "The validation groups must be an array of strings or \"{}\" instances, but the array contains \"{}\".",
                                GroupSequence::CLASS,
                                group.debug_type()
                            ),
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|groups| Some(Self::List(groups))),
            other => Group::from_value(other)
                .map(|group| Some(Self::One(group)))
                .ok_or_else(|| {
                    Error::new(
                        Class::Php(Box::new(php2rs_compatibility_tools::value::Thrown::new(
                            "TypeError",
                            format!(
                                "Symfony\\Component\\Validator\\Validator\\RecursiveContextualValidator::validate(): Argument #3 ($groups) must be of type Symfony\\Component\\Validator\\Constraints\\GroupSequence|array|string|null, {} given",
                                other.value_name()
                            ),
                            0,
                        ))),
                        "",
                    )
                }),
        }
    }
}

impl Group {
    /// One group from a PHP value: a string, a `\Stringable` (cast to
    /// string) or a `GroupSequence`; `None` for any other value.
    pub fn from_value(group: &Value) -> Option<Self> {
        match group {
            Value::String(name) => Some(Self::Name(name.to_string_lossy().into_owned())),
            Value::Object(object) => {
                if let Some(sequence) = object.downcast_ref::<GroupSequence>() {
                    return Some(Self::Sequence(sequence.clone()));
                }
                object
                    .to_php_string()
                    .map(|name| Self::Name(name.to_string_lossy().into_owned()))
            }
            _ => None,
        }
    }
}

impl From<&str> for Groups {
    fn from(name: &str) -> Self {
        Self::One(Group::from(name))
    }
}

impl From<GroupSequence> for Groups {
    fn from(sequence: GroupSequence) -> Self {
        Self::One(Group::Sequence(sequence))
    }
}

impl From<Vec<Group>> for Groups {
    fn from(groups: Vec<Group>) -> Self {
        Self::List(groups)
    }
}

impl<const N: usize> From<[&str; N]> for Groups {
    fn from(names: [&str; N]) -> Self {
        Self::List(names.into_iter().map(Group::from).collect())
    }
}
