//! Port of Symfony\Component\Mime\Email and Symfony\Component\Mime\DraftEmail.
//!
//! An [`Email`] is a [`Message`] (PHP's parent class) with text and HTML
//! bodies and attachments; its body is generated from them on first use and
//! kept until one of them changes. `DraftEmail` is an `Email` made with
//! [`Email::draft`]: it carries `X-Unsent: 1` and adds no sender, date or
//! message id to its prepared headers.
//!
//! PHP's attachments are objects that the generated body shares: making the
//! body names and inlines the attachments that the HTML refers to, and
//! `new RelatedPart()` gives them a `Content-ID` header. This port keeps
//! the attachments and the body cache behind a lock so that `getBody()`
//! changes them in the same way.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Email.php DraftEmail.php

use std::sync::{Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::date::DateTimeImmutable;

use crate::address::{Address, AddressArg};
use crate::email_subclass::EmailSubclass;
use crate::exception::{Class, Error, Result};
use crate::header::{Header, HeaderBody, HeaderType, Headers};
use crate::message::Message;
use crate::part::{Body, DataPart, File, MultipartPart, Part, TextPart, ensure_content_id};

/// `Email::PRIORITY_HIGHEST`.
pub const PRIORITY_HIGHEST: i64 = 1;
/// `Email::PRIORITY_HIGH`.
pub const PRIORITY_HIGH: i64 = 2;
/// `Email::PRIORITY_NORMAL`.
pub const PRIORITY_NORMAL: i64 = 3;
/// `Email::PRIORITY_LOW`.
pub const PRIORITY_LOW: i64 = 4;
/// `Email::PRIORITY_LOWEST`.
pub const PRIORITY_LOWEST: i64 = 5;

/// `PRIORITY_MAP`.
const PRIORITY_MAP: [&str; 5] = ["Highest", "High", "Normal", "Low", "Lowest"];

/// What `getBody()` changes: the attachments and the generated body.
#[derive(Debug, Clone, Default)]
struct Generated {
    attachments: Vec<DataPart>,
    /// `$cachedBody`.
    cached_body: Option<Part>,
}

/// `Email` (and `DraftEmail`).
#[derive(Debug)]
pub struct Email {
    message: Message,
    draft: bool,
    text: Option<Body>,
    text_charset: Option<String>,
    html: Option<Body>,
    html_charset: Option<String>,
    generated: Mutex<Generated>,
    /// The state of a PHP subclass (`TemplatedEmail`).
    subclass: Option<Box<dyn EmailSubclass>>,
}

impl Clone for Email {
    fn clone(&self) -> Self {
        Self {
            message: self.message.clone(),
            draft: self.draft,
            text: self.text.clone(),
            text_charset: self.text_charset.clone(),
            html: self.html.clone(),
            html_charset: self.html_charset.clone(),
            generated: Mutex::new(self.lock().clone()),
            subclass: self.subclass.as_ref().map(|subclass| subclass.clone_box()),
        }
    }
}

/// `assertEquals()` of two e-mails whose `$cachedBody` was set to `null`:
/// the body cache is not compared.
impl PartialEq for Email {
    fn eq(&self, other: &Self) -> bool {
        self.message == other.message
            && self.draft == other.draft
            && self.text == other.text
            && self.text_charset == other.text_charset
            && self.html == other.html
            && self.html_charset == other.html_charset
            && self.lock().attachments == other.lock().attachments
            && match (&self.subclass, &other.subclass) {
                (None, None) => true,
                (Some(a), Some(b)) => a.eq_dyn(b.as_ref()),
                _ => false,
            }
    }
}

impl Default for Email {
    fn default() -> Self {
        Self::new(None, None)
    }
}

fn logic(message: &str) -> Error {
    Error::new(Class::Logic, message)
}

/// PHP's `Error` for a method a header class does not have.
fn undefined_method(header: &Header, method: &str) -> Error {
    Error::new(
        Class::NotPorted,
        format!("Call to undefined method {}::{method}()", header.class()),
    )
}

/// The body check of `text()` and `html()`: a string, a resource or null.
fn check_body(body: Option<&Body>) -> Result<()> {
    if let Some(Body::File(_)) = body {
        return Err(Error::new(
            Class::Type,
            format!(
                "The body must be a string, a resource or null (got \"{}\").",
                "Symfony\\Component\\Mime\\Part\\File"
            ),
        ));
    }
    Ok(())
}

impl Email {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Email";
    pub const DRAFT_CLASS: &'static str = "Symfony\\Component\\Mime\\DraftEmail";

    /// `new Email($headers, $body)`.
    pub fn new(headers: Option<Headers>, body: Option<Part>) -> Self {
        Self {
            message: Message::new(headers, body),
            draft: false,
            text: None,
            text_charset: None,
            html: None,
            html_charset: None,
            generated: Mutex::new(Generated::default()),
            subclass: None,
        }
    }

    /// `new DraftEmail($headers, $body)`: adds `X-Unsent: 1`.
    pub fn draft(headers: Option<Headers>, body: Option<Part>) -> Result<Self> {
        let mut email = Self::new(headers, body);
        email.draft = true;
        email
            .message
            .get_headers_mut()
            .add_text_header("X-Unsent", "1")?;
        Ok(email)
    }

    /// An e-mail made from stored properties, as `unserialize()` restores
    /// it.
    pub(crate) fn from_raw(
        message: Message,
        draft: bool,
        text: (Option<Body>, Option<String>),
        html: (Option<Body>, Option<String>),
        attachments: Vec<DataPart>,
    ) -> Self {
        Self {
            message,
            draft,
            text: text.0,
            text_charset: text.1,
            html: html.0,
            html_charset: html.1,
            generated: Mutex::new(Generated {
                attachments,
                cached_body: None,
            }),
            subclass: None,
        }
    }

    /// The e-mail as an instance of a PHP subclass, whose state is
    /// `subclass`.
    #[must_use]
    pub fn with_subclass(mut self, subclass: Box<dyn EmailSubclass>) -> Self {
        self.subclass = Some(subclass);
        self
    }

    /// The state of the PHP subclass, if any.
    pub fn subclass(&self) -> Option<&dyn EmailSubclass> {
        self.subclass.as_deref()
    }

    /// The state of the PHP subclass, if any, to change.
    pub fn subclass_mut(&mut self) -> Option<&mut (dyn EmailSubclass + 'static)> {
        self.subclass.as_deref_mut()
    }

    /// The state of the PHP subclass, if it is a `T`.
    pub fn subclass_of<T: EmailSubclass>(&self) -> Option<&T> {
        self.subclass()?.as_any().downcast_ref()
    }

    /// The state of the PHP subclass, if it is a `T`, to change.
    pub fn subclass_of_mut<T: EmailSubclass>(&mut self) -> Option<&mut T> {
        self.subclass_mut()?.as_any_mut().downcast_mut()
    }

    /// `$email instanceof $class`.
    pub fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.subclass().is_some_and(|subclass| {
            subclass
                .ancestry()
                .iter()
                .any(|c| c.eq_ignore_ascii_case(class))
        }) || [
            self.class(),
            Self::CLASS,
            Message::CLASS,
            crate::raw_message::RawMessage::CLASS,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class))
    }

    /// The PHP class.
    pub fn class(&self) -> &'static str {
        if let Some(subclass) = &self.subclass {
            return subclass.class();
        }
        if self.draft {
            Self::DRAFT_CLASS
        } else {
            Self::CLASS
        }
    }

    /// Whether this is a `DraftEmail`.
    pub fn is_draft(&self) -> bool {
        self.draft
    }

    fn lock(&self) -> MutexGuard<'_, Generated> {
        self.generated
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The `Message` this e-mail is.
    pub fn as_message(&self) -> &Message {
        &self.message
    }

    /// `getHeaders()`.
    pub fn get_headers(&self) -> &Headers {
        self.message.get_headers()
    }

    /// `getHeaders()`, to change them.
    pub fn get_headers_mut(&mut self) -> &mut Headers {
        self.message.get_headers_mut()
    }

    /// `setHeaders()`.
    pub fn set_headers(&mut self, headers: Headers) -> &mut Self {
        self.message.set_headers(headers);
        self
    }

    /// `setBody()`.
    pub fn set_body(&mut self, body: Option<Part>) -> &mut Self {
        self.message.set_body(body);
        self
    }

    fn set_header_body(
        &mut self,
        kind: HeaderType,
        name: &str,
        body: HeaderBody,
    ) -> Result<&mut Self> {
        self.message
            .get_headers_mut()
            .set_header_body(kind, name, body)?;
        Ok(self)
    }

    /// `subject()`.
    pub fn subject(&mut self, subject: impl AsRef<[u8]>) -> Result<&mut Self> {
        self.set_header_body(
            HeaderType::Text,
            "Subject",
            HeaderBody::Text(subject.as_ref().to_vec()),
        )
    }

    /// `getSubject()`.
    pub fn get_subject(&self) -> Option<Vec<u8>> {
        match self.get_headers().get_header_body("Subject") {
            Some(HeaderBody::Text(subject)) => Some(subject),
            _ => None,
        }
    }

    /// `date()`.
    pub fn date(&mut self, date: DateTimeImmutable) -> Result<&mut Self> {
        self.set_header_body(HeaderType::Date, "Date", HeaderBody::Date(date))
    }

    /// `getDate()`.
    pub fn get_date(&self) -> Option<DateTimeImmutable> {
        match self.get_headers().get_header_body("Date") {
            Some(HeaderBody::Date(date)) => Some(date),
            _ => None,
        }
    }

    /// `returnPath()`.
    pub fn return_path(&mut self, address: impl Into<AddressArg>) -> Result<&mut Self> {
        let address = Address::create(address)?;
        self.set_header_body(
            HeaderType::Path,
            "Return-Path",
            HeaderBody::Address(address),
        )
    }

    /// `getReturnPath()`.
    pub fn get_return_path(&self) -> Option<Address> {
        self.header_address("Return-Path")
    }

    /// `sender()`.
    pub fn sender(&mut self, address: impl Into<AddressArg>) -> Result<&mut Self> {
        let address = Address::create(address)?;
        self.set_header_body(HeaderType::Mailbox, "Sender", HeaderBody::Address(address))
    }

    /// `getSender()`.
    pub fn get_sender(&self) -> Option<Address> {
        self.header_address("Sender")
    }

    fn header_address(&self, name: &str) -> Option<Address> {
        match self.get_headers().get_header_body(name) {
            Some(HeaderBody::Address(address)) => Some(address),
            _ => None,
        }
    }

    fn header_addresses(&self, name: &str) -> Vec<Address> {
        match self.get_headers().get_header_body(name) {
            Some(HeaderBody::Addresses(addresses)) => addresses,
            _ => Vec::new(),
        }
    }

    /// `addListAddressHeaderBody()`.
    fn add_list_address_header_body<T: Into<AddressArg>>(
        &mut self,
        name: &str,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        let addresses = Address::create_array(addresses)?;
        match self.get_headers_mut().get_mut(name) {
            None => self.set_list_address_header_body(name, addresses),
            Some(Header::MailboxList(header)) => {
                header.add_addresses(addresses);
                Ok(self)
            }
            Some(header) => Err(undefined_method(header, "addAddresses")),
        }
    }

    /// `setListAddressHeaderBody()`.
    fn set_list_address_header_body<T: Into<AddressArg>>(
        &mut self,
        name: &str,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        let addresses = Address::create_array(addresses)?;
        let headers = self.get_headers_mut();
        match headers.get_mut(name) {
            Some(Header::MailboxList(header)) => header.set_addresses(addresses),
            Some(header) => return Err(undefined_method(header, "setAddresses")),
            None => {
                headers.add_mailbox_list_header(name, addresses)?;
            }
        }
        Ok(self)
    }

    /// `addFrom()`.
    pub fn add_from<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.add_list_address_header_body("From", addresses)
    }

    /// `from()`: at least one address.
    pub fn from<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        let addresses: Vec<AddressArg> = addresses.into_iter().map(Into::into).collect();
        if addresses.is_empty() {
            return Err(logic(
                "\"from()\" must be called with at least one address.",
            ));
        }
        self.set_list_address_header_body("From", addresses)
    }

    /// `getFrom()`.
    pub fn get_from(&self) -> Vec<Address> {
        self.header_addresses("From")
    }

    /// `addReplyTo()`.
    pub fn add_reply_to<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.add_list_address_header_body("Reply-To", addresses)
    }

    /// `replyTo()`.
    pub fn reply_to<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.set_list_address_header_body("Reply-To", addresses)
    }

    /// `getReplyTo()`.
    pub fn get_reply_to(&self) -> Vec<Address> {
        self.header_addresses("Reply-To")
    }

    /// `addTo()`.
    pub fn add_to<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.add_list_address_header_body("To", addresses)
    }

    /// `to()`.
    pub fn to<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.set_list_address_header_body("To", addresses)
    }

    /// `getTo()`.
    pub fn get_to(&self) -> Vec<Address> {
        self.header_addresses("To")
    }

    /// `addCc()`.
    pub fn add_cc<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.add_list_address_header_body("Cc", addresses)
    }

    /// `cc()`.
    pub fn cc<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.set_list_address_header_body("Cc", addresses)
    }

    /// `getCc()`.
    pub fn get_cc(&self) -> Vec<Address> {
        self.header_addresses("Cc")
    }

    /// `addBcc()`.
    pub fn add_bcc<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.add_list_address_header_body("Bcc", addresses)
    }

    /// `bcc()`.
    pub fn bcc<T: Into<AddressArg>>(
        &mut self,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        self.set_list_address_header_body("Bcc", addresses)
    }

    /// `getBcc()`.
    pub fn get_bcc(&self) -> Vec<Address> {
        self.header_addresses("Bcc")
    }

    /// `priority()`: 1 (highest) to 5 (lowest); other values are clamped.
    pub fn priority(&mut self, priority: i64) -> Result<&mut Self> {
        let priority = priority.clamp(PRIORITY_HIGHEST, PRIORITY_LOWEST);
        let name = usize::try_from(priority - 1)
            .ok()
            .and_then(|i| PRIORITY_MAP.get(i))
            .copied()
            .unwrap_or_default();
        self.set_header_body(
            HeaderType::Text,
            "X-Priority",
            HeaderBody::Text(format!("{priority} ({name})").into_bytes()),
        )
    }

    /// `getPriority()`: `sscanf($priority, '%[1-5]')`, the leading run of
    /// the digits 1 to 5 as an integer, or 3. A run too long for an
    /// integer gives 3 too.
    pub fn get_priority(&self) -> i64 {
        let header = match self.get_headers().get_header_body("X-Priority") {
            Some(HeaderBody::Text(text)) => text,
            _ => Vec::new(),
        };
        let run = header
            .iter()
            .position(|b| !(b'1'..=b'5').contains(b))
            .unwrap_or(header.len());
        std::str::from_utf8(&header[..run])
            .ok()
            .and_then(|digits| digits.parse().ok())
            .unwrap_or(PRIORITY_NORMAL)
    }

    /// What `__serialize()` does first: a stream body becomes its
    /// contents (`(new TextPart($text))->getBody()`).
    pub(crate) fn freeze_bodies(&mut self) -> Result<()> {
        for body in [&mut self.text, &mut self.html] {
            if let Some(Body::Stream(stream)) = body {
                let part = TextPart::plain(Body::Stream(stream.clone()))?;
                *body = Some(Body::String(part.get_body()?));
            }
        }
        Ok(())
    }

    /// The message state, to change it in place.
    pub(crate) fn message_mut(&mut self) -> &mut Message {
        &mut self.message
    }

    /// `text($body, $charset)`: a string, a stream or `None`.
    pub fn text(&mut self, body: Option<Body>, charset: &str) -> Result<&mut Self> {
        check_body(body.as_ref())?;
        self.lock().cached_body = None;
        self.text = body;
        self.text_charset = Some(charset.to_owned());
        Ok(self)
    }

    /// `getTextBody()`.
    pub fn get_text_body(&self) -> Option<&Body> {
        self.text.as_ref()
    }

    /// `getTextCharset()`.
    pub fn get_text_charset(&self) -> Option<&str> {
        self.text_charset.as_deref()
    }

    /// `html($body, $charset)`: a string, a stream or `None`.
    pub fn html(&mut self, body: Option<Body>, charset: &str) -> Result<&mut Self> {
        check_body(body.as_ref())?;
        self.lock().cached_body = None;
        self.html = body;
        self.html_charset = Some(charset.to_owned());
        Ok(self)
    }

    /// `getHtmlBody()`.
    pub fn get_html_body(&self) -> Option<&Body> {
        self.html.as_ref()
    }

    /// `getHtmlCharset()`.
    pub fn get_html_charset(&self) -> Option<&str> {
        self.html_charset.as_deref()
    }

    /// `attach($body, $name, $contentType)`.
    pub fn attach(
        &mut self,
        body: impl Into<Body>,
        name: Option<&[u8]>,
        content_type: Option<&str>,
    ) -> Result<&mut Self> {
        let part = DataPart::new(body, name, content_type, None)?;
        Ok(self.add_part(part))
    }

    /// `attachFromPath($path, $name, $contentType)`.
    pub fn attach_from_path(
        &mut self,
        path: impl AsRef<[u8]>,
        name: Option<&[u8]>,
        content_type: Option<&str>,
    ) -> Result<&mut Self> {
        let part = DataPart::new(File::new(path, None), name, content_type, None)?;
        Ok(self.add_part(part))
    }

    /// `embed($body, $name, $contentType)`.
    pub fn embed(
        &mut self,
        body: impl Into<Body>,
        name: Option<&[u8]>,
        content_type: Option<&str>,
    ) -> Result<&mut Self> {
        let mut part = DataPart::new(body, name, content_type, None)?;
        part.as_inline();
        Ok(self.add_part(part))
    }

    /// `embedFromPath($path, $name, $contentType)`.
    pub fn embed_from_path(
        &mut self,
        path: impl AsRef<[u8]>,
        name: Option<&[u8]>,
        content_type: Option<&str>,
    ) -> Result<&mut Self> {
        let mut part = DataPart::new(File::new(path, None), name, content_type, None)?;
        part.as_inline();
        Ok(self.add_part(part))
    }

    /// `addPart()`.
    pub fn add_part(&mut self, part: DataPart) -> &mut Self {
        let mut generated = self.lock();
        generated.cached_body = None;
        generated.attachments.push(part);
        drop(generated);
        self
    }

    /// `getAttachments()`.
    pub fn get_attachments(&self) -> Vec<DataPart> {
        self.lock().attachments.clone()
    }

    /// `getBody()`: the body set with `setBody()`, or the generated one.
    pub fn get_body(&self) -> Result<Part> {
        if let Some(body) = self.subclass().and_then(EmailSubclass::body) {
            return Ok(body);
        }
        if let Some(body) = self.message.get_body() {
            return Ok(body.clone());
        }
        self.generate_body()
    }

    /// The body generated body, if any (`$cachedBody`).
    pub fn get_cached_body(&self) -> Option<Part> {
        self.lock().cached_body.clone()
    }

    /// `ensureValidity()`: a body, not a draft, a recipient and a sender.
    pub fn ensure_validity(&self) -> Result<()> {
        self.ensure_body_valid(&self.lock())?;
        if let Some(HeaderBody::Text(unsent)) = self.get_headers().get_header_body("X-Unsent")
            && unsent == b"1"
        {
            return Err(logic("Cannot send messages marked as \"draft\"."));
        }
        self.message.ensure_validity()
    }

    fn ensure_body_valid(&self, generated: &Generated) -> Result<()> {
        if let Some(checked) = self
            .subclass()
            .and_then(|subclass| subclass.ensure_body_valid(self))
        {
            return checked;
        }
        if self.text.is_none()
            && self.html.is_none()
            && generated.attachments.is_empty()
            && self.message.get_body().is_none()
        {
            return Err(logic(
                "A message must have a text or an HTML part or attachments.",
            ));
        }
        Ok(())
    }

    /// `generateBody()` (private in PHP; the tests call it by reflection):
    /// the body made from the text, the HTML and the attachments.
    ///
    /// ```text
    /// multipart/mixed
    ///   multipart/related
    ///     multipart/alternative
    ///       text/plain
    ///       text/html
    ///     image/png (an attachment the HTML refers to)
    ///   application/pdf (another attachment)
    /// ```
    pub fn generate_body(&self) -> Result<Part> {
        let mut generated = self.lock();
        if let Some(body) = &generated.cached_body {
            return Ok(body.clone());
        }
        self.ensure_body_valid(&generated)?;

        // Keep one-shot bodies available if the rendered email is serialized or rebuilt later.
        for body in [&self.text, &self.html].into_iter().flatten() {
            if let Body::Stream(stream) = body
                && !stream.is_seekable()
            {
                // the stream keeps its bytes (TextPart::rewind_body())
                TextPart::plain(body.clone())?.get_body()?;
            }
        }

        let (html_part, other_parts, related_parts) =
            self.prepare_parts(&mut generated.attachments)?;

        let mut part = match &self.text {
            None => None,
            Some(text) => Some(Part::from(TextPart::new(
                text.clone(),
                self.text_charset.as_deref(),
                "plain",
                None,
            )?)),
        };
        if let Some(html_part) = html_part {
            part = Some(match part {
                Some(text_part) => MultipartPart::alternative([text_part, html_part.into()]).into(),
                None => html_part.into(),
            });
        }

        let mut related_parts = related_parts.into_iter().map(Part::from);
        if let Some(first) = related_parts.next() {
            let Some(main) = part.take() else {
                return Err(Error::new(
                    Class::Type,
                    "Symfony\\Component\\Mime\\Part\\Multipart\\RelatedPart::__construct(): Argument #1 ($mainPart) must be of type Symfony\\Component\\Mime\\Part\\AbstractPart, null given",
                ));
            };
            part = Some(MultipartPart::related(main, first, related_parts)?.into());
        }

        if !other_parts.is_empty() {
            let others = other_parts.into_iter().map(Part::from);
            part = Some(
                match part {
                    Some(part) => MultipartPart::mixed(std::iter::once(part).chain(others)),
                    None => MultipartPart::mixed(others),
                }
                .into(),
            );
        }

        let Some(part) = part else {
            return Err(logic(
                "A message must have a text or an HTML part or attachments.",
            ));
        };
        generated.cached_body = Some(part.clone());
        Ok(part)
    }

    /// `prepareParts()`: the HTML part (its `cid:` references to
    /// attachment names replaced by their content ids), the other
    /// attachments and the attachments the HTML refers to (named and
    /// inlined).
    fn prepare_parts(
        &self,
        attachments: &mut [DataPart],
    ) -> Result<(Option<TextPart>, Vec<DataPart>, Vec<DataPart>)> {
        let (references, html) = match &self.html {
            None => (Names::new(), None),
            Some(body) => {
                let html_part =
                    TextPart::new(body.clone(), self.html_charset.as_deref(), "html", None)?;
                let content = html_part.get_body()?;
                (cid_references(&content), Some(content))
            }
        };
        let mut names: Vec<&[u8]> = Vec::new();
        for reference in &references {
            let name = name_of(reference);
            if !names.contains(&name) {
                names.push(name);
            }
        }

        let mut other_parts = Vec::new();
        let mut related_parts: Vec<(&[u8], DataPart)> = Vec::new();
        'parts: for part in attachments.iter_mut() {
            for &name in &names {
                let same_name = part.get_name() == Some(name);
                if !same_name
                    && (!part.has_content_id() || part.get_content_id()?.as_bytes() != name)
                {
                    continue;
                }
                if related_parts.iter().any(|(n, _)| *n == name) {
                    continue 'parts;
                }

                let cid = part.get_content_id()?;
                let new_name = part
                    .get_name()
                    .map_or_else(|| cid.into_bytes(), <[u8]>::to_vec);
                part.set_name(new_name).as_inline();
                // what `new RelatedPart()` does to the shared object
                ensure_content_id(part.get_headers_mut())?;
                related_parts.push((name, part.clone()));

                continue 'parts;
            }

            other_parts.push(part.clone());
        }

        let mut cid_replacements: Vec<(&[u8], Vec<u8>)> = Vec::new();
        for reference in &references {
            let name = name_of(reference);
            if let Some((_, part)) = related_parts.iter_mut().find(|(n, _)| *n == name) {
                let cid = part.get_content_id()?;
                cid_replacements.push((reference, format!("cid:{cid}").into_bytes()));
            }
        }

        let html_part = match html {
            None => None,
            Some(mut content) => {
                if !cid_replacements.is_empty() {
                    // all references are replaced at once as strtr() matches the longest name first and
                    // never replaces inside already substituted text, unlike successive str_replace() calls
                    content = strtr(&content, &cid_replacements);
                }
                Some(TextPart::new(
                    content,
                    self.html_charset.as_deref(),
                    "html",
                    None,
                )?)
            }
        };

        Ok((
            html_part,
            other_parts,
            related_parts.into_iter().map(|(_, part)| part).collect(),
        ))
    }

    /// `getPreparedHeaders()`; a draft only gets `MIME-Version` and loses
    /// `Bcc`.
    pub fn get_prepared_headers(&self) -> Result<Headers> {
        if let Some(subclass) = &self.subclass {
            let mut headers = self.base_prepared_headers()?;
            subclass.prepare_headers(self, &mut headers)?;
            return Ok(headers);
        }
        self.base_prepared_headers()
    }

    /// `Email::getPreparedHeaders()`, without the subclass's changes.
    fn base_prepared_headers(&self) -> Result<Headers> {
        if !self.draft {
            return self.message.get_prepared_headers();
        }
        let mut headers = self.get_headers().clone();
        if !headers.has("MIME-Version") {
            headers.add_text_header("MIME-Version", "1.0")?;
        }
        headers.remove("Bcc");
        Ok(headers)
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        let mut string = self.get_prepared_headers()?.to_string()?;
        string.extend_from_slice(&self.get_body()?.to_string()?);
        Ok(string)
    }

    /// `toIterable()`.
    pub fn to_iterable(&self) -> Result<Vec<Vec<u8>>> {
        let mut chunks = vec![self.get_prepared_headers()?.to_string()?];
        chunks.extend(self.get_body()?.to_iterable()?);
        Ok(chunks)
    }

    /// `generateMessageId()`.
    pub fn generate_message_id(&self) -> Result<String> {
        self.message.generate_message_id()
    }
}

