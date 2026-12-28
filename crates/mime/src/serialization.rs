//! PHP's `serialize()` and `unserialize()` of the mime parts and messages:
//! their `__serialize()` and `__unserialize()` methods, and the native
//! serialization of `Headers`, the header classes, `Address`, `File` and
//! `DateTimeImmutable` that they carry (`tests/data/serialize.json`,
//! recorded by `scripts/record.sh mime-serialize`).
//!
//! Like PHP, `serialize()` first turns a stream body of a `TextPart` (or
//! `DataPart`) and an `Email` text or HTML body into its contents, so it
//! takes the value to change. Only the classes of this crate, and the
//! `Email` subclasses that another crate registers with
//! [`register_email_subclass()`], are read back: PHP subclasses of the parts
//! do not exist here. A value that a Rust type
//! cannot hold (a `FormDataPart` field that is not a string, a part or an
//! array) is refused with [`Class::NotPorted`].
//!
//! Upstream: symfony/mime RawMessage.php Message.php Email.php Part/AbstractPart.php Part/TextPart.php Part/DataPart.php Part/MessagePart.php Part/SMimePart.php Part/AbstractPgpPart.php Part/AbstractMultipartPart.php Part/Multipart/RelatedPart.php Part/Multipart/FormDataPart.php

use std::sync::Arc;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{
    self, Classes, Constructor, TryConstructor, Unserializer,
};
use php2rs_compatibility_tools::value::{
    Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value,
};

use crate::address::{self, Address};
use crate::email::Email;
use crate::email_subclass::EmailSubclassReader;
use crate::exception::{Class, Error, Result};
use crate::group::{self, AddressListEntry, Group};
use crate::header::{
    DateHeader, Header, HeaderBase, Headers, IdentificationHeader, MailboxHeader,
    MailboxListHeader, ParameterizedHeader, PathHeader, UnstructuredHeader,
};
use crate::message::{AnyMessage, Message};
use crate::part::multipart::{FormKey, FormValue};
use crate::part::{
    Body, DataPart, File, MessagePart, Multipart, MultipartPart, Part, Pgp, PgpPart, SMimePart,
    TextPart,
};
use crate::raw_message::RawMessage;

const ABSTRACT_HEADER: &str = "Symfony\\Component\\Mime\\Header\\AbstractHeader";
const ABSTRACT_PART: &str = "Symfony\\Component\\Mime\\Part\\AbstractPart";
const ABSTRACT_MULTIPART: &str = "Symfony\\Component\\Mime\\Part\\AbstractMultipartPart";
const FILE: &str = "Symfony\\Component\\Mime\\Part\\File";
const RFC2231_ENCODER: &str = "Symfony\\Component\\Mime\\Encoder\\Rfc2231Encoder";
const ALTERNATIVE: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\AlternativePart";
const MIXED: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\MixedPart";
const DIGEST: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\DigestPart";
const RELATED: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\RelatedPart";
const FORM_DATA: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\FormDataPart";
const PGP_ENCRYPTED: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\PgpEncryptedPart";
const PGP_SIGNED: &str = "Symfony\\Component\\Mime\\Part\\Multipart\\PgpSignedPart";
const ABSTRACT_PGP: &str = "Symfony\\Component\\Mime\\Part\\AbstractPgpPart";
const DATE_TIME_IMMUTABLE: &str = "DateTimeImmutable";

/// The classes whose objects carry `__serialize()` data (the others carry
/// their properties).
const MAGIC: &[&str] = &[
    RawMessage::CLASS,
    Message::CLASS,
    Email::CLASS,
    Email::DRAFT_CLASS,
    TextPart::CLASS,
    DataPart::CLASS,
    MessagePart::CLASS,
    SMimePart::CLASS,
    ALTERNATIVE,
    MIXED,
    DIGEST,
    RELATED,
    FORM_DATA,
    PGP_ENCRYPTED,
    PGP_SIGNED,
    Pgp::EncryptedInitialization.class(),
    Pgp::EncryptedMessage.class(),
    Pgp::Key.class(),
    Pgp::Signature.class(),
];

/// The classes stored with their properties.
const NATIVE: &[&str] = &[
    Headers::CLASS,
    UnstructuredHeader::CLASS,
    ParameterizedHeader::CLASS,
    DateHeader::CLASS,
    MailboxHeader::CLASS,
    MailboxListHeader::CLASS,
    IdentificationHeader::CLASS,
    PathHeader::CLASS,
    address::CLASS,
    group::CLASS,
    FILE,
    RFC2231_ENCODER,
];

/// An object of a mime class as PHP stores it: its `__serialize()` array
/// (`magic`) or its properties.
#[derive(Debug, Clone)]
struct State {
    class: String,
    data: PhpArray,
    magic: bool,
}

impl PhpObject for State {
    fn class(&self) -> &str {
        &self.class
    }

    fn properties(&self) -> PhpArray {
        self.data.clone()
    }

    fn magic_serialize(&self) -> Option<PhpArray> {
        self.magic.then(|| self.data.clone())
    }
}

fn object(class: &str, data: PhpArray, magic: bool) -> Value {
    Value::new_object(State {
        class: class.to_owned(),
        data,
        magic,
    })
}

/// The key of a private property: `"\0Class\0name"`.
fn private(class: &str, name: &str) -> String {
    format!("\0{class}\0{name}")
}

fn bytes(value: &[u8]) -> Value {
    Value::String(PhpString::from(value))
}

