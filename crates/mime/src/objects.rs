//! An email, its headers and an address as PHP objects, which an
//! application's PHP-style code makes and changes by name: `new Email()`,
//! `new Address($address, $name)` and their methods.
//!
//! A setter gives `$this`: another value of the same message. The methods
//! for parts (`addPart()`, `getAttachments()`, `getBody()`) and for streams
//! are not there.
//!
//! Upstream: symfony/mime Email.php Address.php Header/Headers.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value, ops};

use crate::address::{self, Address, AddressArg};
use crate::email::{Email, PRIORITY_NORMAL};
use crate::exception::{Error, Result as MimeResult};
use crate::header::Headers;
use crate::message::AnyMessage;
use crate::part::Body;

/// `Email::class`.
pub const EMAIL: &str = "Symfony\\Component\\Mime\\Email";
const MESSAGE: &str = "Symfony\\Component\\Mime\\Message";
const RAW_MESSAGE: &str = "Symfony\\Component\\Mime\\RawMessage";
const HEADERS: &str = "Symfony\\Component\\Mime\\Header\\Headers";

type PhpResult = Result<Value, Thrown>;

const ADDRESS_METHODS: [&str; 6] = [
    "getAddress",
    "getName",
    "getEncodedAddress",
    "getEncodedName",
    "toString",
    "hasUnicodeLocalpart",
];

const EMAIL_METHODS: [&str; 37] = [
    "subject",
    "getSubject",
    "date",
    "getDate",
    "returnPath",
    "getReturnPath",
    "sender",
    "getSender",
    "addFrom",
    "from",
    "getFrom",
    "addReplyTo",
    "replyTo",
    "getReplyTo",
    "addTo",
    "to",
    "getTo",
    "addCc",
    "cc",
    "getCc",
    "addBcc",
    "bcc",
    "getBcc",
    "priority",
    "getPriority",
    "text",
    "getTextBody",
    "getTextCharset",
    "html",
    "getHtmlBody",
    "getHtmlCharset",
    "attach",
    "attachFromPath",
    "embed",
    "embedFromPath",
    "getHeaders",
    "toString",
];

const HEADERS_METHODS: [&str; 6] = [
    "addTextHeader",
    "has",
    "remove",
    "getNames",
    "toArray",
    "toString",
];

fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class_name(), PhpString::from(error.message()), 0)
}

fn bytes(text: impl AsRef<[u8]>) -> Value {
    Value::String(PhpString::from(text.as_ref().to_vec()))
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn names(methods: &[&str]) -> Vec<String> {
    methods.iter().map(|name| (*name).to_owned()).collect()
}

/// A `string` argument.
fn string(arguments: &[Value], position: usize) -> Result<Vec<u8>, Thrown> {
    let value = arguments.get(position).unwrap_or(&Value::Null);
    ops::to_string(value).map(|text| text.as_bytes().to_vec())
}

/// A `?string` argument whose default value is `null`.
fn optional_string(arguments: &[Value], position: usize) -> Result<Option<Vec<u8>>, Thrown> {
    match arguments.get(position) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => string(arguments, position).map(Some),
    }
}

/// A `?string` argument that is a name of characters, such as a media type.
fn optional_name(arguments: &[Value], position: usize) -> Result<Option<String>, Thrown> {
    let name = optional_string(arguments, position)?;
    Ok(name.map(|name| String::from_utf8_lossy(&name).into_owned()))
}

/// An [`Address`] as a PHP object.
#[derive(Debug, Clone)]
pub struct AddressObject(Address);

impl AddressObject {
    /// `new Address($address, $name = '')`.
    pub fn construct(arguments: &[Value]) -> PhpResult {
        let name = optional_string(arguments, 1)?.unwrap_or_default();
        let address = Address::new(string(arguments, 0)?, name);
        address.map(Self::value).map_err(|error| thrown(&error))
    }

