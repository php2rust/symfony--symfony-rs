//! The validation groups that the validator's methods take
//! (`string|GroupSequence|array|null`).
//!
//! Upstream: none

use crate::constraints::group_sequence::GroupSequence;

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