fn opt_str(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

fn opt_bytes(value: Option<&[u8]>) -> Value {
    value.map_or(Value::Null, bytes)
}

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn array(entries: impl IntoIterator<Item = (Key, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (k, v) in entries {
        array.insert(k, v);
    }
    array
}

// ---------------------------------------------------------------------
// serialize()

fn address_value(address: &Address) -> Value {
    let class = address::CLASS;
    object(
        class,
        array([
            (
                private(class, "address").into(),
                bytes(address.get_address()),
            ),
            (private(class, "name").into(), bytes(address.get_name())),
        ]),
        false,
    )
}

fn header_value(header: &Header) -> Value {
    let class = header.class();
    let mut data = array([
        (
            private(ABSTRACT_HEADER, "name").into(),
            header.get_name().into(),
        ),
        (
            private(ABSTRACT_HEADER, "lineLength").into(),
            header.get_max_line_length().into(),
        ),
        (
            private(ABSTRACT_HEADER, "lang").into(),
            opt_str(header.get_language()),
        ),
        (
            private(ABSTRACT_HEADER, "charset").into(),
            header.get_charset().into(),
        ),
    ]);
    match header {
        Header::Unstructured(h) => {
            data.insert(private(class, "value"), bytes(h.get_value()));
        }
        Header::Parameterized(h) => {
            data.insert(
                private(UnstructuredHeader::CLASS, "value"),
                bytes(h.get_value()),
            );
            let encoder = if h.get_name().eq_ignore_ascii_case("content-type") {
                Value::Null
            } else {
                object(RFC2231_ENCODER, PhpArray::new(), false)
            };
            data.insert(private(class, "encoder"), encoder);
            let parameters = array(
                h.get_parameters()
                    .iter()
                    .map(|(k, v)| (Key::from_bytes(k.as_bytes()), opt_bytes(v.as_deref()))),
            );
            data.insert(private(class, "parameters"), Value::Array(parameters));
        }
        Header::Date(h) => {
            data.insert(
                private(class, "dateTime"),
                Value::new_object(h.get_date_time().clone()),
            );
        }
        Header::Mailbox(h) => {
            data.insert(private(class, "address"), address_value(h.get_address()));
        }
        Header::Path(h) => {
            data.insert(private(class, "address"), address_value(h.get_address()));
        }
        Header::MailboxList(h) => {
            data.insert(
                private(class, "addresses"),
                list(h.get_address_list().iter().map(entry_value)),
            );
        }
        Header::Identification(h) => {
            data.insert(
                private(class, "ids"),
                list(h.get_ids().iter().map(|id| bytes(id))),
            );
            data.insert(
                private(class, "idsAsAddresses"),
                list(h.ids_as_addresses().iter().map(address_value)),
            );
        }
    }
    object(class, data, false)
}

fn entry_value(entry: &AddressListEntry) -> Value {
    let group = match entry {
        AddressListEntry::Address(address) => return address_value(address),
        AddressListEntry::Group(group) => group,
    };
    let class = group::CLASS;
    object(
        class,
        array([
            (private(class, "name").into(), bytes(group.get_name())),
            (
                private(class, "addresses").into(),
                list(group.get_addresses().iter().map(address_value)),
            ),
        ]),
        false,
    )
}

fn headers_value(headers: &Headers) -> Value {
    let class = Headers::CLASS;
    let by_name = array(headers.entries().iter().map(|(name, list_of)| {
        (
            Key::from_bytes(name.as_bytes()),
            list(list_of.iter().map(header_value)),
        )
    }));
    object(
        class,
        array([
            (private(class, "headers").into(), Value::Array(by_name)),
            (
                private(class, "lineLength").into(),
                headers.get_max_line_length().into(),
            ),
        ]),
        false,
    )
}

fn file_value(file: &File) -> Value {
    object(
        FILE,
        array([
            (private(FILE, "path").into(), bytes(file.get_path())),
            (private(FILE, "filename").into(), opt_bytes(file.filename())),
        ]),
        false,
    )
}

/// A body as `__serialize()` stores it: a string, or a `File` (a stream
/// is read).
fn body_value(body: &Body) -> Result<Value> {
    Ok(match body {
        Body::String(s) => bytes(s),
        Body::File(file) => file_value(file),
        Body::Stream(_) => bytes(&TextPart::plain(body.clone())?.get_body()?),
    })
}

/// `TextPart::__serialize()` without `_headers`.
fn text_state(part: &TextPart) -> Result<Vec<(Key, Value)>> {
    Ok(vec![
        ("body".into(), body_value(part.body())?),
        ("charset".into(), opt_str(part.get_charset())),
        ("subtype".into(), part.get_media_subtype().into()),
        ("disposition".into(), opt_str(part.get_disposition())),
        ("name".into(), opt_bytes(part.get_name())),
        ("encoding".into(), part.get_encoding().into()),
        (
            "explicitEncoding".into(),
            part.get_explicit_encoding().is_some().into(),
        ),
    ])
}

fn form_key(key: &FormKey) -> Key {
    match key {
        FormKey::Int(i) => Key::Int(*i),
        FormKey::String(s) => Key::from_bytes(s),
    }
}

fn form_value(value: &FormValue) -> Result<Value> {
    Ok(match value {
        FormValue::String(s) => bytes(s),
        FormValue::Part(part) => part_value(part)?,
        FormValue::Array(entries) => Value::Array(form_fields(entries)?),
    })
}

fn form_fields(entries: &[(FormKey, FormValue)]) -> Result<PhpArray> {
    let mut fields = PhpArray::new();
    for (k, v) in entries {
        fields.insert(form_key(k), form_value(v)?);
    }
    Ok(fields)
}

/// `__serialize()` of a part.
fn part_data(part: &Part) -> Result<PhpArray> {
    Ok(match part {
        Part::Text(p) => {
            let mut data = array([("_headers".into(), headers_value(p.get_headers()))]);
            for (k, v) in text_state(p)? {
                data.insert(k, v);
            }
            data
        }
        Part::Data(p) => {
            let text = p.as_text_part();
            array([
                ("_headers".into(), headers_value(text.get_headers())),
                ("_parent".into(), Value::Array(array(text_state(text)?))),
                ("filename".into(), opt_bytes(p.get_filename())),
                ("mediaType".into(), p.get_media_type().into()),
                ("cid".into(), opt_str(p.cid())),
            ])
        }
        Part::Message(p) => array([("message".into(), message_value(p.get_message())?)]),
        Part::SMime(p) => array([
            ("_headers".into(), headers_value(p.get_headers())),
            ("body".into(), bytes(p.body())),
            ("type".into(), p.get_media_type().into()),
            ("subtype".into(), p.get_media_subtype().into()),
            (
                "parameters".into(),
                Value::Array(array(p.get_parameters().iter().map(|(k, v)| {
                    (Key::from_bytes(k.as_bytes()), opt_bytes(v.as_deref()))
                }))),
            ),
        ]),
        Part::Pgp(p) => array([
            ("headers".into(), headers_value(p.get_headers())),
            ("body".into(), bytes(p.body())),
        ]),
        Part::Multipart(p) => {
            let mut parts = Vec::new();
            for part in p.own_parts() {
                parts.push(part_value(part)?);
            }
            let mut data = array([
                ("headers".into(), headers_value(p.get_headers())),
                ("boundary".into(), opt_str(p.stored_boundary())),
                ("parts".into(), list(parts)),
            ]);
            match p.kind() {
                Multipart::Related { main } => {
                    data.insert("mainPart", part_value(main)?);
                }
                Multipart::FormData { fields } => {
                    data.insert("fields", Value::Array(form_fields(fields)?));
                }
                Multipart::Alternative
                | Multipart::Mixed
                | Multipart::Digest
                | Multipart::PgpEncrypted
                | Multipart::PgpSigned => {}
            }
            data
        }
    })
}

fn part_value(part: &Part) -> Result<Value> {
    Ok(object(part.class(), part_data(part)?, true))
}

/// `__serialize()` of a message.
fn message_data(message: &AnyMessage) -> Result<PhpArray> {
    Ok(match message {
        AnyMessage::Raw(m) => PhpArray::list([bytes(&m.to_string()?)]),
        AnyMessage::Message(m) => base_message_data(m)?,
        AnyMessage::Email(e) => {
            let body = |body: Option<&Body>| body.map_or(Ok(Value::Null), body_value);
            let mut attachments = Vec::new();
            for attachment in e.get_attachments() {
                attachments.push(part_value(&Part::Data(attachment))?);
            }
            let email_data = PhpArray::list([
                body(e.get_text_body())?,
                opt_str(e.get_text_charset()),
                body(e.get_html_body())?,
                opt_str(e.get_html_charset()),
                list(attachments),
                Value::Array(base_message_data(e.as_message())?),
            ]);
            match e.subclass() {
                Some(subclass) => subclass.serialize(email_data)?,
                None => email_data,
            }
        }
    })
}

fn base_message_data(message: &Message) -> Result<PhpArray> {
    Ok(PhpArray::list([
        headers_value(message.get_headers()),
        message.get_body().map_or(Ok(Value::Null), part_value)?,
    ]))
}

fn message_class(message: &AnyMessage) -> &'static str {
    match message {
        AnyMessage::Raw(_) => RawMessage::CLASS,
        AnyMessage::Message(_) => Message::CLASS,
        AnyMessage::Email(e) => e.class(),
    }
}

fn message_value(message: &AnyMessage) -> Result<Value> {
    Ok(object(message_class(message), message_data(message)?, true))
}

/// What `__serialize()` changes first: stream bodies become strings.
fn freeze_part(part: &mut Part) -> Result<()> {
    match part {
        Part::Text(p) => p.freeze_body(),
        Part::Data(p) => p.as_text_part_mut().freeze_body(),
        Part::Message(_) | Part::SMime(_) | Part::Pgp(_) => Ok(()),
        Part::Multipart(p) => {
            let (parts, kind) = p.parts_and_kind_mut();
            for part in parts {
                freeze_part(part)?;
            }
            if let Multipart::Related { main } = kind {
                freeze_part(main)?;
            }
            Ok(())
        }
    }
}

fn freeze_message(message: &mut AnyMessage) -> Result<()> {
    let message = match message {
        AnyMessage::Raw(_) => return Ok(()),
        AnyMessage::Message(m) => &mut **m,
        AnyMessage::Email(e) => {
            e.freeze_bodies()?;
            e.message_mut()
        }
    };
    message.get_body_mut().map_or(Ok(()), freeze_part)
}

/// `$part->__serialize()`.
///
/// # Errors
///
/// When a body cannot be read.
pub fn serialize_part_data(part: &mut Part) -> Result<PhpArray> {
    freeze_part(part)?;
    part_data(part)
}

/// `serialize($part)`.
///
/// # Errors
///
/// When a body cannot be read.
pub fn serialize_part(part: &mut Part) -> Result<Vec<u8>> {
    freeze_part(part)?;
    Ok(serialize::serialize(&part_value(part)?).as_bytes().to_vec())
}

/// `$message->__serialize()`.
///
/// # Errors
///
/// When a body cannot be read or a raw message was already read.
pub fn serialize_message_data(message: &mut AnyMessage) -> Result<PhpArray> {
    freeze_message(message)?;
    message_data(message)
}

/// `serialize($message)`.
///
/// # Errors
///
/// When a body cannot be read or a raw message was already read.
pub fn serialize_message(message: &mut AnyMessage) -> Result<Vec<u8>> {
    freeze_message(message)?;
    Ok(serialize::serialize(&message_value(message)?)
        .as_bytes()
        .to_vec())
}

/// `$part` as `serialize()` writes it: a value to put in a payload built
/// by hand.
///
/// # Errors
///
/// When a body cannot be read.
pub fn part_object(part: &mut Part) -> Result<Value> {
    freeze_part(part)?;
    part_value(part)
}

/// `$headers` as `serialize()` writes it.
pub fn headers_object(headers: &Headers) -> Value {
    headers_value(headers)
}

/// `serialize()` of a `__serialize()` array as an object of `class`: the
/// payload a test builds by hand (`O:...:{` and each key and value).
pub fn serialize_payload(class: &str, data: &PhpArray) -> Vec<u8> {
    serialize::serialize(&object(class, data.clone(), true))
        .as_bytes()
        .to_vec()
}

// ---------------------------------------------------------------------
// unserialize()

/// The PHP subclasses of `Email` that other crates registered, with their
/// `__unserialize()`.
static EMAIL_SUBCLASSES: std::sync::RwLock<Vec<(&'static str, EmailSubclassReader)>> =
    std::sync::RwLock::new(Vec::new());

/// Registers a PHP subclass of `Email` (twig-bridge's `TemplatedEmail`):
/// `unserialize()` reads its objects with `read`.
pub fn register_email_subclass(class: &'static str, read: EmailSubclassReader) {
    let mut subclasses = EMAIL_SUBCLASSES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !subclasses.iter().any(|(c, _)| *c == class) {
        subclasses.push((class, read));
    }
}

/// What makes an object of a class from its serialized properties.
pub type ObjectReader = fn(PhpArray) -> std::result::Result<Object, Thrown>;

/// The classes of the objects that a registered subclass of `Email` holds.
static OBJECT_CLASSES: std::sync::RwLock<Vec<(&'static str, ObjectReader)>> =
    std::sync::RwLock::new(Vec::new());

/// Registers a class whose objects a subclass of `Email` holds (mailer's
/// `RemoteTemplate`): `unserialize()` makes them with `read`.
pub fn register_object_class(class: &'static str, read: ObjectReader) {
    let mut classes = OBJECT_CLASSES
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !classes.iter().any(|(c, _)| *c == class) {
        classes.push((class, read));
    }
}

/// The `__unserialize()` of a registered subclass of `Email`.
fn email_subclass(class: &str) -> Option<EmailSubclassReader> {
    EMAIL_SUBCLASSES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .find(|(c, _)| c.eq_ignore_ascii_case(class))
        .map(|(_, read)| *read)
}

/// The registered subclasses of `Email`.
fn email_subclasses() -> Vec<&'static str> {
    EMAIL_SUBCLASSES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .map(|(class, _)| *class)
        .collect()
}

fn bad_method_call(class: &str) -> Error {
    Error::new(Class::BadMethodCall, format!("Cannot unserialize {class}"))
}

/// PHP's `TypeError` for a typed property.
fn property_type_error(class: &str, property: &str, ty: &str, value: Option<&Value>) -> Error {
    let given = value.map_or_else(|| "null".to_owned(), Value::value_name);
    Error::new(
        Class::Type,
        format!("Cannot assign {given} to property {class}::${property} of type {ty}"),
    )
}

fn not_ported(what: &str) -> Error {
    Error::new(
        Class::NotPorted,
        format!("unserialize(): {what} cannot be held by the Rust types"),
    )
}

fn thrown(thrown: &Thrown) -> Error {
    let class = if thrown.class == "Error" {
        Class::PhpError
    } else {
        Class::NotPorted
    };
    Error::new(class, thrown.message.to_string_lossy().into_owned())
}

/// The first of `keys` that is set and not null (`$a ?? $b ?? ...`).
fn pick<'a>(data: &'a PhpArray, keys: &[&str]) -> Option<&'a Value> {
    keys.iter()
        .filter_map(|k| data.get(&Key::from_bytes(k.as_bytes())))
        .find(|v| !matches!(v, Value::Null))
}

