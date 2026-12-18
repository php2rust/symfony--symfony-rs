//! Port of Symfony\Component\Mailer\Header\TagHeader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Header/TagHeader.php

use symfony_mime::Result;
use symfony_mime::header::{Header, UnstructuredHeader};

/// `final class TagHeader extends UnstructuredHeader`: an
/// [`UnstructuredHeader`] marked with this class.
#[derive(Debug, Clone, Copy)]
pub struct TagHeader;

impl TagHeader {
    /// `TagHeader::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Header\\TagHeader";

    /// `new TagHeader($value)`.
    ///
    /// # Errors
    ///
    /// None in practice (`X-Tag` is a valid name).
    pub fn create(value: impl AsRef<[u8]>) -> Result<UnstructuredHeader> {
        Ok(UnstructuredHeader::new("X-Tag", value)?.with_subclass(Self::CLASS))
    }

    /// `$header instanceof TagHeader`.
    #[must_use]
    pub fn is(header: &Header) -> bool {
        header.subclass() == Some(Self::CLASS)
    }
}