    /// `Address::create($address)`.
    pub fn create(arguments: &[Value]) -> PhpResult {
        let address = address_argument(arguments.first().unwrap_or(&Value::Null))?;
        let address = Address::create(address);
        address.map(Self::value).map_err(|error| thrown(&error))
    }

    /// `address` as a PHP value.
    pub fn value(address: Address) -> Value {
        Value::new_object(Self(address))
    }

    /// The address that a value holds.
    pub fn of(value: &Value) -> Option<&Address> {
        Some(&value.as_object()?.downcast_ref::<Self>()?.0)
    }
}

impl PhpObject for AddressObject {
    fn class(&self) -> &'static str {
        address::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        names(&ADDRESS_METHODS)
    }

    fn call_method(&self, name: &str, _: &[Value]) -> Option<PhpResult> {
        let text = |text: MimeResult<Vec<u8>>| text.map(bytes).map_err(|error| thrown(&error));
        Some(match name.to_ascii_lowercase().as_str() {
            "getaddress" => Ok(bytes(self.0.get_address())),
            "getname" => Ok(bytes(self.0.get_name())),
            "getencodedaddress" => text(self.0.get_encoded_address()),
            "getencodedname" => Ok(bytes(self.0.get_encoded_name())),
            "tostring" => text(self.0.to_string()),
            "hasunicodelocalpart" => Ok(Value::Bool(self.0.has_unicode_localpart())),
            _ => return None,
        })
    }
}

/// `Address|string $address`.
fn address_argument(value: &Value) -> Result<AddressArg, Thrown> {
    if let Some(address) = AddressObject::of(value) {
        return Ok(AddressArg::Address(address.clone()));
    }
    ops::to_string(value).map(|text| AddressArg::String(text.as_bytes().to_vec()))
}

/// `Address|string ...$addresses`.
fn address_arguments(arguments: &[Value]) -> Result<Vec<AddressArg>, Thrown> {
    arguments.iter().map(address_argument).collect()
}

fn address_values(addresses: Vec<Address>) -> Value {
    list(addresses.into_iter().map(AddressObject::value))
}

/// A string body; the value of another body (a stream) is not there.
fn body_value(body: Option<&Body>) -> Value {
    match body {
        Some(Body::String(body)) => bytes(body),
        _ => Value::Null,
    }
}

/// A setter of an address list, `f(email, addresses)`.
type SetAddresses = fn(&mut Email, Vec<AddressArg>) -> MimeResult<&mut Email>;

/// An [`Email`] as a PHP object. Its clones are the same message.
#[derive(Debug, Clone)]
pub struct EmailObject(Arc<Mutex<AnyMessage>>);

impl From<Email> for EmailObject {
    fn from(email: Email) -> Self {
        Self(Arc::new(Mutex::new(email.into())))
    }
}

impl EmailObject {
    /// `new Email()`.
    pub fn construct() -> Value {
        Value::new_object(Self::from(Email::new(None, None)))
    }