/// References in the order they are found.
type Names = Vec<Vec<u8>>;

/// `substr($reference, 4)`: a reference without its scheme.
fn name_of(reference: &[u8]) -> &[u8] {
    reference.get(4..).unwrap_or_default()
}

/// The `cid:` references of the HTML as written (the scheme in any case),
/// each once: those of the `src` of an `<img>`, then those of a
/// `background` of any tag; of each, the quoted ones first.
fn cid_references(html: &[u8]) -> Names {
    let img = |i: usize| {
        html.get(i + 1..i + 4)
            .is_some_and(|name| name.eq_ignore_ascii_case(b"img"))
            .then_some(i + 4)
    };
    let any_tag = |i: usize| {
        let name = html[i + 1..].iter().take_while(|&&b| is_word(b)).count();
        (name > 0).then_some(i + 1 + name)
    };
    let mut names = Names::new();
    for (quoted, bare) in [
        references_in(html, img, b"src"),
        references_in(html, any_tag, b"background"),
    ] {
        for name in quoted.into_iter().chain(bare) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// `\w`.
fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The end of `\s*` from `i`.
fn skip_spaces(html: &[u8], i: usize) -> usize {
    let is_space = |b: &&u8| matches!(b, b'\t'..=b'\r' | b' ');
    i + html[i..].iter().take_while(is_space).count()
}

/// `preg_match_all()` of a pattern of `prepareParts()`: the quoted and the
/// bare references of the matches. `tag` gives the end of the tag name after a
/// `<`; the last `attribute` before the `>` that has a `cid:` counts. A
/// tag without a reference is scanned once (upstream's `(*SKIP)`).
fn references_in(
    html: &[u8],
    tag: impl Fn(usize) -> Option<usize>,
    attribute: &[u8],
) -> (Names, Names) {
    let (mut quoted, mut bare) = (Names::new(), Names::new());
    let mut i = 0;
    while i < html.len() {
        let name_end = if html[i] == b'<' { tag(i) } else { None };
        let start = name_end.map(|end| (end, skip_spaces(html, end)));
        let Some((_, start)) = start.filter(|(end, start)| end < start) else {
            i += 1;
            continue;
        };
        let end = html[start..]
            .iter()
            .position(|&b| b == b'>')
            .map_or(html.len(), |len| start + len);
        let reference = (start..=end)
            .rev()
            .find_map(|at| cid_reference(html, at, attribute));
        i = match reference {
            Some((name, true, end)) => {
                quoted.push(name);
                end
            }
            Some((name, false, end)) => {
                bare.push(name);
                end
            }
            None => end,
        };
    }
    (quoted, bare)
}

/// `$attribute\s*=\s*(?:(['"])(cid:.+?)\1|(cid:[^>\s]+))` at `at`: the
/// reference, whether it is quoted, and the end.
fn cid_reference(html: &[u8], at: usize, attribute: &[u8]) -> Option<(Vec<u8>, bool, usize)> {
    let starts_with = |at: usize, text: &[u8]| {
        html.get(at..at + text.len())
            .is_some_and(|found| found.eq_ignore_ascii_case(text))
    };
    if !starts_with(at, attribute) {
        return None;
    }
    let equals = skip_spaces(html, at + attribute.len());
    if html.get(equals) != Some(&b'=') {
        return None;
    }
    let value = skip_spaces(html, equals + 1);
    let quote = *html.get(value)?;
    if matches!(quote, b'\'' | b'"') {
        if !starts_with(value + 1, b"cid:") {
            return None;
        }
        let name = html[value + 5..].split(|&b| b == b'\n').next()?;
        // at least one character, which can be the quote
        let len = 1 + name.get(1..)?.iter().position(|&b| b == quote)?;
        return Some((
            html[value + 1..value + 5 + len].to_vec(),
            true,
            value + 5 + len + 1,
        ));
    }
    if !starts_with(value, b"cid:") {
        return None;
    }
    let is_end = |b: &u8| matches!(b, b'\t'..=b'\r' | b' ' | b'>');
    let name = html[value + 4..].split(is_end).next()?;
    let end = value + 4 + name.len();
    (!name.is_empty()).then(|| (html[value..end].to_vec(), false, end))
}

/// `strtr($string, $pairs)`: at each position the longest key is
/// replaced, and replaced text is not searched again.
fn strtr(subject: &[u8], pairs: &[(&[u8], Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        let found = pairs
            .iter()
            .filter(|(key, _)| !key.is_empty() && subject[i..].starts_with(key))
            .max_by_key(|(key, _)| key.len());
        if let Some((key, value)) = found {
            out.extend_from_slice(value);
            i += key.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}
