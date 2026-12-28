//! Port of Symfony\Component\Mime\Header\DateHeader.
//!
//! The date is a `php2rs_compatibility_tools::date::DateTimeImmutable`, a value: a mutable
//! `\DateTime` given to PHP's header is copied (`createFromInterface()`),
//! which a value already is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/DateHeader.php

use php2rs_compatibility_tools::date::DateTimeImmutable;

use super::abstract_header::{HeaderBase, to_tokens};
use super::{HeaderBody, type_error};
use crate::exception::Result;

/// `DateHeader`: a date (RFC 5322, 3.3).
#[derive(Debug, Clone, PartialEq)]
pub struct DateHeader {
    pub(crate) base: HeaderBase,
    date_time: DateTimeImmutable,
}

header_common!(DateHeader);

impl DateHeader {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\DateHeader";

    /// `new DateHeader($name, $date)`.
    pub fn new(name: &str, date: DateTimeImmutable) -> Result<Self> {
        Ok(Self {
            base: HeaderBase::new(name)?,
            date_time: date,
        })
    }

    /// `getDateTime()`.
    pub fn get_date_time(&self) -> &DateTimeImmutable {
        &self.date_time
    }

    /// `setDateTime()`.
    pub fn set_date_time(&mut self, date_time: DateTimeImmutable) {
        self.date_time = date_time;
    }

    /// `getBody()`.
    pub fn get_body(&self) -> HeaderBody {
        HeaderBody::Date(self.date_time.clone())
    }

    /// `setBody()`.
    pub fn set_body(&mut self, body: HeaderBody) -> Result<()> {
        match body {
            HeaderBody::Date(date) => {
                self.date_time = date;
                Ok(())
            }
            other => Err(type_error(
                &format!("{}::setDateTime()", Self::CLASS),
                "DateTimeInterface",
                &other,
            )),
        }
    }

    /// `getBodyAsString()`: `DateTimeInterface::RFC2822`.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the same signature as the other header classes"
    )]
    pub fn get_body_as_string(&self) -> Result<Vec<u8>> {
        Ok(self.date_time.format("D, d M Y H:i:s O").into_bytes())
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        Ok(self
            .base
            .tokens_to_string(&to_tokens(&self.get_body_as_string()?)))
    }
}
