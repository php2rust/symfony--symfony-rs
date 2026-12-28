//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\Share\AuthorShare.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier Share/AuthorShare.php

use php2rs_compatibility_tools::value::PhpArray;

use super::AbstractLinkedInShare;

/// `final class AuthorShare extends AbstractLinkedInShare`.
#[derive(Debug, Clone)]
pub struct AuthorShare {
    author: String,
}

impl AuthorShare {
    /// `AuthorShare::PERSON`.
    pub const PERSON: &'static str = "person";

    /// `new AuthorShare($value, $organisation)` (`$organisation` is
    /// [`Self::PERSON`] by default).
    #[must_use]
    pub fn new(value: &str, organisation: &str) -> Self {
        Self {
            author: format!("urn:li:{organisation}:{value}"),
        }
    }

    /// `author()`.
    #[must_use]
    pub fn author(&self) -> &str {
        &self.author
    }
}

impl AbstractLinkedInShare for AuthorShare {
    fn to_array(&self) -> PhpArray {
        PhpArray::new()
    }
}
