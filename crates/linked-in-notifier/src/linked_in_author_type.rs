//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\LinkedInAuthorType.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier LinkedInAuthorType.php

use symfony_notifier::{Error, Result};

/// `enum LinkedInAuthorType: string`: the type of the entity that is the
/// author of a post (a person's profile or a company page).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LinkedInAuthorType {
    /// `LinkedInAuthorType::Person`.
    #[default]
    Person,
    /// `LinkedInAuthorType::Organization`.
    Organization,
}

impl LinkedInAuthorType {
    /// `$this->value`.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Organization => "organization",
        }
    }

    /// `LinkedInAuthorType::tryFrom($value)`.
    #[must_use]
    pub fn try_from_value(value: &str) -> Option<Self> {
        [Self::Person, Self::Organization]
            .into_iter()
            .find(|case| case.value() == value)
    }

    /// `LinkedInAuthorType::fromDsnOption($value)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a value that is not a case.
    pub fn from_dsn_option(value: Option<&str>) -> Result<Self> {
        let Some(value) = value.filter(|value| !value.is_empty()) else {
            return Ok(Self::Person);
        };

        Self::try_from_value(value).ok_or_else(|| {
            Error::invalid_argument(format!(
                "Invalid LinkedIn DSN author option \"{value}\". Supported values: \"person\", \"organization\"."
            ))
        })
    }
}
