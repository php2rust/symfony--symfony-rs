//! Port of Symfony\Component\Mime\Message.
//!
//! A `Message` is a value: `clone` copies its headers and body, as PHP's
//! `__clone()` does. `toIterable()`'s generator is the list of chunks it
//! yields. [`AnyMessage`] is a `RawMessage` of any class.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Message.php

use crate::address::Address;
use crate::email::Email;
use crate::exception::{Class, Error, Result};
use crate::header::{Header, HeaderBody, Headers};
use crate::part::{Part, TextPart, random_hex};
use crate::raw_message::RawMessage;

fn logic(message: &str) -> Error {
    Error::new(Class::Logic, message)
}

/// `Message`: headers and an optional body part.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    headers: Headers,
    body: Option<Part>,
}

impl Default for Message {
    fn default() -> Self {
        Self::new(None, None)
    }
}

/// The addresses of a `MailboxListHeader`, or `None`.
fn mailbox_list(header: Option<&Header>) -> Option<Vec<Address>> {
    match header {
        Some(Header::MailboxList(h)) => Some(h.get_addresses()),
        _ => None,
    }
}

/// The address of a `MailboxHeader`, or `None`.
fn mailbox(header: Option<&Header>) -> Option<&Address> {
    match header {
        Some(Header::Mailbox(h)) => Some(h.get_address()),
        _ => None,
    }
}

/// PHP's `!$header?->getBody()`: no header, or an empty body.
fn empty_body(header: Option<&Header>) -> bool {
    header.is_none_or(|h| match h.get_body() {
        HeaderBody::Text(t) => t.is_empty() || t == b"0",
        HeaderBody::Addresses(a) => a.is_empty(),
        HeaderBody::AddressList(a) => a.is_empty(),
        HeaderBody::Ids(i) => i.is_empty(),
        HeaderBody::Date(_) | HeaderBody::Address(_) => false,
    })
}

impl Message {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Message";

    /// `new Message($headers, $body)`: the headers are copied.
    pub fn new(headers: Option<Headers>, body: Option<Part>) -> Self {
        Self {
            headers: headers.unwrap_or_default(),
            body,
        }
    }

    /// `setBody()`.
    pub fn set_body(&mut self, body: Option<Part>) -> &mut Self {
        self.body = body;
        self
    }

    /// `getBody()`.
    pub fn get_body(&self) -> Option<&Part> {
        self.body.as_ref()
    }

    /// `$body`, to change it in place.
    pub(crate) fn get_body_mut(&mut self) -> Option<&mut Part> {
        self.body.as_mut()
    }

    /// `setHeaders()`.
    pub fn set_headers(&mut self, headers: Headers) -> &mut Self {
        self.headers = headers;
        self
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &Headers {
        &self.headers
    }

    /// `getHeaders()`, to change them.
    pub fn get_headers_mut(&mut self) -> &mut Headers {
        &mut self.headers
    }

    /// `getPreparedHeaders()`: a copy with `From` (from `Sender`),
    /// `MIME-Version`, `Date`, `Sender` (when there are several `From`
    /// addresses) and `Message-ID` added, and without `Bcc`.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        let mut headers = self.headers.clone();

        if !headers.has("From") {
            let Some(sender) = mailbox(headers.get("Sender")).cloned() else {
                return Err(logic(
                    "An email must have a \"From\" or a \"Sender\" header.",
                ));
            };
            headers.add_mailbox_list_header("From", [sender])?;
        }

        if !headers.has("MIME-Version") {
            headers.add_text_header("MIME-Version", "1.0")?;
        }

        if !headers.has("Date") {
            headers.add_date_header("Date", crate::php::clock_now())?;
        }

        // determine the "real" sender
        if !headers.has("Sender")
            && let Some(froms) = mailbox_list(headers.get("From"))
            && let [first, _, ..] = froms.as_slice()
        {
            let first = first.clone();
            headers.add_mailbox_header("Sender", first)?;
        }

        if !headers.has("Message-ID") {
            headers.add_id_header("Message-ID", [self.generate_message_id()?])?;
        }

        // remove the Bcc field which should NOT be part of the sent message
        headers.remove("Bcc");

        Ok(headers)
    }

