//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\Share\VisibilityShare.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier Share/VisibilityShare.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_notifier::{Error, Result};

use super::{AbstractLinkedInShare, implode};

/// `final class VisibilityShare extends AbstractLinkedInShare`.
#[derive(Debug, Clone)]
pub struct VisibilityShare {
    options: PhpArray,
}

impl VisibilityShare {
    /// `VisibilityShare::MEMBER_NETWORK_VISIBILITY`.
    pub const MEMBER_NETWORK_VISIBILITY: &'static str = "MemberNetworkVisibility";
    /// `VisibilityShare::SPONSORED_CONTENT_VISIBILITY`.
    pub const SPONSORED_CONTENT_VISIBILITY: &'static str = "SponsoredContentVisibility";

    /// `VisibilityShare::CONNECTIONS`.
    pub const CONNECTIONS: &'static str = "CONNECTIONS";
    /// `VisibilityShare::PUBLIC`.
    pub const PUBLIC: &'static str = "PUBLIC";
    /// `VisibilityShare::LOGGED_IN`.
    pub const LOGGED_IN: &'static str = "LOGGED_IN";
    /// `VisibilityShare::DARK`.
    pub const DARK: &'static str = "DARK";

    const MEMBER_NETWORK: [&'static str; 3] = [Self::CONNECTIONS, Self::PUBLIC, Self::LOGGED_IN];

    const AVAILABLE_VISIBILITY: [&'static str; 2] = [
        Self::MEMBER_NETWORK_VISIBILITY,
        Self::SPONSORED_CONTENT_VISIBILITY,
    ];

    /// `new VisibilityShare($visibility, $value)` (by default
    /// `MemberNetworkVisibility` and `PUBLIC`: [`Self::default`]).
    ///
    /// # Errors
    ///
    /// A `LogicException` for a visibility or value that is not allowed.
    pub fn new(visibility: &str, value: &str) -> Result<Self> {
        if !Self::AVAILABLE_VISIBILITY.contains(&visibility) {
            return Err(Error::logic(format!(
                "\"{visibility}\" is not a valid visibility, available visibility are \"{}\".",
                implode(&Self::AVAILABLE_VISIBILITY)
            )));
        }

        if Self::MEMBER_NETWORK_VISIBILITY == visibility && !Self::MEMBER_NETWORK.contains(&value) {
            return Err(Error::logic(format!(
                "\"{value}\" is not a valid value, available value for visibility \"{visibility}\" are \"{}\".",
                implode(&Self::MEMBER_NETWORK)
            )));
        }

        if Self::SPONSORED_CONTENT_VISIBILITY == visibility && Self::DARK != value {
            return Err(Error::logic(format!(
                "\"{value}\" is not a valid value, available value for visibility \"{visibility}\" is \"{}\".",
                Self::DARK
            )));
        }

        let mut options = PhpArray::new();
        options.insert(
            format!("com.linkedin.ugc.{visibility}").as_str(),
            Value::from(value),
        );
        Ok(Self { options })
    }
}

impl Default for VisibilityShare {
    /// `new VisibilityShare()`.
    fn default() -> Self {
        let mut options = PhpArray::new();
        options.insert(
            "com.linkedin.ugc.MemberNetworkVisibility",
            Value::from(Self::PUBLIC),
        );
        Self { options }
    }
}

impl AbstractLinkedInShare for VisibilityShare {
    fn to_array(&self) -> PhpArray {
        self.options.clone()
    }
}
