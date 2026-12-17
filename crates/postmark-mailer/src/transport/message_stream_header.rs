//! Port of Symfony\Component\Mailer\Bridge\Postmark\Transport\MessageStreamHeader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postmark-mailer Transport/MessageStreamHeader.php

use symfony_mime::Result;
use symfony_mime::header::{Header, UnstructuredHeader};

/// `final class MessageStreamHeader extends UnstructuredHeader`: an
/// [`UnstructuredHeader`] marked with this class.
#[derive(Debug, Clone, Copy)]
pub struct MessageStreamHeader;

impl MessageStreamHeader {
    /// `MessageStreamHeader::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Bridge\\Postmark\\Transport\\MessageStreamHeader";

    /// `new MessageStreamHeader($value)`.
    ///
    /// # Errors
    ///
    /// None in practice (`X-PM-Message-Stream` is a valid name).
    pub fn create(value: impl AsRef<[u8]>) -> Result<UnstructuredHeader> {
        Ok(UnstructuredHeader::new("X-PM-Message-Stream", value)?.with_subclass(Self::CLASS))
    }

    /// `$header instanceof MessageStreamHeader`.
    #[must_use]
    pub fn is(header: &Header) -> bool {
        header.subclass() == Some(Self::CLASS)
    }
}