fn state(value: &Value) -> Option<&State> {
    value.as_object().and_then(|o| o.downcast_ref::<State>())
}

fn state_of<'a>(value: &'a Value, class: &str) -> Option<&'a PhpArray> {
    state(value)
        .filter(|s| s.class.eq_ignore_ascii_case(class))
        .map(|s| &s.data)
}

fn is_part(value: &Value) -> bool {
    state(value).is_some_and(|s| {
        s.magic
            && [
                TextPart::CLASS,
                DataPart::CLASS,
                MessagePart::CLASS,
                SMimePart::CLASS,
                ALTERNATIVE,
                MIXED,
                DIGEST,
                RELATED,
                FORM_DATA,
                PGP_ENCRYPTED,
                PGP_SIGNED,
            ]
            .iter()
            .chain(&Pgp::ALL.map(Pgp::class))
            .any(|c| c.eq_ignore_ascii_case(&s.class))
    })
}

fn string(value: &Value) -> Option<&[u8]> {
    value.as_string().map(PhpString::as_bytes)
}

fn utf8(value: &[u8]) -> Result<String> {
    String::from_utf8(value.to_vec()).map_err(|_| not_ported("a name that is not UTF-8"))
}

/// A typed property of a native object: `string`.
fn string_prop(data: &PhpArray, class: &str, owner: &str, name: &str) -> Result<Vec<u8>> {
    let value = data.get(&Key::from(private(owner, name)));
    match value.and_then(string) {
        Some(s) => Ok(s.to_vec()),
        None => Err(property_type_error(class, name, "string", value)),
    }
}

