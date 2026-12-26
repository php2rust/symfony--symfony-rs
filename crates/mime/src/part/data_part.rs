//! Port of Symfony\Component\Mime\Part\DataPart.
//!
//! A `DataPart` is a [`TextPart`] (PHP's parent class) with a file name,
//! its own media type and a content id; the `TextPart` methods it keeps
//! are forwarded.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/DataPart.php

use std::sync::OnceLock;

use super::text_part::{Body, TextPart};
use super::{File, random_hex};
use crate::exception::{Class, Error, Result};
use crate::header::{HeaderBody, HeaderType, Headers};

/// `DataPart`: an attachment or an inline file.
#[derive(Debug, Clone, PartialEq)]
pub struct DataPart {
    text: TextPart,
    filename: Option<Vec<u8>>,
    media_type: String,
    /// `$cid`, made on first `getContentId()`.
    cid: OnceLock<String>,
}

impl DataPart {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Part\\DataPart";

    /// `new DataPart($body, $filename, $contentType, $encoding)`.
    pub fn new(
        body: impl Into<Body>,
        filename: Option<&[u8]>,
        content_type: Option<&str>,
        encoding: Option<&str>,
    ) -> Result<Self> {
        let mut body = body.into();
        let mut filename = filename.map(<[u8]>::to_vec);
        if let Body::File(file) = &mut body
            && filename.as_deref().is_none_or(<[u8]>::is_empty)
        {
            filename = Some(file.cache_filename());
        }
        let content_type = match (content_type, &body) {
            (Some(content_type), _) => content_type.to_owned(),
            (None, Body::File(file)) => file.get_content_type(),
            (None, _) => "application/octet-stream".to_owned(),
        };
        let mut pieces = content_type.split('/');
        let media_type = pieces.next().unwrap_or_default().to_owned();
        let Some(subtype) = pieces.next() else {
            return Err(Error::new(
                Class::Type,
                format!(
                    "{}::__construct(): Argument #3 ($subtype) must be of type string, null given",
                    TextPart::CLASS
                ),
            ));
        };
        let mut text = TextPart::new(body, None, subtype, encoding)?;
        if let Some(filename) = &filename {
            text.set_name(filename);
        }
        text.set_disposition("attachment");
        Ok(Self {
            text,
            filename,
            media_type,
            cid: OnceLock::new(),
        })
    }

    /// A part made from stored properties, as `unserialize()` restores it.
    pub(crate) fn from_raw(
        text: TextPart,
        filename: Option<Vec<u8>>,
        media_type: String,
        cid: Option<String>,
    ) -> Self {
        Self {
            text,
            filename,
            media_type,
            cid: cid.map_or_else(OnceLock::new, OnceLock::from),
        }
    }

    /// `$cid`: `None` before `getContentId()` or `setContentId()`.
    pub(crate) fn cid(&self) -> Option<&str> {
        self.cid.get().map(String::as_str)
    }

    /// `DataPart::fromPath($path, $name, $contentType)`: a `base64` part,
    /// `8bit` in a `FormDataPart`.
    pub fn from_path(
        path: impl AsRef<[u8]>,
        name: Option<&[u8]>,
        content_type: Option<&str>,
    ) -> Result<Self> {
        Self::from_path_with_encoding(path, name, content_type, None)
    }

    /// `DataPart::fromPath($path, $name, $contentType, $encoding)`.
    pub fn from_path_with_encoding(
        path: impl AsRef<[u8]>,
        name: Option<&[u8]>,
        content_type: Option<&str>,
        encoding: Option<&str>,
    ) -> Result<Self> {
        Self::new(File::new(path, None), name, content_type, encoding)
    }

    /// The `TextPart` this part is.
    pub fn as_text_part(&self) -> &TextPart {
        &self.text
    }

    /// The `TextPart` this part is, to change it.
    pub fn as_text_part_mut(&mut self) -> &mut TextPart {
        &mut self.text
    }

    /// `asInline()`.
    pub fn as_inline(&mut self) -> &mut Self {
        self.text.set_disposition("inline");
        self
    }

    /// `setDisposition()`.
    pub fn set_disposition(&mut self, disposition: &str) -> &mut Self {
        self.text.set_disposition(disposition);
        self
    }

