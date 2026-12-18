//! Port of Symfony\Component\Mailer\Header\MetadataHeader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Header/MetadataHeader.php

use symfony_mime::Result;
use symfony_mime::header::{Header, UnstructuredHeader};

/// The name prefix: `'X-Metadata-'.$key`.
const PREFIX: &str = "X-Metadata-";

/// `final class MetadataHeader extends UnstructuredHeader`: an
/// [`UnstructuredHeader`] named `X-Metadata-KEY`, marked with this class.
#[derive(Debug, Clone, Copy)]
pub struct MetadataHeader;

impl MetadataHeader {
    /// `MetadataHeader::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Header\\MetadataHeader";

    /// `new MetadataHeader($key, $value)`.
    ///
    /// # Errors
    ///
    /// When `X-Metadata-KEY` is not a valid header name.
    pub fn create(key: &str, value: impl AsRef<[u8]>) -> Result<UnstructuredHeader> {
        Ok(UnstructuredHeader::new(&format!("{PREFIX}{key}"), value)?.with_subclass(Self::CLASS))
    }

    /// `$header instanceof MetadataHeader`.
    #[must_use]
    pub fn is(header: &Header) -> bool {
        header.subclass() == Some(Self::CLASS)
    }

    /// `$header->getKey()` of a `MetadataHeader` (`None` for another
    /// header).
    #[must_use]
    pub fn get_key(header: &Header) -> Option<&str> {
        if Self::is(header) {
            header.get_name().get(PREFIX.len()..)
        } else {
            None
        }
    }
}
