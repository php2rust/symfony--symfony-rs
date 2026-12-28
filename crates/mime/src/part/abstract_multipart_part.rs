//! Port of Symfony\Component\Mime\Part\AbstractMultipartPart and its
//! subclasses but `FormDataPart` (`multipart::form_data_part`): one
//! [`MultipartPart`] with a [`Multipart`] kind.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/AbstractMultipartPart.php Part/Multipart/AlternativePart.php Part/Multipart/MixedPart.php Part/Multipart/DigestPart.php Part/Multipart/RelatedPart.php Part/Multipart/PgpEncryptedPart.php Part/Multipart/PgpSignedPart.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::base64;

use super::multipart::form_data_part::{self, FormKey, FormValue};
use super::{MessagePart, Part, random_bytes, random_hex};
use crate::exception::Result;
use crate::header::{HeaderBody, HeaderType, Headers};

/// What `new RelatedPart()` does to each related part: a random
/// `Content-ID` header when it has none.
pub(crate) fn ensure_content_id(headers: &mut Headers) -> Result<()> {
    if !headers.has("Content-ID") {
        let cid = format!("{}@symfony", random_hex(16)?);
        headers.set_header_body(
            HeaderType::Id,
            "Content-ID",
            HeaderBody::Text(cid.into_bytes()),
        )?;
    }
    Ok(())
}

/// The subclass of a [`MultipartPart`].
#[derive(Debug, Clone, PartialEq)]
pub enum Multipart {
    /// `AlternativePart`.
    Alternative,
    /// `MixedPart`.
    Mixed,
    /// `DigestPart` (of `MessagePart`s).
    Digest,
    /// `RelatedPart`: the main part comes first.
    Related { main: Box<Part> },
    /// `PgpEncryptedPart`.
    PgpEncrypted,
    /// `PgpSignedPart`.
    PgpSigned,
    /// `FormDataPart`: the parts are made from the fields.
    FormData { fields: Vec<(FormKey, FormValue)> },
}

/// `AbstractMultipartPart`: parts joined by a boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct MultipartPart {
    headers: Headers,
    kind: Multipart,
    parts: Vec<Part>,
    /// `$boundary`, made on first use.
    boundary: OnceLock<String>,
}

impl MultipartPart {
    fn with(kind: Multipart, parts: Vec<Part>) -> Self {
        Self {
            headers: Headers::default(),
            kind,
            parts,
            boundary: OnceLock::new(),
        }
    }

    /// `new AlternativePart(...$parts)`.
    pub fn alternative(parts: impl IntoIterator<Item = Part>) -> Self {
        Self::with(Multipart::Alternative, parts.into_iter().collect())
    }

    /// `new MixedPart(...$parts)`.
    pub fn mixed(parts: impl IntoIterator<Item = Part>) -> Self {
        Self::with(Multipart::Mixed, parts.into_iter().collect())
    }

    /// `new DigestPart(...$parts)`.
    pub fn digest(parts: impl IntoIterator<Item = MessagePart>) -> Self {
        Self::with(
            Multipart::Digest,
            parts.into_iter().map(Part::Message).collect(),
        )
    }

    /// `new PgpEncryptedPart(...$parts)`.
    pub fn pgp_encrypted(parts: impl IntoIterator<Item = Part>) -> Result<Self> {
        let mut part = Self::with(Multipart::PgpEncrypted, parts.into_iter().collect());
        part.headers.add_parameterized_header(
            "Content-Type",
            "multipart/encrypted",
            [("protocol", Some("application/pgp-encrypted"))],
        )?;
        Ok(part)
    }

    /// `new PgpSignedPart($digestAlgorithm, ...$parts)`.
    pub fn pgp_signed(
        digest_algorithm: &str,
        parts: impl IntoIterator<Item = Part>,
    ) -> Result<Self> {
        let mut part = Self::with(Multipart::PgpSigned, parts.into_iter().collect());
        let micalg = format!("pgp-{}", digest_algorithm.to_ascii_lowercase());
        part.headers.add_parameterized_header(
            "Content-Type",
            "multipart/signed",
            [
                ("micalg", Some(micalg.as_str())),
                ("protocol", Some("application/pgp-signature")),
            ],
        )?;
        Ok(part)
    }

