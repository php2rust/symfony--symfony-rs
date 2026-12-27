//! Port of Symfony\Component\Mailer\Header\TrackingHeader.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Header/TrackingHeader.php

use symfony_mime::Result;
use symfony_mime::header::{Header, HeaderBody, Headers, UnstructuredHeader};

/// `final class TrackingHeader extends UnstructuredHeader`: the open and
/// click tracking of one message; `None` keeps the default of the
/// provider.
///
/// The transports of the bridges that support it turn it into their own
/// settings; another transport sends it as a plain `X-Track` header. It is
/// resolved by name, so a default of all messages can be a text header
/// (`X-Track: opens=false; clicks=false`); a header of the message itself
/// wins over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrackingHeader {
    opens: Option<bool>,
    clicks: Option<bool>,
}

impl TrackingHeader {
    /// `TrackingHeader::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Header\\TrackingHeader";
    /// `TrackingHeader::NAME`.
    pub const NAME: &'static str = "X-Track";

    /// The flags of `new TrackingHeader($opens, $clicks)`.
    #[must_use]
    pub const fn new(opens: Option<bool>, clicks: Option<bool>) -> Self {
        Self { opens, clicks }
    }

    /// `new TrackingHeader($opens, $clicks)`: the header.
    ///
    /// # Errors
    ///
    /// None in practice (`X-Track` is a valid name).
    pub fn create(opens: Option<bool>, clicks: Option<bool>) -> Result<UnstructuredHeader> {
        let flag = |flag: Option<bool>| match flag {
            None => "default",
            Some(true) => "true",
            Some(false) => "false",
        };
        Ok(UnstructuredHeader::new(
            Self::NAME,
            format!("opens={}; clicks={}", flag(opens), flag(clicks)),
        )?
        .with_subclass(Self::CLASS))
    }

    /// `$header instanceof TrackingHeader`.
    #[must_use]
    pub fn is(header: &Header) -> bool {
        header.subclass() == Some(Self::CLASS)
    }

    /// `TrackingHeader::fromHeaders($headers)`: the flags of the header,
    /// which can be a plain text header.
    #[must_use]
    pub fn from_headers(headers: &Headers) -> Option<Self> {
        let body = match headers.get_header_body(Self::NAME)? {
            HeaderBody::Text(body) => String::from_utf8_lossy(&body).into_owned(),
            _ => String::new(),
        };
        let trimmed = [' ', '\n', '\r', '\t', '\u{b}', '\0'];
        let mut flags = Self::default();
        for part in body.split(';') {
            let Some((name, value)) = part.trim_matches(trimmed).split_once('=') else {
                continue;
            };
            let flag = match value.trim_matches(trimmed) {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            };
            match name {
                "opens" => flags.opens = flag,
                "clicks" => flags.clicks = flag,
                _ => {}
            }
        }
        Some(flags)
    }

    /// What the SMTP transports of the bridges do with the header: the flags
    /// that are set become the provider's own headers `opens` and `clicks`
    /// with one of the texts `[on, off]`, and the header is removed. A
    /// header of the provider that is already there wins.
    ///
    /// # Errors
    ///
    /// When a header cannot be added.
    pub fn replace_with_native(
        headers: &mut Headers,
        opens: (&str, [&str; 2]),
        clicks: (&str, [&str; 2]),
    ) -> Result<()> {
        let Some(tracking) = Self::from_headers(headers) else {
            return Ok(());
        };
        for (flag, (name, [on, off])) in [(tracking.opens, opens), (tracking.clicks, clicks)] {
            if let Some(flag) = flag
                && !headers.has(name)
            {
                headers.add_text_header(name, if flag { on } else { off })?;
            }
        }
        headers.remove(Self::NAME);
        Ok(())
    }

    /// `getOpens()`.
    #[must_use]
    pub const fn get_opens(self) -> Option<bool> {
        self.opens
    }

    /// `getClicks()`.
    #[must_use]
    pub const fn get_clicks(self) -> Option<bool> {
        self.clicks
    }
}