    /// `getDisposition()`.
    pub fn get_disposition(&self) -> Option<&str> {
        self.text.get_disposition()
    }

    /// `setName()`.
    pub fn set_name(&mut self, name: impl AsRef<[u8]>) -> &mut Self {
        self.text.set_name(name);
        self
    }

    /// `getName()`.
    pub fn get_name(&self) -> Option<&[u8]> {
        self.text.get_name()
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &Headers {
        self.text.get_headers()
    }

    /// `getHeaders()`, to change them.
    pub fn get_headers_mut(&mut self) -> &mut Headers {
        self.text.get_headers_mut()
    }

    /// `setContentId()`: refuses an id without `@`.
    pub fn set_content_id(&mut self, cid: &str) -> Result<&mut Self> {
        if !cid.contains('@') {
            return Err(Error::new(
                Class::InvalidArgument,
                format!("The \"{cid}\" CID is invalid as it doesn't contain an \"@\"."),
            ));
        }
        self.cid = OnceLock::from(cid.to_owned());
        Ok(self)
    }

    /// `getContentId()`: made from 16 random bytes and `@symfony` when
    /// none is set.
    pub fn get_content_id(&self) -> Result<String> {
        if let Some(cid) = self.cid.get() {
            return Ok(cid.clone());
        }
        let generated = format!("{}@symfony", random_hex(16)?);
        Ok(self.cid.get_or_init(|| generated).clone())
    }

    /// `hasContentId()`.
    pub fn has_content_id(&self) -> bool {
        self.cid.get().is_some()
    }

    /// `getMediaType()`.
    pub fn get_media_type(&self) -> &str {
        &self.media_type
    }

    /// `getMediaSubtype()`.
    pub fn get_media_subtype(&self) -> &str {
        self.text.get_media_subtype()
    }

    /// `getBody()`.
    pub fn get_body(&self) -> Result<Vec<u8>> {
        self.text.get_body()
    }

    /// `bodyToString()`.
    pub fn body_to_string(&self) -> Result<Vec<u8>> {
        self.text.body_to_string()
    }

    /// `bodyToIterable()`.
    pub fn body_to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        self.text.body_to_iterable()
    }

    /// `getPreparedHeaders()` with another media type (`MessagePart`).
    pub(crate) fn prepared_headers_as(&self, media_type: &str, subtype: &str) -> Result<Headers> {
        let mut headers = self.text.prepared_headers_as(media_type, subtype)?;
        if let Some(cid) = self.cid.get() {
            headers.set_header_body(
                HeaderType::Id,
                "Content-ID",
                HeaderBody::Text(cid.clone().into_bytes()),
            )?;
        }
        if let Some(filename) = &self.filename {
            headers.set_header_parameter("Content-Disposition", "filename", Some(filename))?;
        }
        Ok(headers)
    }

    /// `getPreparedHeaders()`.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        self.prepared_headers_as(self.get_media_type(), self.get_media_subtype())
    }

    /// `asDebugString()` with another media type (`MessagePart`).
    pub(crate) fn debug_string_as(&self, media_type: &str, subtype: &str) -> String {
        let mut str = self.text.debug_string_as(media_type, subtype);
        if let Some(filename) = &self.filename {
            str.push_str(" filename: ");
            str.push_str(&String::from_utf8_lossy(filename));
        }
        str
    }

    /// `asDebugString()`.
    pub fn as_debug_string(&self) -> String {
        self.debug_string_as(self.get_media_type(), self.get_media_subtype())
    }

    /// `getFilename()`.
    pub fn get_filename(&self) -> Option<&[u8]> {
        self.filename.as_deref()
    }

    /// `(new \ReflectionProperty($part, 'filename'))->setValue($part,
    /// $filename)`: the file name only, not the part's name (the mailer
    /// bridges rename inline parts this way).
    pub fn set_filename(&mut self, filename: Option<Vec<u8>>) {
        self.filename = filename;
    }

    /// `getContentType()`: `type/subtype`.
    pub fn get_content_type(&self) -> String {
        format!("{}/{}", self.get_media_type(), self.get_media_subtype())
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