    /// `new RelatedPart($mainPart, $part, ...$parts)`: each related part
    /// without a `Content-ID` gets a random one.
    pub fn related(main: Part, part: Part, parts: impl IntoIterator<Item = Part>) -> Result<Self> {
        let mut related: Vec<Part> = std::iter::once(part).chain(parts).collect();
        for part in &mut related {
            ensure_content_id(part.get_headers_mut())?;
        }
        Ok(Self::with(
            Multipart::Related {
                main: Box::new(main),
            },
            related,
        ))
    }

    /// `new FormDataPart($fields)`: header lines are never folded (HTTP
    /// does not support CRLF in header values).
    pub fn form_data(fields: impl IntoIterator<Item = (FormKey, FormValue)>) -> Self {
        let mut part = Self::with(
            Multipart::FormData {
                fields: fields.into_iter().collect(),
            },
            Vec::new(),
        );
        part.headers.set_max_line_length(i64::MAX);
        part
    }

    /// A part made from stored properties, as `unserialize()` restores it.
    pub(crate) fn from_raw(
        kind: Multipart,
        headers: Headers,
        parts: Vec<Part>,
        boundary: Option<String>,
    ) -> Self {
        Self {
            headers,
            kind,
            parts,
            boundary: boundary.map_or_else(OnceLock::new, OnceLock::from),
        }
    }

    /// `$parts` as stored (a `RelatedPart`'s main part is not one).
    pub(crate) fn own_parts(&self) -> &[Part] {
        &self.parts
    }

    /// `$parts` and the subclass state, to change them.
    pub(crate) fn parts_and_kind_mut(&mut self) -> (&mut Vec<Part>, &mut Multipart) {
        (&mut self.parts, &mut self.kind)
    }

    /// `$boundary`: `None` until the part is rendered or the boundary set.
    pub fn stored_boundary(&self) -> Option<&str> {
        self.boundary.get().map(String::as_str)
    }

    /// The subclass.
    pub fn kind(&self) -> &Multipart {
        &self.kind
    }

    /// The PHP class.
    pub fn class(&self) -> &'static str {
        match self.kind {
            Multipart::Alternative => "Symfony\\Component\\Mime\\Part\\Multipart\\AlternativePart",
            Multipart::Mixed => "Symfony\\Component\\Mime\\Part\\Multipart\\MixedPart",
            Multipart::Digest => "Symfony\\Component\\Mime\\Part\\Multipart\\DigestPart",
            Multipart::Related { .. } => "Symfony\\Component\\Mime\\Part\\Multipart\\RelatedPart",
            Multipart::PgpEncrypted => {
                "Symfony\\Component\\Mime\\Part\\Multipart\\PgpEncryptedPart"
            }
            Multipart::PgpSigned => "Symfony\\Component\\Mime\\Part\\Multipart\\PgpSignedPart",
            Multipart::FormData { .. } => form_data_part::CLASS,
        }
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &Headers {
        &self.headers
    }

    /// `getHeaders()`, to change them.
    pub fn get_headers_mut(&mut self) -> &mut Headers {
        &mut self.headers
    }

    /// `getParts()`: a `RelatedPart`'s main part first; a
    /// `FormDataPart`'s made from its fields.
    pub fn get_parts(&self) -> Result<Vec<Part>> {
        match &self.kind {
            Multipart::Related { main } => Ok(std::iter::once((**main).clone())
                .chain(self.parts.iter().cloned())
                .collect()),
            Multipart::FormData { fields } => form_data_part::prepare_fields(fields),
            _ => Ok(self.parts.clone()),
        }
    }

    /// Runs `f` on each part of `getParts()`: the stored parts themselves,
    /// not copies, so that a nested part keeps the boundary it generates
    /// (PHP's parts are shared objects).
    fn each_part(&self, mut f: impl FnMut(&Part) -> Result<()>) -> Result<()> {
        match &self.kind {
            Multipart::Related { main } => {
                f(main)?;
                self.parts.iter().try_for_each(f)
            }
            Multipart::FormData { fields } => form_data_part::prepare_fields(fields)?
                .iter()
                .try_for_each(f),
            _ => self.parts.iter().try_for_each(f),
        }
    }