fn address_from(value: &Value) -> Result<Address> {
    let data = state_of(value, address::CLASS).ok_or_else(|| not_ported("an address"))?;
    let class = address::CLASS;
    Ok(Address::from_raw(
        string_prop(data, class, class, "address")?,
        string_prop(data, class, class, "name")?,
    ))
}

fn addresses_from(value: Option<&Value>) -> Result<Vec<Address>> {
    match value {
        Some(Value::Array(a)) => a.values().map(address_from).collect(),
        _ => Err(not_ported("an address list")),
    }
}

/// The `Address|Group` entries of a `MailboxListHeader`.
fn entries_from(value: Option<&Value>) -> Result<Vec<AddressListEntry>> {
    let class = group::CLASS;
    let Some(Value::Array(entries)) = value else {
        return Err(not_ported("an address list"));
    };
    entries
        .values()
        .map(|entry| match state_of(entry, class) {
            None => address_from(entry).map(AddressListEntry::Address),
            Some(data) => Ok(AddressListEntry::Group(Group::from_raw(
                string_prop(data, class, class, "name")?,
                addresses_from(data.get(&Key::from(private(class, "addresses"))))?,
            ))),
        })
        .collect()
}

fn header_from(value: &Value) -> Result<Header> {
    let state = state(value).ok_or_else(|| not_ported("a header"))?;
    let (class, data) = (state.class.as_str(), &state.data);
    let get = |owner: &str, name: &str| data.get(&Key::from(private(owner, name)));
    let name = utf8(&string_prop(data, class, ABSTRACT_HEADER, "name")?)?;
    let line_length = match get(ABSTRACT_HEADER, "lineLength") {
        Some(Value::Int(i)) => *i,
        other => return Err(property_type_error(class, "lineLength", "int", other)),
    };
    let lang = match get(ABSTRACT_HEADER, "lang") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(utf8(s.as_bytes())?),
        other => return Err(property_type_error(class, "lang", "?string", other)),
    };
    let charset = utf8(&string_prop(data, class, ABSTRACT_HEADER, "charset")?)?;
    let mut header: Header = if class.eq_ignore_ascii_case(UnstructuredHeader::CLASS) {
        let value = string_prop(data, class, UnstructuredHeader::CLASS, "value")?;
        UnstructuredHeader::new(&name, value)?.into()
    } else if class.eq_ignore_ascii_case(ParameterizedHeader::CLASS) {
        let value = string_prop(data, class, UnstructuredHeader::CLASS, "value")?;
        let mut parameters = Vec::new();
        match get(class, "parameters") {
            Some(Value::Array(a)) => {
                for (k, v) in a.iter() {
                    let v = match v {
                        Value::Null => None,
                        v => Some(string(v).ok_or_else(|| not_ported("a parameter"))?),
                    };
                    parameters.push((utf8(&k.bytes())?, v));
                }
            }
            other => return Err(property_type_error(class, "parameters", "array", other)),
        }
        ParameterizedHeader::new(&name, value, parameters)?.into()
    } else if class.eq_ignore_ascii_case(DateHeader::CLASS) {
        let date_time = get(class, "dateTime")
            .and_then(Value::as_object)
            .and_then(|o| o.downcast_ref::<DateTimeImmutable>())
            .ok_or_else(|| {
                property_type_error(
                    class,
                    "dateTime",
                    "DateTimeImmutable",
                    get(class, "dateTime"),
                )
            })?;
        DateHeader::new(&name, date_time.clone())?.into()
    } else if class.eq_ignore_ascii_case(MailboxHeader::CLASS) {
        let address = get(class, "address").ok_or_else(|| not_ported("an address"))?;
        MailboxHeader::new(&name, address_from(address)?)?.into()
    } else if class.eq_ignore_ascii_case(PathHeader::CLASS) {
        let address = get(class, "address").ok_or_else(|| not_ported("an address"))?;
        PathHeader::new(&name, address_from(address)?)?.into()
    } else if class.eq_ignore_ascii_case(MailboxListHeader::CLASS) {
        MailboxListHeader::new(&name, entries_from(get(class, "addresses"))?)?.into()
    } else if class.eq_ignore_ascii_case(IdentificationHeader::CLASS) {
        let ids = match get(class, "ids") {
            Some(Value::Array(a)) => a
                .values()
                .map(|v| string(v).ok_or_else(|| not_ported("an id")))
                .collect::<Result<Vec<_>>>()?,
            other => return Err(property_type_error(class, "ids", "array", other)),
        };
        IdentificationHeader::new(&name, ids)?.into()
    } else {
        return Err(not_ported("a header of another class"));
    };
    header.set_base(HeaderBase::from_raw(name, line_length, lang, charset));
    Ok(header)
}

