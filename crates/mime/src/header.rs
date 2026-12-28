//! Port of Symfony\Component\Mime\Header\HeaderInterface and the header
//! classes: the closed set of header classes as the [`Header`] enum.
//!
//! `getBody()` and `setBody()` take a [`HeaderBody`], the PHP `mixed`
//! value of each class; a body of another kind is PHP's `TypeError`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/HeaderInterface.php

/// `AbstractHeader`'s accessors on a header class.
macro_rules! header_common {
    ($ty:ty) => {
        impl $ty {
            /// `getName()`.
            pub fn get_name(&self) -> &str {
                self.base.name()
            }

            /// `setCharset()`.
            pub fn set_charset(&mut self, charset: &str) {
                self.base.set_charset(charset);
            }

            /// `getCharset()`.
            pub fn get_charset(&self) -> &str {
                self.base.charset()
            }

            /// `setLanguage()`.
            pub fn set_language(&mut self, lang: &str) {
                self.base.set_language(lang);
            }

            /// `getLanguage()`.
            pub fn get_language(&self) -> Option<&str> {
                self.base.language()
            }

            /// `setMaxLineLength()`.
            pub fn set_max_line_length(&mut self, line_length: i64) {
                self.base.set_max_line_length(line_length);
            }

            /// `getMaxLineLength()`.
            pub fn get_max_line_length(&self) -> i64 {
                self.base.max_line_length()
            }
        }
    };
}

mod abstract_header;
mod date_header;
mod headers;
mod identification_header;
mod mailbox_header;
mod mailbox_list_header;
mod parameterized_header;
mod path_header;
mod phrase;
mod unstructured_header;

pub use abstract_header::HeaderBase;
pub use date_header::DateHeader;
pub use headers::{HeaderArg, HeaderType, Headers};
pub use identification_header::IdentificationHeader;
pub use mailbox_header::MailboxHeader;
pub use mailbox_list_header::MailboxListHeader;
pub use parameterized_header::ParameterizedHeader;
pub use path_header::PathHeader;
pub use phrase::is_phrase;
pub use unstructured_header::UnstructuredHeader;

use crate::address::Address;
use crate::exception::{Class, Error, Result};
use crate::group::AddressListEntry;

/// A header's body (`getBody()`'s value).
#[derive(Debug, Clone, PartialEq)]
pub enum HeaderBody {
    /// `UnstructuredHeader`, `ParameterizedHeader`: the value.
    Text(Vec<u8>),
    /// `DateHeader`.
    Date(php2rs_compatibility_tools::date::DateTimeImmutable),
    /// `MailboxHeader`, `PathHeader`.
    Address(Address),
    /// `MailboxListHeader`: its mailboxes.
    Addresses(Vec<Address>),
    /// `MailboxListHeader`, to set it: mailboxes and groups.
    AddressList(Vec<AddressListEntry>),
    /// `IdentificationHeader`: the ids.
    Ids(Vec<Vec<u8>>),
}

impl HeaderBody {
    /// The kind PHP's type error names.
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Text(_) => "string",
            Self::Date(_) => "DateTimeImmutable",
            Self::Address(_) => crate::address::CLASS,
            Self::Addresses(_) | Self::AddressList(_) | Self::Ids(_) => "array",
        }
    }
}

/// A body of the wrong kind for a header class: PHP's `TypeError`.
pub(crate) fn type_error(class: &str, expected: &str, body: &HeaderBody) -> Error {
    Error::new(
        Class::Type,
        format!(
            "{class}: argument #1 must be of type {expected}, {} given",
            body.kind()
        ),
    )
}

/// A header (`HeaderInterface`): one of the header classes.
#[derive(Debug, Clone, PartialEq)]
pub enum Header {
    Unstructured(UnstructuredHeader),
    Parameterized(ParameterizedHeader),
    Date(DateHeader),
    Mailbox(MailboxHeader),
    MailboxList(MailboxListHeader),
    Identification(IdentificationHeader),
    Path(PathHeader),
}

macro_rules! each {
    ($self:expr, $h:ident => $e:expr) => {
        match $self {
            Header::Unstructured($h) => $e,
            Header::Parameterized($h) => $e,
            Header::Date($h) => $e,
            Header::Mailbox($h) => $e,
            Header::MailboxList($h) => $e,
            Header::Identification($h) => $e,
            Header::Path($h) => $e,
        }
    };
}

impl Header {
    /// The PHP class.
    pub fn class(&self) -> &'static str {
        match self {
            Self::Unstructured(_) => UnstructuredHeader::CLASS,
            Self::Parameterized(_) => ParameterizedHeader::CLASS,
            Self::Date(_) => DateHeader::CLASS,
            Self::Mailbox(_) => MailboxHeader::CLASS,
            Self::MailboxList(_) => MailboxListHeader::CLASS,
            Self::Identification(_) => IdentificationHeader::CLASS,
            Self::Path(_) => PathHeader::CLASS,
        }
    }

    /// The PHP class of the subclass of `UnstructuredHeader` this header is
    /// an instance of (symfony/mailer's `TagHeader`, `MetadataHeader`).
    pub const fn subclass(&self) -> Option<&'static str> {
        match self {
            Self::Unstructured(h) => h.subclass(),
            _ => None,
        }
    }

    fn base(&self) -> &HeaderBase {
        each!(self, h => &h.base)
    }

    fn base_mut(&mut self) -> &mut HeaderBase {
        each!(self, h => &mut h.base)
    }

    /// Replaces the `AbstractHeader` state, as `unserialize()` restores it.
    pub(crate) fn set_base(&mut self, base: HeaderBase) {
        *self.base_mut() = base;
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        self.base().name()
    }

    /// `setCharset()`.
    pub fn set_charset(&mut self, charset: &str) {
        self.base_mut().set_charset(charset);
    }

    /// `getCharset()`.
    pub fn get_charset(&self) -> &str {
        self.base().charset()
    }

    /// `setLanguage()`.
    pub fn set_language(&mut self, lang: &str) {
        self.base_mut().set_language(lang);
    }

    /// `getLanguage()`.
    pub fn get_language(&self) -> Option<&str> {
        self.base().language()
    }

    /// `setMaxLineLength()`.
    pub fn set_max_line_length(&mut self, line_length: i64) {
        self.base_mut().set_max_line_length(line_length);
    }

    /// `getMaxLineLength()`.
    pub fn get_max_line_length(&self) -> i64 {
        self.base().max_line_length()
    }

    /// `getBody()`.
    pub fn get_body(&self) -> HeaderBody {
        each!(self, h => h.get_body())
    }

    /// `setBody($body)`.
    pub fn set_body(&mut self, body: HeaderBody) -> Result<()> {
        each!(self, h => h.set_body(body))
    }

    /// `getBodyAsString()`.
    pub fn get_body_as_string(&self) -> Result<Vec<u8>> {
        each!(self, h => h.get_body_as_string())
    }

    /// `toString()`.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        each!(self, h => h.to_string())
    }
}

macro_rules! from_header {
    ($($variant:ident($ty:ident)),*) => {$(
        impl From<$ty> for Header {
            fn from(header: $ty) -> Self {
                Self::$variant(header)
            }
        }
    )*};
}

from_header!(
    Unstructured(UnstructuredHeader),
    Parameterized(ParameterizedHeader),
    Date(DateHeader),
    Mailbox(MailboxHeader),
    MailboxList(MailboxListHeader),
    Identification(IdentificationHeader),
    Path(PathHeader)
);
