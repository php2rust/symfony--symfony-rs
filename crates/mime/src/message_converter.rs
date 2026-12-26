//! Port of Symfony\Component\Mime\MessageConverter.
//!
//! An `Email` attachment in this port is a [`DataPart`]; a `MessagePart`
//! (a `DataPart` subclass in PHP) among the parts of a converted message is
//! refused as not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime MessageConverter.php

use crate::email::Email;
use crate::exception::{Class, Error, Result};
use crate::message::{AnyMessage, Message};
use crate::part::{Body, Multipart, MultipartPart, Part};

/// `MessageConverter`.
pub struct MessageConverter;

fn too_complex(class: &str) -> Error {
    Error::new(
        Class::Runtime,
        format!(
            "Unable to create an Email from an instance of \"{class}\" as the body is too complex."
        ),
    )
}

/// The multipart kind of a part, if it is one.
fn multipart(part: &Part) -> Option<&MultipartPart> {
    match part {
        Part::Multipart(m) => Some(m),
        _ => None,
    }
}

/// `$part instanceof TextPart` (`DataPart` and `MessagePart` are ones).
fn is_text_part(part: &Part) -> bool {
    match part {
        Part::Text(_) | Part::Data(_) | Part::Message(_) => true,
        Part::SMime(_) | Part::Pgp(_) | Part::Multipart(_) => false,
    }
}

/// `getBody()` of a `TextPart`.
fn text_part_body(part: &Part) -> Result<Vec<u8>> {
    match part {
        Part::Text(p) => p.get_body(),
        Part::Data(p) => p.get_body(),
        Part::Message(p) => p.get_body(),
        Part::SMime(_) | Part::Pgp(_) | Part::Multipart(_) => Err(Error::new(
            Class::Type,
            "the part is not a Symfony\\Component\\Mime\\Part\\TextPart",
        )),
    }
}

/// `getPreparedHeaders()->getHeaderParameter('Content-Type', 'charset') ?: 'utf-8'`.
fn charset(part: &Part) -> Result<String> {
    let charset = part
        .get_prepared_headers()?
        .get_header_parameter("Content-Type", "charset")?
        .filter(|c| !c.is_empty() && c.as_slice() != b"0");
    Ok(charset.map_or_else(
        || "utf-8".to_owned(),
        |c| String::from_utf8_lossy(&c).into_owned(),
    ))
}

fn is_text(part: &Part, subtype: &str) -> bool {
    is_text_part(part) && part.get_media_type() == "text" && part.get_media_subtype() == subtype
}

impl MessageConverter {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\MessageConverter";

    /// `MessageConverter::toEmail($message)`: an `Email` is given back; a
    /// `Message` whose body is simple enough becomes one.
    pub fn to_email(message: AnyMessage) -> Result<Email> {
        let message = match message {
            AnyMessage::Email(email) => return Ok(*email),
            AnyMessage::Message(message) => message,
            AnyMessage::Raw(_) => {
                return Err(Error::new(
                    Class::Type,
                    format!(
                        "{}::toEmail(): Argument #1 ($message) must be of type {}, {} given",
                        Self::CLASS,
                        Message::CLASS,
                        crate::raw_message::RawMessage::CLASS
                    ),
                ));
            }
        };

        // try to convert to a "simple" Email instance
        let Some(body) = message.get_body() else {
            return Err(too_complex(Message::CLASS));
        };
        if is_text_part(body) {
            return Self::create_email_from_text_part(&message, body);
        }

        let Some(multipart) = multipart(body) else {
            return Err(too_complex(Message::CLASS));
        };
        match multipart.kind() {
            Multipart::Alternative => Self::create_email_from_alternative_part(&message, multipart),
            Multipart::Related { .. } => Self::create_email_from_related_part(&message, multipart),
            Multipart::Mixed => {
                let parts = multipart.get_parts()?;
                let first = parts.first();
                let email = match first.and_then(multipart_kind) {
                    Some((m, Multipart::Related { .. })) => {
                        Self::create_email_from_related_part(&message, m)?
                    }
                    Some((m, Multipart::Alternative)) => {
                        Self::create_email_from_alternative_part(&message, m)?
                    }
                    _ => match first {
                        Some(part) if is_text_part(part) => {
                            Self::create_email_from_text_part(&message, part)?
                        }
                        _ => return Err(too_complex(Message::CLASS)),
                    },
                };
                Self::add_parts(email, parts.into_iter().skip(1))
            }
            _ => Err(too_complex(Message::CLASS)),
        }
    }

    fn create_email_from_text_part(message: &Message, part: &Part) -> Result<Email> {
        let html = if is_text(part, "plain") {
            false
        } else if is_text(part, "html") {
            true
        } else {
            return Err(too_complex(Message::CLASS));
        };
        let mut email = Email::new(Some(message.get_headers().clone()), None);
        let body = Some(Body::String(text_part_body(part)?));
        let charset = charset(part)?;
        if html {
            email.html(body, &charset)?;
        } else {
            email.text(body, &charset)?;
        }
        Ok(email)
    }

    fn create_email_from_alternative_part(
        message: &Message,
        part: &MultipartPart,
    ) -> Result<Email> {
        let parts = part.get_parts()?;
        if let [text, html] = parts.as_slice()
            && is_text(text, "plain")
            && is_text(html, "html")
        {
            let mut email = Email::new(Some(message.get_headers().clone()), None);
            email
                .text(Some(Body::String(text_part_body(text)?)), &charset(text)?)?
                .html(Some(Body::String(text_part_body(html)?)), &charset(html)?)?;
            return Ok(email);
        }

        Err(too_complex(Message::CLASS))
    }

    fn create_email_from_related_part(message: &Message, part: &MultipartPart) -> Result<Email> {
        let parts = part.get_parts()?;
        let first = parts.first();
        let email = match first.and_then(multipart_kind) {
            Some((m, Multipart::Alternative)) => {
                Self::create_email_from_alternative_part(message, m)?
            }
            _ => match first {
                Some(part) if is_text_part(part) => {
                    Self::create_email_from_text_part(message, part)?
                }
                _ => return Err(too_complex(Message::CLASS)),
            },
        };

        Self::add_parts(email, parts.into_iter().skip(1))
    }

    fn add_parts(mut email: Email, parts: impl IntoIterator<Item = Part>) -> Result<Email> {
        for part in parts {
            match part {
                Part::Data(part) => {
                    email.add_part(part);
                }
                Part::Message(_) => {
                    return Err(Error::new(
                        Class::NotPorted,
                        "A MessagePart cannot be an Email attachment in this port.",
                    ));
                }
                _ => return Err(too_complex(email.class())),
            }
        }

        Ok(email)
    }
}

fn multipart_kind(part: &Part) -> Option<(&MultipartPart, &Multipart)> {
    multipart(part).map(|m| (m, m.kind()))
}