    /// `getMediaType()`.
    #[expect(clippy::unused_self, reason = "a method of every part class")]
    pub fn get_media_type(&self) -> &'static str {
        "multipart"
    }

    /// `getMediaSubtype()`.
    pub fn get_media_subtype(&self) -> &str {
        match self.kind {
            Multipart::Alternative => "alternative",
            Multipart::Mixed => "mixed",
            Multipart::Digest => "digest",
            Multipart::Related { .. } => "related",
            Multipart::PgpEncrypted => "encrypted",
            Multipart::PgpSigned => "signed",
            Multipart::FormData { .. } => "form-data",
        }
    }

    /// `getBoundary()`: 6 random bytes in URL-safe base64.
    fn boundary(&self) -> Result<&str> {
        if let Some(boundary) = self.boundary.get() {
            return Ok(boundary);
        }
        let generated: String = base64::encode(&random_bytes(6)?)
            .chars()
            .map(|c| match c {
                '+' => '-',
                '/' => '_',
                c => c,
            })
            .collect();
        Ok(self.boundary.get_or_init(|| generated))
    }

    /// Sets `$boundary` (a payload made by PHP's `serialize()` carries it).
    pub fn set_boundary(&mut self, boundary: &str) {
        self.boundary = OnceLock::from(boundary.to_owned());
    }

    /// `getPreparedHeaders()`: the `Content-Type` and its boundary.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        let mut headers = self.headers.clone();
        headers.set_header_body(
            HeaderType::Parameterized,
            "Content-Type",
            HeaderBody::Text(
                format!("{}/{}", self.get_media_type(), self.get_media_subtype()).into_bytes(),
            ),
        )?;
        headers.set_header_parameter(
            "Content-Type",
            "boundary",
            Some(self.boundary()?.as_bytes()),
        )?;
        Ok(headers)
    }

    /// `bodyToString()`.
    pub fn body_to_string(&self) -> Result<Vec<u8>> {
        let boundary = self.boundary()?.as_bytes();
        let mut string = Vec::new();
        self.each_part(|part| {
            string.extend_from_slice(b"--");
            string.extend_from_slice(boundary);
            string.extend_from_slice(b"\r\n");
            string.extend_from_slice(&part.to_string()?);
            string.extend_from_slice(b"\r\n");
            Ok(())
        })?;
        string.extend_from_slice(b"--");
        string.extend_from_slice(boundary);
        string.extend_from_slice(b"--\r\n");
        Ok(string)
    }

    /// `bodyToIterable()`.
    pub fn body_to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        let boundary = self.boundary()?;
        let mut chunks = Vec::new();
        self.each_part(|part| {
            chunks.push(format!("--{boundary}\r\n").into_bytes());
            chunks.extend(part.to_iterable()?);
            chunks.push(b"\r\n".to_vec());
            Ok(())
        })?;
        chunks.push(format!("--{boundary}--\r\n").into_bytes());
        Ok(chunks)
    }

    /// `asDebugString()`: the parts as a tree.
    pub fn as_debug_string(&self) -> Result<String> {
        let mut str = format!("{}/{}", self.get_media_type(), self.get_media_subtype());
        self.each_part(|part| {
            let debug = part.as_debug_string()?;
            let mut lines = debug.split('\n');
            str.push_str("\n  └ ");
            str.push_str(lines.next().unwrap_or_default());
            for line in lines {
                str.push_str("\n  |");
                str.push_str(line);
            }
            Ok(())
        })?;
        Ok(str)
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        let mut string = self.get_prepared_headers()?.to_string()?;
        string.extend_from_slice(b"\r\n");
        string.extend_from_slice(&self.body_to_string()?);
        Ok(string)
    }

    /// `toIterable()`.
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        let mut chunks = vec![self.get_prepared_headers()?.to_string()?, b"\r\n".to_vec()];
        chunks.extend(self.body_to_iterable()?);
        Ok(chunks)
    }
}
