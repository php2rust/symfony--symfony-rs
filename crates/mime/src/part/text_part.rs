//! Port of Symfony\Component\Mime\Part\TextPart.
//!
//! The body is a [`Body`]: bytes, a [`Stream`] (PHP's resource) or a
//! [`File`] read when the part is rendered. `bodyToIterable()`'s
//! generator is the list of chunks it yields. The encoders that
//! `addEncoder()` registers are kept for the process, as PHP's static
//! property keeps them for the request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/TextPart.php

use std::io;
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::path;

use super::File;
use crate::encoder::{
    Base64ContentEncoder, ContentEncoderInterface, EightBitContentEncoder, QpContentEncoder,
};
use crate::exception::{Class, Error, Result};
use crate::header::{HeaderBody, HeaderType, Headers};
use crate::stream::Stream;

/// `DEFAULT_ENCODERS`.
const DEFAULT_ENCODERS: [&str; 4] = ["quoted-printable", "base64", "8bit", "binary"];

/// `NON_OVERRIDABLE_ENCODERS`: `binary` is missing on purpose. It became a
/// default encoder late, so projects that registered their own must keep
/// being able to do so.
const NON_OVERRIDABLE_ENCODERS: [&str; 3] = ["quoted-printable", "base64", "8bit"];

/// A content encoder as `addEncoder()` takes it.
pub type SharedContentEncoder = Arc<dyn ContentEncoderInterface>;

/// `self::$encoders` beyond the default ones, in the order they were added.
static ENCODERS: LazyLock<RwLock<Vec<(String, SharedContentEncoder)>>> =
    LazyLock::new(|| RwLock::new(Vec::new()));

fn custom_encoder(name: &str) -> Option<SharedContentEncoder> {
    ENCODERS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, e)| Arc::clone(e))
}

/// The body of a [`TextPart`] (`resource|string|File`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// A string.
    String(Vec<u8>),
    /// A stream resource.
    Stream(Stream),
    /// A file read when the part is rendered.
    File(File),
}

impl From<&str> for Body {
    fn from(value: &str) -> Self {
        Self::String(value.as_bytes().to_vec())
    }
}

impl From<String> for Body {
    fn from(value: String) -> Self {
        Self::String(value.into_bytes())
    }
}

impl From<&[u8]> for Body {
    fn from(value: &[u8]) -> Self {
        Self::String(value.to_vec())
    }
}

impl From<Vec<u8>> for Body {
    fn from(value: Vec<u8>) -> Self {
        Self::String(value)
    }
}

impl From<Stream> for Body {
    fn from(value: Stream) -> Self {
        Self::Stream(value)
    }
}

impl From<File> for Body {
    fn from(value: File) -> Self {
        Self::File(value)
    }
}

/// PHP's text for a failed `file_get_contents()` or `fopen()`.
pub(crate) fn open_failure(function: &str, path: &[u8], error: &io::Error) -> String {
    let reason = match error.kind() {
        io::ErrorKind::NotFound => "No such file or directory".to_owned(),
        io::ErrorKind::PermissionDenied => "Permission denied".to_owned(),
        _ => error.to_string(),
    };
    format!(
        "{function}({}): Failed to open stream: {reason}",
        String::from_utf8_lossy(path)
    )
}

fn unable_to(what: &str) -> Error {
    Error::new(Class::Runtime, format!("Unable to {what}."))
}

/// `TextPart`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextPart {
    headers: Headers,
    body: Body,
    charset: Option<String>,
    subtype: String,
    disposition: Option<String>,
    name: Option<Vec<u8>>,
    /// `$encoding`: `None` when it is chosen from the disposition and the
    /// charset at rendering.
    encoding: Option<String>,
    /// `$seekable`: `None` unless the body is a stream.
    seekable: Option<bool>,
}

impl TextPart {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Part\\TextPart";

