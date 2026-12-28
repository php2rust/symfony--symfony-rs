//! Port of Symfony\Component\Mime\Header\Headers.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/Headers.php

use php2rs_compatibility_tools::date::DateTimeImmutable;

use super::{
    DateHeader, Header, HeaderBody, IdentificationHeader, MailboxHeader, MailboxListHeader,
    ParameterizedHeader, PathHeader, UnstructuredHeader,
};
use crate::address::{Address, AddressArg};
use crate::exception::{Class, Error, Result};
use crate::group::{AddressListArg, Group};

/// `UNIQUE_HEADERS`.
const UNIQUE_HEADERS: [&str; 11] = [
    "date",
    "from",
    "sender",
    "reply-to",
    "to",
    "cc",
    "bcc",
    "message-id",
    "in-reply-to",
    "references",
    "subject",
];

/// `HEADER_CLASS_MAP`: the classes a header name must have.
fn header_classes(name: &str) -> &'static [&'static str] {
    match name {
        "date" => &[DateHeader::CLASS],
        "from" | "reply-to" | "to" | "cc" | "bcc" => &[MailboxListHeader::CLASS],
        "sender" => &[MailboxHeader::CLASS],
        "message-id" => &[IdentificationHeader::CLASS],
        // `In-Reply-To` and `References` are less strict than RFC 5322
        // (3.6.4) to allow users entering the original email's
        // `Message-ID`, even if that is no valid `msg-id`.
        "in-reply-to" | "references" => &[UnstructuredHeader::CLASS, IdentificationHeader::CLASS],
        "return-path" => &[PathHeader::CLASS],
        _ => &[],
    }
}

/// `$header instanceof $class` (a `ParameterizedHeader` is an
/// `UnstructuredHeader`).
fn instance_of(header: &Header, class: &str) -> bool {
    header.class() == class
        || (class == UnstructuredHeader::CLASS && matches!(header, Header::Parameterized(_)))
}

/// The `mixed $argument` of `addHeader()`.
#[derive(Debug, Clone)]
pub enum HeaderArg {
    /// A string.
    String(Vec<u8>),
    /// An `Address`.
    Address(Address),
    /// A `DateTimeInterface`.
    Date(DateTimeImmutable),
    /// A `Group`.
    Group(Group),
    /// An array of strings, addresses or groups.
    Array(Vec<AddressListArg>),
}

impl HeaderArg {
    fn kind(&self) -> &'static str {
        match self {
            Self::String(_) => "string",
            Self::Address(_) => crate::address::CLASS,
            Self::Date(_) => "DateTimeImmutable",
            Self::Group(_) => crate::group::CLASS,
            Self::Array(_) => "array",
        }
    }
}

impl From<&str> for HeaderArg {
    fn from(value: &str) -> Self {
        Self::String(value.as_bytes().to_vec())
    }
}

impl From<Address> for HeaderArg {
    fn from(value: Address) -> Self {
        Self::Address(value)
    }
}

impl From<Group> for HeaderArg {
    fn from(value: Group) -> Self {
        Self::Group(value)
    }
}

impl From<DateTimeImmutable> for HeaderArg {
    fn from(value: DateTimeImmutable) -> Self {
        Self::Date(value)
    }
}

impl<T: Into<AddressListArg>> From<Vec<T>> for HeaderArg {
    fn from(value: Vec<T>) -> Self {
        Self::Array(value.into_iter().map(Into::into).collect())
    }
}

/// The `$type` of `setHeaderBody()`: the `add<Type>Header()` method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderType {
    Text,
    Parameterized,
    Date,
    Mailbox,
    MailboxList,
    Id,
    Path,
}

/// PHP's `TypeError` for an argument of `Headers::$method()`.
fn arg_type_error(method: &str, expected: &str, given: &str) -> Error {
    Error::new(
        Class::Type,
        format!(
            "{}::{method}(): Argument #2 must be of type {expected}, {given} given",
            Headers::CLASS
        ),
    )
}

/// `Headers`: the headers of a message, by lowercase name.
#[derive(Debug, Clone, PartialEq)]
pub struct Headers {
    /// `$headers`, in PHP array order.
    headers: Vec<(String, Vec<Header>)>,
    line_length: i64,
}

impl Default for Headers {
    fn default() -> Self {
        Self {
            headers: Vec::new(),
            line_length: 76,
        }
    }
}

impl Headers {
    pub const CLASS: &'static str = "Symfony\\Component\\Mime\\Header\\Headers";

    /// `$headers` (by lowercase name) and `$lineLength` as they are stored.
    pub(crate) fn entries(&self) -> &[(String, Vec<Header>)] {
        &self.headers
    }