fn headers_from(value: &Value) -> Result<Headers> {
    let class = Headers::CLASS;
    let data = state_of(value, class).ok_or_else(|| not_ported("headers"))?;
    let mut entries = Vec::new();
    match data.get(&Key::from(private(class, "headers"))) {
        Some(Value::Array(by_name)) => {
            for (name, list_of) in by_name.iter() {
                let Value::Array(list_of) = list_of else {
                    return Err(not_ported("a header list"));
                };
                let headers = list_of.values().map(header_from).collect::<Result<_>>()?;
                entries.push((utf8(&name.bytes())?, headers));
            }
        }
        other => return Err(property_type_error(class, "headers", "array", other)),
    }
    let line_length = match data.get(&Key::from(private(class, "lineLength"))) {
        Some(Value::Int(i)) => *i,
        other => return Err(property_type_error(class, "lineLength", "int", other)),
    };
    Ok(Headers::from_entries(entries, line_length))
}

/// `$this->headers = $value` on an `AbstractPart`.
fn part_headers(value: Option<&Value>) -> Result<Headers> {
    match value {
        Some(v) if state_of(v, Headers::CLASS).is_some() => headers_from(v),
        other => Err(property_type_error(
            ABSTRACT_PART,
            "headers",
            Headers::CLASS,
            other,
        )),
    }
}

fn file_from(data: &PhpArray) -> Result<File> {
    let path = string_prop(data, FILE, FILE, "path")?;
    let filename = match data.get(&Key::from(private(FILE, "filename"))) {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.as_bytes().to_vec()),
        other => return Err(property_type_error(FILE, "filename", "?string", other)),
    };
    Ok(File::new(path, filename.as_deref()))
}

fn body_from(value: Option<&Value>, class: &str) -> Result<Body> {
    match value {
        Some(Value::String(s)) => Ok(Body::String(s.as_bytes().to_vec())),
        Some(v) => match state_of(v, FILE) {
            Some(data) => Ok(Body::File(file_from(data)?)),
            None => Err(bad_method_call(class)),
        },
        None => Err(bad_method_call(class)),
    }
}

fn opt_string_value(value: Option<&Value>) -> Result<Option<String>> {
    match value {
        Some(Value::String(s)) => Ok(Some(utf8(s.as_bytes())?)),
        _ => Ok(None),
    }
}

/// `TextPart::__unserialize()`.
fn text_part_from(data: &PhpArray) -> Result<TextPart> {
    let class = TextPart::CLASS;
    let keys = |prop: &str| {
        [
            prop.to_owned(),
            private(class, prop),
            format!("\0*\0{prop}"),
        ]
    };
    for (prop, nullable) in [
        ("charset", true),
        ("subtype", false),
        ("disposition", true),
        ("name", true),
        ("encoding", false),
    ] {
        let keys = keys(prop);
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        match pick(data, &keys) {
            Some(Value::String(_)) => {}
            None if nullable => {}
            _ => return Err(bad_method_call(class)),
        }
    }
    let headers = match pick(data, &["_headers", "\0*\0_headers"]) {
        Some(h) if h.is_truthy() => part_headers(Some(h))?,
        _ => Headers::default(),
    };
    let get = |prop: &str| pick(data, &[prop, &private(class, prop)]);
    let body = body_from(get("body"), class)?;
    let required = |prop: &str| match get(prop) {
        Some(Value::String(s)) => utf8(s.as_bytes()),
        other => Err(property_type_error(class, prop, "string", other)),
    };
    Ok(TextPart::from_raw(
        headers,
        body,
        opt_string_value(get("charset"))?,
        required("subtype")?,
        opt_string_value(get("disposition"))?,
        get("name").and_then(string).map(<[u8]>::to_vec),
        (
            required("encoding")?,
            matches!(pick(data, &["explicitEncoding"]), Some(Value::Bool(true))),
        ),
    ))
}

