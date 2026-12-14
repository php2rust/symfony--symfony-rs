//! Port of Symfony\Component\Mime\Part\SMimePart.
//!
//! An iterable body is a list of chunks, kept as one string once read.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/SMimePart.php

use crate::exception::Result;
use crate::header::{HeaderBody, HeaderType, Headers};

/// `SMimePart`: a signed or encrypted body (S/MIME).
#[derive(Debug, Clone, PartialEq)]
pub struct SMimePart {
    headers: Headers,
    body: Vec<u8>,
    media_type: String,
    subtype: String,
    parameters: Vec<(String, Option<Vec<u8>>)>,
}

impl SMimePart {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Part\\SMimePart";

    /// `new SMimePart($body, $type, $subtype, $parameters)`.
    pub fn new<K: AsRef<str>, V: AsRef<[u8]>>(
        body: impl AsRef<[u8]>,
        media_type: &str,
        subtype: &str,
        parameters: impl IntoIterator<Item = (K, Option<V>)>,
    ) -> Self {
        Self {
            headers: Headers::default(),
            body: body.as_ref().to_vec(),
            media_type: media_type.to_owned(),
            subtype: subtype.to_owned(),
            parameters: parameters
                .into_iter()
                .map(|(k, v)| (k.as_ref().to_owned(), v.map(|v| v.as_ref().to_vec())))
                .collect(),
        }
    }

    /// `new SMimePart($chunks, ...)`: an iterable body, joined.
    pub fn from_chunks<K: AsRef<str>, V: AsRef<[u8]>>(
        chunks: impl IntoIterator<Item = Vec<u8>>,
        media_type: &str,
        subtype: &str,
        parameters: impl IntoIterator<Item = (K, Option<V>)>,
    ) -> Self {
        let body: Vec<u8> = chunks.into_iter().flatten().collect();
        Self::new(body, media_type, subtype, parameters)
    }

    /// `$body`.
    pub(crate) fn body(&self) -> &[u8] {
        &self.body
    }

    /// `$parameters`.
    pub fn get_parameters(&self) -> &[(String, Option<Vec<u8>>)] {
        &self.parameters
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
    pub fn get_media_type(&self) -> &str {
        &self.media_type
    }

    /// `getMediaSubtype()`.
    pub fn get_media_subtype(&self) -> &str {
        &self.subtype
    }

    /// `bodyToString()`.
    pub fn body_to_string(&self) -> Vec<u8> {
        self.body.clone()
    }

    /// `bodyToIterable()`.
    pub fn body_to_iterable(&self) -> Vec<Vec<u8>> {
        vec![self.body.clone()]
    }

    /// `getPreparedHeaders()`: `Content-Type` with the parameters.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        let mut headers = self.headers.clone();
        headers.set_header_body(
            HeaderType::Parameterized,
            "Content-Type",
            HeaderBody::Text(format!("{}/{}", self.media_type, self.subtype).into_bytes()),
        )?;
        for (name, value) in &self.parameters {
            headers.set_header_parameter("Content-Type", name, value.as_deref())?;
        }
        Ok(headers)
    }

    /// `asDebugString()`.
    pub fn as_debug_string(&self) -> String {
        format!("{}/{}", self.media_type, self.subtype)
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        let mut string = self.get_prepared_headers()?.to_string()?;
        string.extend_from_slice(b"\r\n");
        string.extend_from_slice(&self.body);
        Ok(string)
    }

    /// `toIterable()`.
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        Ok(vec![
            self.get_prepared_headers()?.to_string()?,
            b"\r\n".to_vec(),
            self.body.clone(),
        ])
    }
}
