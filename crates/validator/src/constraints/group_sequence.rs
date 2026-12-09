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