    /// Headers made from stored `$headers` and `$lineLength`, as
    /// `unserialize()` restores them (no check).
    pub(crate) fn from_entries(headers: Vec<(String, Vec<Header>)>, line_length: i64) -> Self {
        Self {
            headers,
            line_length,
        }
    }

    /// `new Headers(...$headers)`.
    pub fn new(headers: impl IntoIterator<Item = Header>) -> Result<Self> {
        let mut this = Self::default();
        for header in headers {
            this.add(header)?;
        }
        Ok(this)
    }

    /// `setMaxLineLength()`: also on every header.
    pub fn set_max_line_length(&mut self, line_length: i64) {
        self.line_length = line_length;
        for (_, collection) in &mut self.headers {
            for header in collection {
                header.set_max_line_length(line_length);
            }
        }
    }

    /// `getMaxLineLength()`.
    pub fn get_max_line_length(&self) -> i64 {
        self.line_length
    }

    /// `addMailboxListHeader($name, $addresses)`: strings, addresses and
    /// groups.
    pub fn add_mailbox_list_header<T: Into<AddressListArg>>(
        &mut self,
        name: &str,
        addresses: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        let addresses = MailboxListHeader::create_address_list(addresses)?;
        let header = MailboxListHeader::new(name, addresses)?;
        self.add(header)
    }

    /// `addMailboxHeader($name, $address)`.
    pub fn add_mailbox_header(
        &mut self,
        name: &str,
        address: impl Into<AddressArg>,
    ) -> Result<&mut Self> {
        let header = MailboxHeader::new(name, Address::create(address)?)?;
        self.add(header)
    }

    /// `addIdHeader($name, $ids)`.
    pub fn add_id_header<T: AsRef<[u8]>>(
        &mut self,
        name: &str,
        ids: impl IntoIterator<Item = T>,
    ) -> Result<&mut Self> {
        let header = IdentificationHeader::new(name, ids)?;
        self.add(header)
    }

    /// `addPathHeader($name, $path)`.
    pub fn add_path_header(
        &mut self,
        name: &str,
        path: impl Into<AddressArg>,
    ) -> Result<&mut Self> {
        let address = match path.into() {
            AddressArg::Address(address) => address,
            AddressArg::String(string) => Address::new(string, b"")?,
        };
        let header = PathHeader::new(name, address)?;
        self.add(header)
    }

    /// `addDateHeader($name, $dateTime)`.
    pub fn add_date_header(&mut self, name: &str, date: DateTimeImmutable) -> Result<&mut Self> {
        let header = DateHeader::new(name, date)?;
        self.add(header)
    }

    /// `addTextHeader($name, $value)`.
    pub fn add_text_header(&mut self, name: &str, value: impl AsRef<[u8]>) -> Result<&mut Self> {
        let header = UnstructuredHeader::new(name, value)?;
        self.add(header)
    }

    /// `addParameterizedHeader($name, $value, $params)`.
    pub fn add_parameterized_header<K, V>(
        &mut self,
        name: &str,
        value: impl AsRef<[u8]>,
        params: impl IntoIterator<Item = (K, Option<V>)>,
    ) -> Result<&mut Self>
    where
        K: AsRef<str>,
        V: AsRef<[u8]>,
    {
        let header = ParameterizedHeader::new(name, value, params)?;
        self.add(header)
    }