    /// `toString()`: the prepared headers and the body (an empty
    /// `TextPart` when there is none).
    pub fn to_string(&self) -> Result<Vec<u8>> {
        let mut string = self.get_prepared_headers()?.to_string()?;
        match &self.body {
            Some(body) => string.extend_from_slice(&body.to_string()?),
            None => string.extend_from_slice(&TextPart::plain("")?.to_string()?),
        }
        Ok(string)
    }

    /// `toIterable()`.
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        let mut chunks = vec![self.get_prepared_headers()?.to_string()?];
        match &self.body {
            Some(body) => chunks.extend(body.to_iterable()?),
            None => chunks.extend(TextPart::plain("")?.to_iterable()?),
        }
        Ok(chunks)
    }

    /// `ensureValidity()`: a recipient and a sender are needed.
    pub fn ensure_validity(&self) -> Result<()> {
        let h = &self.headers;
        if empty_body(h.get("To")) && empty_body(h.get("Cc")) && empty_body(h.get("Bcc")) {
            return Err(logic(
                "An email must have a \"To\", \"Cc\", or \"Bcc\" header.",
            ));
        }
        if empty_body(h.get("From")) && empty_body(h.get("Sender")) {
            return Err(logic(
                "An email must have a \"From\" or a \"Sender\" header.",
            ));
        }
        Ok(())
    }

    /// `generateMessageId()`: 16 random bytes in hex and the sender's
    /// domain.
    pub fn generate_message_id(&self) -> Result<String> {
        let sender = if self.headers.has("Sender") {
            mailbox(self.headers.get("Sender")).cloned()
        } else if self.headers.has("From") {
            match mailbox_list(self.headers.get("From")).and_then(|f| f.into_iter().next()) {
                Some(first) => Some(first),
                None => {
                    return Err(logic(
                        "A \"From\" header must have at least one email address.",
                    ));
                }
            }
        } else {
            return Err(logic(
                "An email must have a \"From\" or a \"Sender\" header.",
            ));
        };
        let address = sender.as_ref().map_or(&[][..], Address::get_address);
        let domain = address
            .iter()
            .position(|&b| b == b'@')
            .map_or(&[][..], |at| &address[at..]);
        Ok(format!(
            "{}{}",
            random_hex(16)?,
            String::from_utf8_lossy(domain)
        ))
    }
}

/// A `RawMessage` of any class (`RawMessage $message` parameters).
#[derive(Debug, Clone, PartialEq)]
pub enum AnyMessage {
    /// A `RawMessage`.
    Raw(RawMessage),
    /// A `Message`.
    Message(Box<Message>),
    /// An `Email` or a `DraftEmail`.
    Email(Box<Email>),
}

impl From<Email> for AnyMessage {
    fn from(email: Email) -> Self {
        Self::Email(Box::new(email))
    }
}

impl From<RawMessage> for AnyMessage {
    fn from(message: RawMessage) -> Self {
        Self::Raw(message)
    }
}

impl From<Message> for AnyMessage {
    fn from(message: Message) -> Self {
        Self::Message(Box::new(message))
    }
}

impl AnyMessage {
    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        match self {
            Self::Raw(m) => m.to_string(),
            Self::Message(m) => m.to_string(),
            Self::Email(m) => m.to_string(),
        }
    }

    /// `toIterable()`.
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        match self {
            Self::Raw(m) => m.to_iterable(),
            Self::Message(m) => m.to_iterable(),
            Self::Email(m) => m.to_iterable(),
        }
    }

    /// `ensureValidity()`.
    pub fn ensure_validity(&self) -> Result<()> {
        match self {
            Self::Raw(m) => m.ensure_validity(),
            Self::Message(m) => m.ensure_validity(),
            Self::Email(m) => m.ensure_validity(),
        }
    }

    /// The `Message`, when it is one (`instanceof Message`).
    pub fn as_message(&self) -> Option<&Message> {
        match self {
            Self::Message(m) => Some(m),
            Self::Email(m) => Some(m.as_message()),
            Self::Raw(_) => None,
        }
    }
}