    /// The message that a value holds, which the value's holders share.
    pub fn message_of(value: &Value) -> Option<Arc<Mutex<AnyMessage>>> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }

    /// Calls `f` with the email. It is an [`Email`] as long as nobody
    /// replaces the message; another message gives `default`.
    fn with<T>(&self, default: T, f: impl FnOnce(&mut Email) -> T) -> T {
        match &mut *self.0.lock().unwrap_or_else(PoisonError::into_inner) {
            AnyMessage::Email(email) => f(email),
            AnyMessage::Raw(_) | AnyMessage::Message(_) => default,
        }
    }

    /// Changes the email and gives `$this`.
    fn change(&self, f: impl FnOnce(&mut Email) -> MimeResult<&mut Email>) -> PhpResult {
        self.with(Ok(()), |email| f(email).map(drop))
            .map(|()| Value::new_object(self.clone()))
            .map_err(|error| thrown(&error))
    }

    fn change_addresses(&self, arguments: &[Value], set: SetAddresses) -> PhpResult {
        let addresses = address_arguments(arguments)?;
        self.change(|email| set(email, addresses))
    }

    /// Calls a method that changes the addresses; `None` for another method.
    fn set_addresses(&self, name: &str, arguments: &[Value]) -> Option<PhpResult> {
        let set: SetAddresses = match name {
            "addfrom" => |email, list| email.add_from(list),
            "from" => |email, list| email.from(list),
            "addreplyto" => |email, list| email.add_reply_to(list),
            "replyto" => |email, list| email.reply_to(list),
            "addto" => |email, list| email.add_to(list),
            "to" => |email, list| email.to(list),
            "addcc" => |email, list| email.add_cc(list),
            "cc" => |email, list| email.cc(list),
            "addbcc" => |email, list| email.add_bcc(list),
            "bcc" => |email, list| email.bcc(list),
            _ => return None,
        };
        Some(self.change_addresses(arguments, set))
    }

    /// `text()` or `html()`.
    fn set_body(
        &self,
        arguments: &[Value],
        set: for<'a> fn(&'a mut Email, Option<Body>, &str) -> MimeResult<&'a mut Email>,
    ) -> PhpResult {
        let body = optional_string(arguments, 0)?.map(Body::String);
        let charset = optional_name(arguments, 1)?.unwrap_or_else(|| "utf-8".to_owned());
        self.change(|email| set(email, body, &charset))
    }

    /// `attach()`, `attachFromPath()`, `embed()` or `embedFromPath()`.
    fn add_file(
        &self,
        arguments: &[Value],
        add: impl FnOnce(&mut Email, Vec<u8>, Option<&[u8]>, Option<&str>) -> MimeResult<()>,
    ) -> PhpResult {
        let content = string(arguments, 0)?;
        let name = optional_string(arguments, 1)?;
        let content_type = optional_name(arguments, 2)?;
        self.change(|email| {
            add(email, content, name.as_deref(), content_type.as_deref())?;
            Ok(email)
        })
    }

    /// Calls a method that gives `$this`; `None` for another method.
    fn configure(&self, name: &str, arguments: &[Value]) -> Option<PhpResult> {
        let address = || address_argument(arguments.first().unwrap_or(&Value::Null));
        Some(match name {
            "subject" => {
                string(arguments, 0).and_then(|subject| self.change(|email| email.subject(subject)))
            }
            "date" => match arguments.first().and_then(date_of) {
                Some(date) => self.change(|email| email.date(date)),
                None => Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{EMAIL}::date(): Argument #1 ($dateTime) must be of type DateTimeInterface, {} given",
                        arguments.first().unwrap_or(&Value::Null).debug_type()
                    ),
                    0,
                )),
            },
            "returnpath" => {
                address().and_then(|address| self.change(|email| email.return_path(address)))
            }
            "sender" => address().and_then(|address| self.change(|email| email.sender(address))),
            "priority" => {
                let priority = arguments.first().map_or(PRIORITY_NORMAL, ops::to_int);
                self.change(|email| email.priority(priority))
            }
            "text" => self.set_body(arguments, Email::text),
            "html" => self.set_body(arguments, Email::html),
            "attach" => self.add_file(arguments, |email, body, name, content_type| {
                email
                    .attach(Body::String(body), name, content_type)
                    .map(drop)
            }),
            "attachfrompath" => self.add_file(arguments, |email, path, name, content_type| {
                email.attach_from_path(path, name, content_type).map(drop)
            }),
            "embed" => self.add_file(arguments, |email, body, name, content_type| {
                email
                    .embed(Body::String(body), name, content_type)
                    .map(drop)
            }),
            "embedfrompath" => self.add_file(arguments, |email, path, name, content_type| {
                email.embed_from_path(path, name, content_type).map(drop)
            }),
            _ => return self.set_addresses(name, arguments),
        })
    }

    /// The result of a getter; `None` for another method.
    fn read(email: &Email, name: &str) -> Option<PhpResult> {
        let address =
            |address: Option<Address>| Ok(address.map_or(Value::Null, AddressObject::value));
        let charset = |charset: Option<&str>| Ok(charset.map_or(Value::Null, Value::from));
        Some(match name {
            "getsubject" => Ok(email.get_subject().map_or(Value::Null, bytes)),
            "getdate" => Ok(email.get_date().map_or(Value::Null, DateTime::object)),
            "getreturnpath" => address(email.get_return_path()),
            "getsender" => address(email.get_sender()),
            "getfrom" => Ok(address_values(email.get_from())),
            "getreplyto" => Ok(address_values(email.get_reply_to())),
            "getto" => Ok(address_values(email.get_to())),
            "getcc" => Ok(address_values(email.get_cc())),
            "getbcc" => Ok(address_values(email.get_bcc())),
            "getpriority" => Ok(Value::Int(email.get_priority())),
            "gettextbody" => Ok(body_value(email.get_text_body())),
            "gettextcharset" => charset(email.get_text_charset()),
            "gethtmlbody" => Ok(body_value(email.get_html_body())),
            "gethtmlcharset" => charset(email.get_html_charset()),
            "tostring" => {
                let message = email.to_string();
                message.map(bytes).map_err(|error| thrown(&error))
            }
            _ => return None,
        })
    }
}