/// `DataPart::__unserialize()`.
fn data_part_from(data: &PhpArray) -> Result<DataPart> {
    let class = DataPart::CLASS;
    let get = |prop: &str| pick(data, &[prop, &private(class, prop)]);
    let is_string_or = |prop: &str, default: bool| match get(prop) {
        Some(Value::String(_)) => true,
        Some(_) => false,
        None => default,
    };
    if !is_string_or("filename", true)
        || !is_string_or("mediaType", false)
        || !is_string_or("cid", true)
    {
        return Err(bad_method_call(class));
    }
    let mut text = PhpArray::new();
    text.insert(
        "_headers",
        pick(data, &["_headers", "\0*\0_headers"])
            .cloned()
            .unwrap_or_default(),
    );
    match pick(data, &["_parent", "\0*\0_parent"]) {
        Some(Value::Array(parent)) => {
            for (k, v) in parent.iter() {
                text.insert(k.clone(), v.clone());
            }
        }
        _ => {
            return Err(Error::new(
                Class::PhpError,
                "Only arrays and Traversables can be unpacked",
            ));
        }
    }
    let text = text_part_from(&text)?;
    let filename = get("filename").and_then(string).map(<[u8]>::to_vec);
    let media_type = get("mediaType")
        .and_then(string)
        .map(utf8)
        .transpose()?
        .unwrap_or_default();
    let cid = opt_string_value(get("cid"))?;
    Ok(DataPart::from_raw(text, filename, media_type, cid))
}

/// `SMimePart::__unserialize()`.
fn smime_part_from(data: &PhpArray) -> Result<SMimePart> {
    let class = SMimePart::CLASS;
    let all = |prop: &str| {
        [
            prop.to_owned(),
            private(class, prop),
            format!("\0*\0{prop}"),
        ]
    };
    let check = |prop: &str| {
        let keys = all(prop);
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        pick(data, &keys).cloned()
    };
    let body_is_stringable = matches!(check("body"), Some(Value::Object(o)) if o.is_stringable());
    if body_is_stringable
        || !matches!(check("type"), Some(Value::String(_)))
        || !matches!(check("subtype"), Some(Value::String(_)))
    {
        return Err(bad_method_call(class));
    }
    let headers = part_headers(pick(data, &["_headers", "\0*\0_headers"]))?;
    let get = |prop: &str| pick(data, &[prop, &private(class, prop)]);
    let body = match get("body") {
        Some(Value::String(s)) => s.as_bytes().to_vec(),
        // `iterable|string` takes an int as its digits.
        Some(Value::Int(i)) => i.to_string().into_bytes(),
        Some(v @ Value::Object(_)) => {
            return Err(property_type_error(
                class,
                "body",
                "iterable|string",
                Some(v),
            ));
        }
        _ => return Err(not_ported("an S/MIME body that is not a string")),
    };
    let text = |prop: &str| match get(prop) {
        Some(Value::String(s)) => utf8(s.as_bytes()),
        other => Err(property_type_error(class, prop, "string", other)),
    };
    let parameters = match get("parameters") {
        Some(Value::Array(a)) => a
            .iter()
            .map(|(k, v)| {
                let v = match v {
                    Value::Null => None,
                    v => Some(string(v).ok_or_else(|| not_ported("a parameter"))?.to_vec()),
                };
                Ok((utf8(&k.bytes())?, v))
            })
            .collect::<Result<Vec<_>>>()?,
        other => return Err(property_type_error(class, "parameters", "array", other)),
    };
    let mut part = SMimePart::new(body, &text("type")?, &text("subtype")?, parameters);
    *part.get_headers_mut() = headers;
    Ok(part)
}

/// `AbstractPgpPart::__unserialize()`.
fn pgp_part_from(kind: Pgp, data: &PhpArray) -> Result<PgpPart> {
    let mut data = data.clone();
    let body = match data.remove(&Key::from("body")) {
        Some(Value::String(body)) => body.as_bytes().to_vec(),
        _ => return Err(bad_method_call(ABSTRACT_PGP)),
    };
    let headers = abstract_part_headers(kind.class(), data)?;
    Ok(PgpPart::from_raw(kind, headers, body))
}

/// `AbstractPart::__unserialize()`: the headers, then nothing else may be
/// left for a core class.
fn abstract_part_headers(class: &str, mut data: PhpArray) -> Result<Headers> {
    let headers_key = if data.contains_key(&Key::from("headers")) {
        Key::from("headers")
    } else {
        Key::from(private(ABSTRACT_PART, "headers"))
    };
    let headers = part_headers(data.remove(&headers_key).as_ref())?;
    if !data.is_empty() {
        return Err(bad_method_call(class_name(class)));
    }
    Ok(headers)
}

fn form_fields_from(fields: &PhpArray) -> Result<Vec<(FormKey, FormValue)>> {
    fields
        .iter()
        .map(|(k, v)| {
            let key = match k {
                Key::Int(i) => FormKey::Int(*i),
                Key::Str(s) => FormKey::String(s.as_bytes().to_vec()),
            };
            let value = match v {
                Value::String(s) => FormValue::String(s.as_bytes().to_vec()),
                Value::Array(a) => FormValue::Array(form_fields_from(a)?),
                v if is_part(v) => FormValue::Part(Box::new(part_from(v)?)),
                _ => {
                    return Err(not_ported(
                        "a form field that is not a string, a part or an array",
                    ));
                }
            };
            Ok((key, value))
        })
        .collect()
}