    /// `addHeader($name, $argument)`: the `add*Header()` method of the
    /// name's class (`addTextHeader()` for other names). PHP's third
    /// argument `$more` only reaches `addParameterizedHeader()`, which no
    /// name picks, so it is left out.
    pub fn add_header(&mut self, name: &str, argument: impl Into<HeaderArg>) -> Result<&mut Self> {
        let argument = argument.into();
        let class = header_classes(&name.to_ascii_lowercase())
            .first()
            .copied()
            .unwrap_or(UnstructuredHeader::CLASS);
        match (class, argument) {
            (MailboxListHeader::CLASS, HeaderArg::Array(addresses)) => {
                self.add_mailbox_list_header(name, addresses)
            }
            (MailboxListHeader::CLASS, HeaderArg::String(string)) => {
                self.add_mailbox_list_header(name, [AddressArg::String(string)])
            }
            (MailboxListHeader::CLASS, HeaderArg::Address(address)) => {
                self.add_mailbox_list_header(name, [address])
            }
            (MailboxListHeader::CLASS, HeaderArg::Group(group)) => {
                self.add_mailbox_list_header(name, [group])
            }
            (MailboxHeader::CLASS, HeaderArg::String(string)) => {
                self.add_mailbox_header(name, AddressArg::String(string))
            }
            (MailboxHeader::CLASS, HeaderArg::Address(address)) => {
                self.add_mailbox_header(name, address)
            }
            (PathHeader::CLASS, HeaderArg::String(string)) => {
                self.add_path_header(name, AddressArg::String(string))
            }
            (PathHeader::CLASS, HeaderArg::Address(address)) => self.add_path_header(name, address),
            (DateHeader::CLASS, HeaderArg::Date(date)) => self.add_date_header(name, date),
            (IdentificationHeader::CLASS, HeaderArg::String(id)) => self.add_id_header(name, [id]),
            (IdentificationHeader::CLASS, HeaderArg::Array(ids)) => {
                let mut strings = Vec::with_capacity(ids.len());
                for id in ids {
                    let given = match id {
                        AddressListArg::Address(AddressArg::String(id)) => {
                            strings.push(id);
                            continue;
                        }
                        AddressListArg::Address(AddressArg::Address(_)) => crate::address::CLASS,
                        AddressListArg::Group(_) => crate::group::CLASS,
                    };
                    return Err(Error::new(
                        Class::Type,
                        format!(
                            "{}::setId(): Argument #1 ($id) must be of type array|string, {given} given",
                            IdentificationHeader::CLASS
                        ),
                    ));
                }
                self.add_id_header(name, strings)
            }
            (UnstructuredHeader::CLASS, HeaderArg::String(value)) => {
                self.add_text_header(name, value)
            }
            (class, argument) => {
                let (method, expected) = match class {
                    MailboxListHeader::CLASS => ("addMailboxListHeader", "array"),
                    MailboxHeader::CLASS => (
                        "addMailboxHeader",
                        "Symfony\\Component\\Mime\\Address|string",
                    ),
                    PathHeader::CLASS => {
                        ("addPathHeader", "Symfony\\Component\\Mime\\Address|string")
                    }
                    DateHeader::CLASS => ("addDateHeader", "DateTimeInterface"),
                    IdentificationHeader::CLASS => ("addIdHeader", "array|string"),
                    _ => ("addTextHeader", "string"),
                };
                Err(arg_type_error(method, expected, argument.kind()))
            }
        }
    }