impl PhpObject for EmailObject {
    fn class(&self) -> &'static str {
        self.with(EMAIL, |email| email.class())
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let is_email = [EMAIL, MESSAGE, RAW_MESSAGE]
            .iter()
            .any(|name| name.eq_ignore_ascii_case(class));
        is_email || self.with(false, |email| email.is_a(class))
    }

    fn methods(&self) -> Vec<String> {
        names(&EMAIL_METHODS)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<PhpResult> {
        let name = name.to_ascii_lowercase();
        if name == "getheaders" {
            return Some(Ok(Value::new_object(EmailHeadersObject(self.clone()))));
        }
        self.configure(&name, arguments)
            .or_else(|| self.with(None, |email| Self::read(email, &name)))
    }
}

/// `$email->getHeaders()`: a change of them changes the email.
#[derive(Debug)]
struct EmailHeadersObject(EmailObject);

impl EmailHeadersObject {
    /// The result of a method; `None` for a method that is not there.
    fn call(headers: &mut Headers, name: &str, arguments: &[Value]) -> Option<PhpResult> {
        let header = || {
            let header = string(arguments, 0);
            header.map(|name| String::from_utf8_lossy(&name).into_owned())
        };
        Some(match name {
            "has" => header().map(|name| Value::Bool(headers.has(&name))),
            "remove" => header().map(|name| {
                headers.remove(&name);
                Value::Null
            }),
            "getnames" => Ok(list(headers.get_names().into_iter().map(Value::from))),
            "toarray" => headers
                .to_array()
                .map(|lines| list(lines.into_iter().map(bytes)))
                .map_err(|error| thrown(&error)),
            "tostring" => headers
                .to_string()
                .map(bytes)
                .map_err(|error| thrown(&error)),
            _ => return None,
        })
    }

    /// `addTextHeader($name, $value)`, which gives `$this`.
    fn add_text_header(&self, arguments: &[Value]) -> PhpResult {
        let name = string(arguments, 0)?;
        let value = string(arguments, 1)?;
        let added = self.0.with(Ok(()), |email| {
            let headers = email.get_headers_mut();
            let name = String::from_utf8_lossy(&name);
            headers.add_text_header(&name, value).map(drop)
        });
        added
            .map(|()| Value::new_object(Self(self.0.clone())))
            .map_err(|error| thrown(&error))
    }
}

impl PhpObject for EmailHeadersObject {
    fn class(&self) -> &'static str {
        HEADERS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        names(&HEADERS_METHODS)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<PhpResult> {
        let name = name.to_ascii_lowercase();
        if name == "addtextheader" {
            return Some(self.add_text_header(arguments));
        }
        let call = |email: &mut Email| Self::call(email.get_headers_mut(), &name, arguments);
        self.0.with(None, call)
    }
}