/// `AbstractMultipartPart::__unserialize()` and its subclasses'.
fn multipart_from(class: &str, data: &PhpArray) -> Result<MultipartPart> {
    let mut data = data.clone();
    let mut take = |keys: &[String]| {
        keys.iter()
            .map(|k| Key::from_bytes(k.as_bytes()))
            .find(|k| data.contains_key(k))
            .and_then(|k| data.remove(&k))
    };
    let kind = if class.eq_ignore_ascii_case(RELATED) {
        match take(&["mainPart".to_owned(), private(RELATED, "mainPart")]) {
            Some(v) if is_part(&v) => Multipart::Related {
                main: Box::new(part_from(&v)?),
            },
            Some(v) => {
                return Err(property_type_error(
                    RELATED,
                    "mainPart",
                    ABSTRACT_PART,
                    Some(&v),
                ));
            }
            None => {
                return Err(Error::new(
                    Class::PhpError,
                    format!(
                        "Typed property {RELATED}::$mainPart must not be accessed before initialization"
                    ),
                ));
            }
        }
    } else if class.eq_ignore_ascii_case(FORM_DATA) {
        match take(&["fields".to_owned(), private(FORM_DATA, "fields")]) {
            Some(Value::Array(fields)) => Multipart::FormData {
                fields: form_fields_from(&fields)?,
            },
            Some(v) => return Err(property_type_error(FORM_DATA, "fields", "array", Some(&v))),
            None => Multipart::FormData { fields: Vec::new() },
        }
    } else if class.eq_ignore_ascii_case(ALTERNATIVE) {
        Multipart::Alternative
    } else if class.eq_ignore_ascii_case(MIXED) {
        Multipart::Mixed
    } else if class.eq_ignore_ascii_case(PGP_ENCRYPTED) {
        Multipart::PgpEncrypted
    } else if class.eq_ignore_ascii_case(PGP_SIGNED) {
        Multipart::PgpSigned
    } else {
        Multipart::Digest
    };
    let mut boundary = None;
    let mut parts = Vec::new();
    for prefix in [String::new(), format!("\0{ABSTRACT_MULTIPART}\0")] {
        let parts_key = Key::from_bytes(format!("{prefix}parts").as_bytes());
        if !data.contains_key(&parts_key) {
            continue;
        }
        let boundary_key = Key::from_bytes(format!("{prefix}boundary").as_bytes());
        let found_boundary = data.remove(&boundary_key).unwrap_or_default();
        let found_parts = data.remove(&parts_key).unwrap_or_default();
        let Value::Array(found_parts) = found_parts else {
            return Err(bad_method_call(ABSTRACT_MULTIPART));
        };
        boundary = match found_boundary {
            Value::Null => None,
            Value::String(s) => Some(utf8(s.as_bytes())?),
            _ => return Err(bad_method_call(ABSTRACT_MULTIPART)),
        };
        if !found_parts.values().all(is_part) {
            return Err(bad_method_call(ABSTRACT_MULTIPART));
        }
        parts = found_parts.values().map(part_from).collect::<Result<_>>()?;
        break;
    }
    let headers = abstract_part_headers(class, data)?;
    Ok(MultipartPart::from_raw(kind, headers, parts, boundary))
}

/// The canonical spelling of a mime class (class names compare
/// case-insensitively).
fn class_name(class: &str) -> &str {
    MAGIC
        .iter()
        .chain(NATIVE)
        .find(|c| c.eq_ignore_ascii_case(class))
        .copied()
        .unwrap_or(class)
}

fn part_from(value: &Value) -> Result<Part> {
    let state = state(value).ok_or_else(|| not_ported("a part"))?;
    let (class, data) = (class_name(&state.class), &state.data);
    Ok(match class {
        TextPart::CLASS => Part::Text(text_part_from(data)?),
        DataPart::CLASS => Part::Data(data_part_from(data)?),
        SMimePart::CLASS => Part::SMime(smime_part_from(data)?),
        MessagePart::CLASS => {
            let message = pick(data, &["message", &private(MessagePart::CLASS, "message")]);
            let message = match message {
                Some(m) if is_message(m) => message_from(m)?,
                other => {
                    return Err(Error::new(
                        Class::Type,
                        format!(
                            "{}::__construct(): Argument #1 ($message) must be of type {}, {} given",
                            MessagePart::CLASS,
                            RawMessage::CLASS,
                            other.map_or_else(|| "null".to_owned(), Value::value_name)
                        ),
                    ));
                }
            };
            Part::Message(MessagePart::new(message)?)
        }
        ALTERNATIVE | MIXED | DIGEST | RELATED | FORM_DATA | PGP_ENCRYPTED | PGP_SIGNED => {
            Part::Multipart(multipart_from(class, data)?)
        }
        _ => match Pgp::ALL.into_iter().find(|kind| kind.class() == class) {
            Some(kind) => Part::Pgp(pgp_part_from(kind, data)?),
            None => return Err(not_ported("a part of another class")),
        },
    })
}

fn is_message(value: &Value) -> bool {
    state(value).is_some_and(|s| {
        [
            RawMessage::CLASS,
            Message::CLASS,
            Email::CLASS,
            Email::DRAFT_CLASS,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(&s.class))
            || email_subclass(&s.class).is_some()
    })
}

/// `Message::__unserialize()`: `[$this->headers, $this->body] = $data`.
fn base_message_from(data: Option<&Value>) -> Result<Message> {
    let Some(Value::Array(data)) = data else {
        return Err(Error::new(
            Class::Type,
            format!(
                "{}::__unserialize(): Argument #1 ($data) must be of type array, {} given",
                Message::CLASS,
                data.map_or_else(|| "null".to_owned(), Value::value_name)
            ),
        ));
    };
    let headers = data.get(&Key::Int(0));
    let headers = match headers {
        Some(h) if state_of(h, Headers::CLASS).is_some() => headers_from(h)?,
        other => {
            return Err(property_type_error(
                Message::CLASS,
                "headers",
                Headers::CLASS,
                other,
            ));
        }
    };
    let body = match data.get(&Key::Int(1)) {
        None | Some(Value::Null) => None,
        Some(v) if is_part(v) => Some(part_from(v)?),
        other => {
            return Err(property_type_error(
                Message::CLASS,
                "body",
                &format!("?{ABSTRACT_PART}"),
                other,
            ));
        }
    };
    Ok(Message::new(Some(headers), body))
}

