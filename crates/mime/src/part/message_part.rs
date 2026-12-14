//! Port of Symfony\Component\Mime\Part\MessagePart.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Part/MessagePart.php

use super::DataPart;
use crate::exception::Result;
use crate::header::{HeaderBody, Headers};
use crate::message::AnyMessage;

/// `MessagePart`: a message attached to another (`message/rfc822`).
#[derive(Debug, Clone, PartialEq)]
pub struct MessagePart {
    data: DataPart,
    message: AnyMessage,
}

impl MessagePart {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Part\\MessagePart";

    /// `new MessagePart($message)`: named after the message's subject
    /// (`email.eml` for a raw message).
    pub fn new(message: impl Into<AnyMessage>) -> Result<Self> {
        let message = message.into();
        let mut name = match message.as_message() {
            Some(m) => match m.get_headers().get_header_body("Subject") {
                Some(HeaderBody::Text(subject)) => subject,
                _ => Vec::new(),
            },
            None => b"email".to_vec(),
        };
        name.extend_from_slice(b".eml");
        Ok(Self {
            data: DataPart::new("", Some(&name), None, None)?,
            message,
        })
    }

    /// The message.
    pub fn get_message(&self) -> &AnyMessage {
        &self.message
    }

    /// The `DataPart` this part is.
    pub fn as_data_part(&self) -> &DataPart {
        &self.data
    }

    /// The `DataPart` this part is, to change it.
    pub fn as_data_part_mut(&mut self) -> &mut DataPart {
        &mut self.data
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &Headers {
        self.data.get_headers()
    }

    /// `getHeaders()`, to change them.
    pub fn get_headers_mut(&mut self) -> &mut Headers {
        self.data.get_headers_mut()
    }

    /// `getMediaType()`.
    #[expect(clippy::unused_self, reason = "a method of every part class")]
    pub fn get_media_type(&self) -> &'static str {
        "message"
    }

    /// `getMediaSubtype()`.
    #[expect(clippy::unused_self, reason = "a method of every part class")]
    pub fn get_media_subtype(&self) -> &'static str {
        "rfc822"
    }

    /// `getBody()`: the message as a string.
    pub fn get_body(&self) -> Result<Vec<u8>> {
        self.message.to_string()
    }

    /// `bodyToString()`: the message, not encoded.
    pub fn body_to_string(&self) -> Result<Vec<u8>> {
        self.get_body()
    }

    /// `bodyToIterable()`.
    pub fn body_to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        self.message.to_iterable()
    }

    /// `getPreparedHeaders()`.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        self.data
            .prepared_headers_as(self.get_media_type(), self.get_media_subtype())
    }

    /// `asDebugString()`.
    pub fn as_debug_string(&self) -> String {
        self.data
            .debug_string_as(self.get_media_type(), self.get_media_subtype())
    }

    /// `getContentId()`.
    pub fn get_content_id(&self) -> Result<String> {
        self.data.get_content_id()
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