    fn collection(&self, name: &str) -> Option<&Vec<Header>> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, c)| c)
    }

    /// `has($name)`: case-insensitive.
    pub fn has(&self, name: &str) -> bool {
        self.collection(name).is_some()
    }

    /// `add($header)`: refuses a second unique header and a header of the
    /// wrong class for its name.
    pub fn add(&mut self, header: impl Into<Header>) -> Result<&mut Self> {
        let mut header = header.into();
        Self::check_header_class(&header)?;
        header.set_max_line_length(self.line_length);
        let name = header.get_name().to_ascii_lowercase();
        let position = self.headers.iter().position(|(k, _)| *k == name);
        if UNIQUE_HEADERS.contains(&name.as_str())
            && position.is_some_and(|i| !self.headers[i].1.is_empty())
        {
            return Err(Error::new(
                Class::Logic,
                format!(
                    "Impossible to set header \"{}\" as it's already defined and must be unique.",
                    header.get_name()
                ),
            ));
        }
        match position {
            Some(i) => self.headers[i].1.push(header),
            None => self.headers.push((name, vec![header])),
        }
        Ok(self)
    }

    /// `get($name)`: the first header of that name.
    pub fn get(&self, name: &str) -> Option<&Header> {
        self.collection(name).and_then(|c| c.first())
    }

    /// `get($name)`, to change the header (PHP objects are handles).
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Header> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter_mut()
            .find(|(k, _)| *k == name)
            .and_then(|(_, c)| c.first_mut())
    }

    /// `all()`: every header, with its lowercase name as the key.
    pub fn all(&self) -> impl Iterator<Item = (&str, &Header)> {
        self.headers
            .iter()
            .flat_map(|(name, c)| c.iter().map(move |h| (name.as_str(), h)))
    }

    /// `all($name)`: the headers of that name.
    pub fn all_named(&self, name: &str) -> impl Iterator<Item = &Header> {
        self.collection(name).into_iter().flatten()
    }

    /// `getNames()`: the lowercase names.
    pub fn get_names(&self) -> Vec<&str> {
        self.headers.iter().map(|(k, _)| k.as_str()).collect()
    }

    /// `remove($name)`: every header of that name.
    pub fn remove(&mut self, name: &str) {
        let name = name.to_ascii_lowercase();
        self.headers.retain(|(k, _)| *k != name);
    }

    /// `isUniqueHeader($name)`.
    pub fn is_unique_header(name: &str) -> bool {
        UNIQUE_HEADERS.contains(&name.to_ascii_lowercase().as_str())
    }

    /// `checkHeaderClass($header)`.
    pub fn check_header_class(header: &Header) -> Result<()> {
        let classes = header_classes(&header.get_name().to_ascii_lowercase());
        if classes.is_empty() || classes.iter().any(|c| instance_of(header, c)) {
            return Ok(());
        }
        Err(Error::new(
            Class::Logic,
            format!(
                "The \"{}\" header must be an instance of \"{}\" (got \"{}\").",
                header.get_name(),
                classes.join("\" or \""),
                header.class()
            ),
        ))
    }

    /// `toString()`: each header line and CRLF.
    pub fn to_string(&self) -> Result<Vec<u8>> {
        let mut string = Vec::new();
        for line in self.to_array()? {
            string.extend_from_slice(&line);
            string.extend_from_slice(b"\r\n");
        }
        Ok(string)
    }

    /// `toArray()`: the headers that have a body, as strings.
    pub fn to_array(&self) -> Result<Vec<Vec<u8>>> {
        let mut arr = Vec::new();
        for (_, header) in self.all() {
            if !header.get_body_as_string()?.is_empty() {
                arr.push(header.to_string()?);
            }
        }
        Ok(arr)
    }

    /// `getHeaderBody($name)`.
    pub fn get_header_body(&self, name: &str) -> Option<HeaderBody> {
        self.get(name).map(Header::get_body)
    }

    /// `setHeaderBody($type, $name, $body)` (internal): sets the body of
    /// the header, or adds one with `add<Type>Header()`.
    pub fn set_header_body(
        &mut self,
        kind: HeaderType,
        name: &str,
        body: HeaderBody,
    ) -> Result<()> {
        if let Some(header) = self.get_mut(name) {
            return header.set_body(body);
        }
        let given = body.kind();
        let mismatch = |method: &str, expected: &str| Err(arg_type_error(method, expected, given));
        match (kind, body) {
            (HeaderType::Text, HeaderBody::Text(value)) => self.add_text_header(name, value),
            (HeaderType::Parameterized, HeaderBody::Text(value)) => {
                self.add_parameterized_header(name, value, Vec::<(String, Option<Vec<u8>>)>::new())
            }
            (HeaderType::Date, HeaderBody::Date(date)) => self.add_date_header(name, date),
            (HeaderType::Mailbox, HeaderBody::Address(address)) => {
                self.add_mailbox_header(name, address)
            }
            (HeaderType::MailboxList, HeaderBody::Addresses(addresses)) => {
                self.add_mailbox_list_header(name, addresses)
            }
            (HeaderType::MailboxList, HeaderBody::AddressList(entries)) => {
                self.add_mailbox_list_header(name, entries)
            }
            (HeaderType::Id, HeaderBody::Ids(ids)) => self.add_id_header(name, ids),
            (HeaderType::Id, HeaderBody::Text(id)) => self.add_id_header(name, [id]),
            (HeaderType::Path, HeaderBody::Address(address)) => self.add_path_header(name, address),
            (HeaderType::Text, _) => return mismatch("addTextHeader", "string"),
            (HeaderType::Parameterized, _) => return mismatch("addParameterizedHeader", "string"),
            (HeaderType::Date, _) => return mismatch("addDateHeader", "DateTimeInterface"),
            (HeaderType::Mailbox, _) => {
                return mismatch(
                    "addMailboxHeader",
                    "Symfony\\Component\\Mime\\Address|string",
                );
            }
            (HeaderType::MailboxList, _) => return mismatch("addMailboxListHeader", "array"),
            (HeaderType::Id, _) => return mismatch("addIdHeader", "array|string"),
            (HeaderType::Path, _) => {
                return mismatch("addPathHeader", "Symfony\\Component\\Mime\\Address|string");
            }
        }
        .map(|_| ())
    }

    /// `getHeaderParameter($name, $parameter)`.
    pub fn get_header_parameter(&self, name: &str, parameter: &str) -> Result<Option<Vec<u8>>> {
        match self.get(name) {
            None => Ok(None),
            Some(Header::Parameterized(header)) => Ok(Some(header.get_parameter(parameter))),
            Some(_) => Err(Error::new(
                Class::Logic,
                format!(
                    "Unable to get parameter \"{parameter}\" on header \"{name}\" as the header is not of class \"{}\".",
                    ParameterizedHeader::CLASS
                ),
            )),
        }
    }

    /// `setHeaderParameter($name, $parameter, $value)` (internal).
    pub fn set_header_parameter(
        &mut self,
        name: &str,
        parameter: &str,
        value: Option<&[u8]>,
    ) -> Result<()> {
        match self.get_mut(name) {
            None => Err(Error::new(
                Class::Logic,
                format!(
                    "Unable to set parameter \"{parameter}\" on header \"{name}\" as the header is not defined."
                ),
            )),
            Some(Header::Parameterized(header)) => header.set_parameter(parameter, value),
            Some(_) => Err(Error::new(
                Class::Logic,
                format!(
                    "Unable to set parameter \"{parameter}\" on header \"{name}\" as the header is not of class \"{}\".",
                    ParameterizedHeader::CLASS
                ),
            )),
        }
    }
}