fn message_from(value: &Value) -> Result<AnyMessage> {
    let state = state(value).ok_or_else(|| not_ported("a message"))?;
    let (class, data) = (class_name(&state.class), &state.data);
    Ok(match class {
        RawMessage::CLASS => match data.get(&Key::Int(0)) {
            Some(Value::String(s)) => RawMessage::new(s.as_bytes().to_vec()).into(),
            _ => return Err(not_ported("a raw message that is not a string")),
        },
        Message::CLASS => {
            let data = Value::Array(data.clone());
            base_message_from(Some(&data))?.into()
        }
        Email::CLASS | Email::DRAFT_CLASS => email_from(class, data)?.into(),
        class => match email_subclass(class) {
            Some(read) => {
                let (subclass, email_data) = read(data)?;
                email_from(Email::CLASS, &email_data)?
                    .with_subclass(subclass)
                    .into()
            }
            None => return Err(not_ported("a message of another class")),
        },
    })
}

/// `Email::__unserialize()`.
fn email_from(class: &str, data: &PhpArray) -> Result<Email> {
    let charset = |i: i64| data.get(&Key::Int(i));
    for i in [1, 3] {
        if !matches!(charset(i), None | Some(Value::Null | Value::String(_))) {
            return Err(bad_method_call(Email::CLASS));
        }
    }
    let body = |i: i64| -> Result<Option<Body>> {
        match data.get(&Key::Int(i)) {
            None | Some(Value::Null) => Ok(None),
            v => body_from(v, Email::CLASS).map(Some),
        }
    };
    let charset = |i: i64| opt_string_value(charset(i));
    let attachments = match data.get(&Key::Int(4)) {
        Some(Value::Array(a)) => a
            .values()
            .map(|v| match part_from(v)? {
                Part::Data(p) => Ok(p),
                _ => Err(not_ported("an attachment that is not a DataPart")),
            })
            .collect::<Result<Vec<_>>>()?,
        other => {
            return Err(property_type_error(
                Email::CLASS,
                "attachments",
                "array",
                other,
            ));
        }
    };
    let message = base_message_from(data.get(&Key::Int(5)))?;
    Ok(Email::from_raw(
        message,
        class == Email::DRAFT_CLASS,
        (body(0)?, charset(1)?),
        (body(2)?, charset(3)?),
        attachments,
    ))
}

/// `\DateTimeImmutable::__unserialize()`: `date`, `timezone_type`,
/// `timezone`.
fn date_time_immutable(properties: &PhpArray) -> std::result::Result<Object, Thrown> {
    let invalid = || {
        Thrown::new(
            "Error",
            "Invalid serialization data for DateTimeImmutable object",
            0,
        )
    };
    let text = |name: &str| match properties.get(&name.into()) {
        Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    };
    let (Some(date), Some(zone)) = (text("date"), text("timezone")) else {
        return Err(invalid());
    };
    let zone = DateTimeZone::new(&zone).map_err(|_| invalid())?;
    let date = DateTimeImmutable::new(&date, Some(&zone)).map_err(|_| invalid())?;
    Ok(php2rs_compatibility_tools::value::value::new_object(date))
}

fn classes() -> Classes {
    let mut classes = Classes::new();
    let subclasses = email_subclasses();
    for (list_of, magic) in [
        (MAGIC, true),
        (NATIVE, false),
        (subclasses.as_slice(), true),
    ] {
        for class in list_of {
            let name = (*class).to_owned();
            let build: Constructor = Arc::new(move |data| {
                php2rs_compatibility_tools::value::value::new_object(State {
                    class: name.clone(),
                    data,
                    magic,
                })
            });
            classes.allow_with(class, build);
        }
    }
    let date: TryConstructor = Arc::new(|data| date_time_immutable(&data));
    classes.allow_with_try(DATE_TIME_IMMUTABLE, date);
    let objects = OBJECT_CLASSES
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    for (class, read) in objects {
        let read: TryConstructor = Arc::new(read);
        classes.allow_with_try(class, read);
    }
    classes
}

/// `unserialize($data)` with any class allowed: `None` where PHP returns
/// `false`.
fn read(data: &[u8]) -> Result<Option<Value>> {
    read_with(data, |_| {})
}

/// [`read`], with the classes `declare` adds.
fn read_with(data: &[u8], declare: impl FnOnce(&mut Classes)) -> Result<Option<Value>> {
    let mut classes = classes();
    declare(&mut classes);
    let constants = Registry::default();
    Unserializer::new(&classes, &constants)
        .allow_all()
        .unserialize(data)
        .map_err(|t| thrown(&t))
}

/// `unserialize($data)` of a part: `None` where PHP returns `false`.
///
/// # Errors
///
/// What `__unserialize()` throws, or [`Class::Type`] when the value is not
/// a part.
pub fn unserialize_part(data: &[u8]) -> Result<Option<Part>> {
    match read(data)? {
        None => Ok(None),
        Some(v) if is_part(&v) => part_from(&v).map(Some),
        Some(v) => Err(Error::new(
            Class::Type,
            format!("unserialize() gave {}, not a part", v.debug_type()),
        )),
    }
}

/// `unserialize($data)` of a message: `None` where PHP returns `false`.
///
/// # Errors
///
/// What `__unserialize()` throws, or [`Class::Type`] when the value is not
/// a message.
pub fn unserialize_message(data: &[u8]) -> Result<Option<AnyMessage>> {
    unserialize_message_with(data, |_| {})
}

/// [`unserialize_message`], with the classes `declare` adds: the classes a
/// PHP test file declares.
///
/// # Errors
///
/// See [`unserialize_message`].
pub fn unserialize_message_with(
    data: &[u8],
    declare: impl FnOnce(&mut Classes),
) -> Result<Option<AnyMessage>> {
    match read_with(data, declare)? {
        None => Ok(None),
        Some(v) if is_message(&v) => message_from(&v).map(Some),
        Some(v) => Err(Error::new(
            Class::Type,
            format!("unserialize() gave {}, not a message", v.debug_type()),
        )),
    }
}