    /// `new TextPart($body, $charset, $subtype, $encoding)`.
    pub fn new(
        body: impl Into<Body>,
        charset: Option<&str>,
        subtype: &str,
        encoding: Option<&str>,
    ) -> Result<Self> {
        let body = body.into();
        if let Body::File(file) = &body {
            let p = path::to_path(file.get_path());
            let unreadable = p
                .as_ref()
                .is_some_and(|p| p.is_dir() || (p.is_file() && std::fs::File::open(p).is_err()));
            if unreadable {
                return Err(Error::new(
                    Class::InvalidArgument,
                    format!(
                        "Path \"{}\" is not readable.",
                        String::from_utf8_lossy(file.get_path())
                    ),
                ));
            }
        }
        let seekable = match &body {
            Body::Stream(stream) => Some(stream.is_seekable()),
            _ => None,
        };
        if let Some(encoding) = encoding
            && !DEFAULT_ENCODERS.contains(&encoding)
            && custom_encoder(encoding).is_none()
        {
            let mut names: Vec<String> = DEFAULT_ENCODERS.iter().map(|&n| n.to_owned()).collect();
            for (name, _) in ENCODERS
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
            {
                if !names.contains(name) {
                    names.push(name.clone());
                }
            }
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "The encoding must be one of \"{}\" (\"{encoding}\" given).",
                    names.join("\", \"")
                ),
            ));
        }
        Ok(Self {
            headers: Headers::default(),
            body,
            charset: charset.map(str::to_owned),
            subtype: subtype.to_owned(),
            disposition: None,
            name: None,
            encoding: encoding.map(str::to_owned),
            seekable,
        })
    }

    /// A part made from stored properties, as `unserialize()` restores it
    /// (no check of the encoding). The resolved encoding is stored for
    /// older versions, and payloads created before Symfony 8.2 do not say
    /// that it is explicit: the default is then an implicit one.
    pub(crate) fn from_raw(
        headers: Headers,
        body: Body,
        charset: Option<String>,
        subtype: String,
        disposition: Option<String>,
        name: Option<Vec<u8>>,
        (encoding, explicit_encoding): (String, bool),
    ) -> Self {
        let mut this = Self {
            headers,
            body,
            charset,
            subtype,
            disposition,
            name,
            encoding: Some(encoding),
            seekable: None,
        };
        if !explicit_encoding && this.encoding.as_deref() == Some(this.choose_encoding()) {
            this.encoding = None;
        }
        this
    }

    /// What `__serialize()` does first: a stream body becomes its
    /// contents.
    pub(crate) fn freeze_body(&mut self) -> Result<()> {
        if self.seekable.is_some() {
            self.body = Body::String(self.get_body()?);
            self.seekable = None;
        }
        Ok(())
    }

    /// `new TextPart($body)`: UTF-8 `text/plain`.
    pub fn plain(body: impl Into<Body>) -> Result<Self> {
        Self::new(body, Some("utf-8"), "plain", None)
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &Headers {
        &self.headers
    }

    /// `getHeaders()`, to change them.
    pub fn get_headers_mut(&mut self) -> &mut Headers {
        &mut self.headers
    }

    /// `getMediaType()`.
    #[expect(clippy::unused_self, reason = "a method of every part class")]
    pub fn get_media_type(&self) -> &'static str {
        "text"
    }

    /// `getMediaSubtype()`.
    pub fn get_media_subtype(&self) -> &str {
        &self.subtype
    }

    /// `setDisposition()`: `attachment`, `inline` or `form-data`.
    pub fn set_disposition(&mut self, disposition: &str) -> &mut Self {
        self.disposition = Some(disposition.to_owned());
        self
    }

    /// `getDisposition()`.
    pub fn get_disposition(&self) -> Option<&str> {
        self.disposition.as_deref()
    }

    /// `setName()`: the file name (used by `FormDataPart`).
    pub fn set_name(&mut self, name: impl AsRef<[u8]>) -> &mut Self {
        self.name = Some(name.as_ref().to_vec());
        self
    }

    /// `getName()`.
    pub fn get_name(&self) -> Option<&[u8]> {
        self.name.as_deref()
    }

    /// The charset (`$charset`).
    pub fn get_charset(&self) -> Option<&str> {
        self.charset.as_deref()
    }

    /// `$encoding`: the `Content-Transfer-Encoding` given to the
    /// constructor, if any.
    pub fn get_explicit_encoding(&self) -> Option<&str> {
        self.encoding.as_deref()
    }

    /// The `Content-Transfer-Encoding`: `$encoding`, else
    /// `chooseEncoding()`.
    pub fn get_encoding(&self) -> &str {
        self.encoding
            .as_deref()
            .unwrap_or_else(|| self.choose_encoding())
    }

    /// `chooseEncoding()`.
    fn choose_encoding(&self) -> &'static str {
        if self.disposition.as_deref() == Some("form-data") {
            "8bit"
        } else if self.charset.is_none() {
            "base64"
        } else {
            "quoted-printable"
        }
    }

    /// The body as given.
    pub fn body(&self) -> &Body {
        &self.body
    }

    /// `getBody()`: the bytes (a file is read now; a stream from its start,
    /// but that of a `form-data` part that only goes forward).
    pub fn get_body(&self) -> Result<Vec<u8>> {
        match &self.body {
            Body::File(file) => {
                let read = path::to_path(file.get_path())
                    .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
                    .and_then(std::fs::read);
                read.map_err(|e| {
                    Error::new(
                        Class::InvalidArgument,
                        open_failure("file_get_contents", file.get_path(), &e),
                    )
                })
            }
            Body::String(bytes) => Ok(bytes.clone()),
            Body::Stream(stream) => {
                self.rewind_body(stream)?;
                stream
                    .read_rest()
                    .map_err(|_| unable_to("read the content stream"))
            }
        }
    }

    /// `rewindBody()`: a stream that only goes forward is read into memory
    /// first, except that of a `form-data` part. Upstream gives the part a
    /// copy of the stream; here the stream itself keeps its bytes, so all
    /// the parts that share it can read it again.
    fn rewind_body(&self, stream: &Stream) -> Result<()> {
        let mut seekable = self.seekable == Some(true);
        if !seekable && self.disposition.as_deref() != Some("form-data") {
            stream
                .buffer()
                .map_err(|_| unable_to("copy the message body stream"))?;
            seekable = true;
        }
        if seekable {
            stream
                .rewind()
                .map_err(|_| unable_to("rewind the content stream"))?;
        }
        Ok(())
    }

    fn encoder(&self) -> Result<SharedContentEncoder> {
        match self.get_encoding() {
            "8bit" => Ok(Arc::new(EightBitContentEncoder)),
            "quoted-printable" => Ok(Arc::new(QpContentEncoder)),
            "base64" => Ok(Arc::new(Base64ContentEncoder)),
            "binary" => {
                Ok(custom_encoder("binary").unwrap_or_else(|| Arc::new(EightBitContentEncoder)))
            }
            name => custom_encoder(name).ok_or_else(|| {
                Error::new(
                    Class::Logic,
                    format!("No content encoder is registered for \"{name}\"."),
                )
            }),
        }
    }

    /// `bodyToString()`: the encoded body.
    pub fn body_to_string(&self) -> Result<Vec<u8>> {
        self.encoder()?
            .encode_string(&self.get_body()?, self.charset.as_deref(), 0, 0)
    }

    /// `bodyToIterable()`: the encoded body in chunks.
    pub fn body_to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        let encoder = self.encoder()?;
        match &self.body {
            Body::File(file) => {
                let mut handle = path::to_path(file.get_path())
                    .and_then(|p| std::fs::File::open(p).ok())
                    .ok_or_else(|| {
                        Error::new(
                            Class::InvalidArgument,
                            format!(
                                "Unable to open path \"{}\".",
                                String::from_utf8_lossy(file.get_path())
                            ),
                        )
                    })?;
                encoder.encode_byte_stream(&mut handle, 0)
            }
            Body::Stream(stream) => {
                self.rewind_body(stream)?;
                stream
                    .with_reader(|reader| encoder.encode_byte_stream(reader, 0))
                    .map_err(|_| unable_to("read the content stream"))?
            }
            Body::String(bytes) => Ok(vec![encoder.encode_string(bytes, Some("utf-8"), 0, 0)?]),
        }
    }

    /// `getPreparedHeaders()` with the media type of the class (a
    /// `DataPart`'s is its own).
    pub(crate) fn prepared_headers_as(&self, media_type: &str, subtype: &str) -> Result<Headers> {
        let mut headers = self.headers.clone();
        let content_type = HeaderBody::Text(format!("{media_type}/{subtype}").into_bytes());
        // AbstractPart's, then TextPart's (the same value).
        headers.set_header_body(HeaderType::Parameterized, "Content-Type", content_type)?;
        if let Some(charset) = self
            .charset
            .as_deref()
            .filter(|c| !c.is_empty() && *c != "0")
        {
            headers.set_header_parameter("Content-Type", "charset", Some(charset.as_bytes()))?;
        }
        let name = self.name.as_deref().filter(|n| !n.is_empty());
        if let Some(name) = name
            && self.disposition.as_deref() != Some("form-data")
        {
            headers.set_header_parameter("Content-Type", "name", Some(name))?;
        }
        headers.set_header_body(
            HeaderType::Text,
            "Content-Transfer-Encoding",
            HeaderBody::Text(self.get_encoding().as_bytes().to_vec()),
        )?;
        if !headers.has("Content-Disposition")
            && let Some(disposition) = &self.disposition
        {
            headers.set_header_body(
                HeaderType::Parameterized,
                "Content-Disposition",
                HeaderBody::Text(disposition.clone().into_bytes()),
            )?;
            if let Some(name) = name {
                headers.set_header_parameter("Content-Disposition", "name", Some(name))?;
            }
        }
        Ok(headers)
    }

    /// `getPreparedHeaders()`.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        self.prepared_headers_as(self.get_media_type(), self.get_media_subtype())
    }

    /// `asDebugString()` with the media type of the class.
    pub(crate) fn debug_string_as(&self, media_type: &str, subtype: &str) -> String {
        let mut str = format!("{media_type}/{subtype}");
        if let Some(charset) = &self.charset {
            str.push_str(" charset: ");
            str.push_str(charset);
        }
        if let Some(disposition) = &self.disposition {
            str.push_str(" disposition: ");
            str.push_str(disposition);
        }
        str
    }

    /// `asDebugString()`.
    pub fn as_debug_string(&self) -> String {
        self.debug_string_as(self.get_media_type(), self.get_media_subtype())
    }

    /// `toString()`: the prepared headers, CRLF and the encoded body.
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

    /// `TextPart::addEncoder($encoder)`: refuses to replace a default one.
    pub fn add_encoder(encoder: SharedContentEncoder) -> Result<()> {
        let name = encoder.get_name();
        if NON_OVERRIDABLE_ENCODERS.contains(&name) {
            return Err(Error::new(
                Class::InvalidArgument,
                "You are not allowed to change the default encoders (\"quoted-printable\", \"base64\", and \"8bit\").",
            ));
        }
        let mut encoders = ENCODERS.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(slot) = encoders.iter_mut().find(|(n, _)| n == name) {
            slot.1 = encoder;
        } else {
            encoders.push((name.to_owned(), encoder));
        }
        Ok(())
    }
}
