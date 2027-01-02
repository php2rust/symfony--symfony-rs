//! The values of the Rust Mime component as PHP objects of its classes,
//! and back: a PHP object holds what PHP keeps in its private
//! properties, so the property and object normalizers read and fill it
//! as they read and fill PHP's.
//!
//! Upstream: none

use std::collections::HashMap;
use std::fmt;
use std::sync::{LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpString, Thrown, Value};
use symfony_mime::address::Address;
use symfony_mime::group::{AddressListEntry, Group};
use symfony_mime::header::{
    DateHeader, Header, HeaderBody, Headers, IdentificationHeader, MailboxHeader,
    MailboxListHeader, ParameterizedHeader, PathHeader, UnstructuredHeader,
};
use symfony_mime::part::{Body, DataPart, File, Multipart, MultipartPart, Part, TextPart};
use symfony_mime::raw_message::{RawBody, RawMessage};
use symfony_mime::{AnyMessage, Email, Message};

use super::MimeObject;
use super::classes::{self, ADDRESS, GROUP, RFC2231_ENCODER};
use crate::php::date_child::DateChild;

/// A Mime error as the PHP exception.
pub(super) fn thrown(error: &symfony_mime::Error) -> Thrown {
    Thrown::new(error.class_name(), error.message(), 0)
}

/// A value the PHP view does not hold (a stream or a file body, a
/// generator, a part class that is not here).
fn not_shown(what: &str) -> Thrown {
    Thrown::new(
        "LogicException",
        format!("{what} has no PHP object here."),
        0,
    )
}

/// A new object of `class` (one of the classes here), its constructor
/// not run.
pub(super) fn new_object(class: &str) -> Object {
    classes::declare();
    let info = classes::info(class).unwrap_or_else(|| {
        classes::info(classes::RFC2231_ENCODER).unwrap_or_else(|| unreachable!("declared"))
    });
    MimeObject::object(info)
}

pub(super) fn bytes(value: &[u8]) -> Value {
    Value::String(PhpString::from(value))
}

fn optional_str(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

fn optional_bytes(value: Option<&[u8]>) -> Value {
    value.map_or(Value::Null, bytes)
}

fn set(object: &Object, name: &str, value: Value) {
    if let Some(store) = object.property_store() {
        store.set(name, value);
    }
}

/// `$object->name` (private): null when unset.
pub(super) fn get(object: &Object, name: &str) -> Value {
    object
        .property_store()
        .and_then(|store| store.get(name))
        .unwrap_or(Value::Null)
}

/// The object of a value, when it is an object of `class` here.
fn object_of<'a>(value: &'a Value, class: &str, what: &str) -> Result<&'a Object, Thrown> {
    match value {
        Value::Object(object)
            if object.downcast_ref::<MimeObject>().is_some() && object.instance_of(class) =>
        {
            Ok(object)
        }
        other => Err(Thrown::new(
            "TypeError",
            format!(
                "{what} must be of type {class}, {} given",
                other.debug_type()
            ),
            0,
        )),
    }
}

/// A string property or argument.
pub(super) fn string_of(value: &Value, what: &str) -> Result<Vec<u8>, Thrown> {
    match value {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) => {
            php2rs_compatibility_tools::value::ops::to_string(value).map(|s| s.as_bytes().to_vec())
        }
        other => Err(Thrown::new(
            "TypeError",
            format!(
                "{what} must be of type string, {} given",
                other.debug_type()
            ),
            0,
        )),
    }
}

fn utf8(value: &[u8]) -> String {
    String::from_utf8_lossy(value).into_owned()
}

/// A `?string` property or argument.
pub(super) fn optional_string_of(value: &Value, what: &str) -> Result<Option<Vec<u8>>, Thrown> {
    match value {
        Value::Null => Ok(None),
        other => string_of(other, what).map(Some),
    }
}

/// The values of an array property or argument.
pub(super) fn array_of(value: &Value, what: &str) -> Result<PhpArray, Thrown> {
    match value {
        Value::Array(array) => Ok(array.clone()),
        other => Err(Thrown::new(
            "TypeError",
            format!("{what} must be of type array, {} given", other.debug_type()),
            0,
        )),
    }
}

// ---- Address ---------------------------------------------------------

/// `new Address(...)` as a PHP object.
pub fn address_to_value(address: &Address) -> Value {
    let object = new_object(ADDRESS);
    set(&object, "address", bytes(address.get_address()));
    set(&object, "name", bytes(address.get_name()));
    Value::Object(object)
}

/// The address a PHP `Address` object holds.
///
/// # Errors
///
/// PHP's `TypeError` for another value, and the address checks.
pub fn address_from_value(value: &Value) -> Result<Address, Thrown> {
    let object = object_of(value, ADDRESS, "The address")?;
    let address = string_of(&get(object, "address"), "Address::$address")?;
    let name = string_of(&get(object, "name"), "Address::$name")?;
    Address::new(address, name).map_err(|e| thrown(&e))
}

/// `new Group(...)` as a PHP object.
fn group_to_value(group: &Group) -> Value {
    let object = new_object(GROUP);
    set(&object, "name", bytes(group.get_name()));
    let addresses = group.get_addresses().iter().map(address_to_value);
    set(
        &object,
        "addresses",
        Value::Array(PhpArray::list(addresses)),
    );
    Value::Object(object)
}

/// The group a PHP `Group` object holds.
fn group_from_value(value: &Value) -> Result<Group, Thrown> {
    let object = object_of(value, GROUP, "The group")?;
    let name = string_of(&get(object, "name"), "Group::$name")?;
    let addresses = array_of(&get(object, "addresses"), "Group::$addresses")?
        .values()
        .map(address_from_value)
        .collect::<Result<Vec<_>, _>>()?;
    Group::new(name, addresses).map_err(|e| thrown(&e))
}

/// An address-list as PHP `Address` and `Group` objects.
pub(super) fn address_list_value(entries: &[AddressListEntry]) -> Value {
    Value::Array(PhpArray::list(entries.iter().map(|entry| match entry {
        AddressListEntry::Address(address) => address_to_value(address),
        AddressListEntry::Group(group) => group_to_value(group),
    })))
}

/// An `Address` or a `Group` object.
pub(super) fn address_list_entry_of(value: &Value) -> Result<AddressListEntry, Thrown> {
    if matches!(value, Value::Object(object) if object.instance_of(GROUP)) {
        group_from_value(value).map(AddressListEntry::Group)
    } else {
        address_from_value(value).map(AddressListEntry::Address)
    }
}

/// An array of `Address` and `Group` objects.
pub(super) fn address_list_of(value: &Value, what: &str) -> Result<Vec<AddressListEntry>, Thrown> {
    array_of(value, what)?
        .values()
        .map(address_list_entry_of)
        .collect()
}

// ---- Headers ----------------------------------------------------------

/// Writes the state of `header` into the properties of `object`.
pub(super) fn write_header(object: &Object, header: &Header) -> Result<(), Thrown> {
    set(object, "name", Value::from(header.get_name()));
    set(
        object,
        "lineLength",
        Value::Int(header.get_max_line_length()),
    );
    set(object, "lang", optional_str(header.get_language()));
    set(object, "charset", Value::from(header.get_charset()));
    match header {
        Header::Unstructured(h) => set(object, "value", bytes(h.get_value())),
        Header::Parameterized(h) => {
            set(object, "value", bytes(h.get_value()));
            let mut parameters = PhpArray::new();
            for (name, value) in h.get_parameters() {
                parameters.insert(name.as_str(), optional_bytes(value.as_deref()));
            }
            set(object, "parameters", Value::Array(parameters));
            let encoder = if h.get_name().eq_ignore_ascii_case("content-type") {
                Value::Null
            } else {
                Value::Object(new_object(RFC2231_ENCODER))
            };
            set(object, "encoder", encoder);
        }
        Header::Date(h) => {
            if let HeaderBody::Date(date) = h.get_body() {
                set(object, "dateTime", Value::new_object(date));
            }
        }
        Header::Mailbox(h) => set(object, "address", address_to_value(h.get_address())),
        Header::Path(h) => set(object, "address", address_to_value(h.get_address())),
        Header::MailboxList(h) => set(
            object,
            "addresses",
            address_list_value(h.get_address_list()),
        ),
        Header::Identification(h) => {
            let ids = h.get_ids();
            let as_addresses = ids
                .iter()
                .map(|id| {
                    Address::new(id, "")
                        .map(|a| address_to_value(&a))
                        .map_err(|e| thrown(&e))
                })
                .collect::<Result<Vec<_>, _>>()?;
            set(
                object,
                "ids",
                Value::Array(PhpArray::list(ids.iter().map(|id| bytes(id)))),
            );
            set(
                object,
                "idsAsAddresses",
                Value::Array(PhpArray::list(as_addresses)),
            );
        }
    }
    Ok(())
}

/// A header as a PHP object of its class.
///
/// # Errors
///
/// The address checks of an `IdentificationHeader`'s ids.
pub fn header_to_value(header: &Header) -> Result<Value, Thrown> {
    let object = new_object(header.class());
    write_header(&object, header)?;
    Ok(Value::Object(object))
}

/// The header a PHP header object holds.
///
/// # Errors
///
/// PHP's `TypeError` for another value or a property of the wrong type,
/// and the header checks.
pub fn header_from_value(value: &Value) -> Result<Header, Thrown> {
    let object = object_of(value, classes::HEADER_INTERFACE, "The header")?;
    let class = object.class().to_owned();
    let name = utf8(&string_of(&get(object, "name"), "AbstractHeader::$name")?);
    let e = |e: symfony_mime::Error| thrown(&e);
    let mut header = if class == UnstructuredHeader::CLASS {
        let value = string_of(&get(object, "value"), "UnstructuredHeader::$value")?;
        Header::Unstructured(UnstructuredHeader::new(&name, value).map_err(e)?)
    } else if class == ParameterizedHeader::CLASS {
        let value = string_of(&get(object, "value"), "UnstructuredHeader::$value")?;
        let parameters = super::parameters_of(&get(object, "parameters"))?;
        Header::Parameterized(ParameterizedHeader::new(&name, value, parameters).map_err(e)?)
    } else if class == DateHeader::CLASS {
        let date = DateChild::date_of(&get(object, "dateTime")).ok_or_else(|| {
            Thrown::new(
                "TypeError",
                "DateHeader::$dateTime must be of type DateTimeImmutable",
                0,
            )
        })?;
        Header::Date(DateHeader::new(&name, date).map_err(e)?)
    } else if class == MailboxHeader::CLASS {
        let address = address_from_value(&get(object, "address"))?;
        Header::Mailbox(MailboxHeader::new(&name, address).map_err(e)?)
    } else if class == PathHeader::CLASS {
        let address = address_from_value(&get(object, "address"))?;
        Header::Path(PathHeader::new(&name, address).map_err(e)?)
    } else if class == MailboxListHeader::CLASS {
        let addresses =
            address_list_of(&get(object, "addresses"), "MailboxListHeader::$addresses")?;
        Header::MailboxList(MailboxListHeader::new(&name, addresses).map_err(e)?)
    } else if class == IdentificationHeader::CLASS {
        let ids = array_of(&get(object, "ids"), "IdentificationHeader::$ids")?
            .values()
            .map(|id| string_of(id, "An id"))
            .collect::<Result<Vec<_>, _>>()?;
        Header::Identification(IdentificationHeader::new(&name, ids).map_err(e)?)
    } else {
        return Err(not_shown(&format!("A header of class {class}")));
    };
    header.set_charset(&utf8(&string_of(
        &get(object, "charset"),
        "AbstractHeader::$charset",
    )?));
    if let Some(lang) = optional_string_of(&get(object, "lang"), "AbstractHeader::$lang")? {
        header.set_language(&utf8(&lang));
    }
    if let Value::Int(line_length) = get(object, "lineLength") {
        header.set_max_line_length(line_length);
    }
    Ok(header)
}

/// The headers as a PHP `Headers` object.
///
/// # Errors
///
/// What [`header_to_value`] gives.
pub fn headers_to_value(headers: &Headers) -> Result<Value, Thrown> {
    let object = new_object(Headers::CLASS);
    let mut all = PhpArray::new();
    for (name, header) in headers.all() {
        let header = header_to_value(header)?;
        let key = Key::from(name);
        match all.get_mut(&key) {
            Some(Value::Array(list)) => {
                let _ = list.push(header);
            }
            _ => all.insert(key, Value::Array(PhpArray::list([header]))),
        }
    }
    set(&object, "headers", Value::Array(all));
    set(
        &object,
        "lineLength",
        Value::Int(headers.get_max_line_length()),
    );
    Ok(Value::Object(object))
}

/// The headers a PHP `Headers` object holds.
///
/// # Errors
///
/// PHP's `TypeError` for another value, and the header checks.
pub fn headers_from_value(value: &Value) -> Result<Headers, Thrown> {
    let object = object_of(value, Headers::CLASS, "The headers")?;
    let mut list = Vec::new();
    for (_, collection) in array_of(&get(object, "headers"), "Headers::$headers")?.iter() {
        for header in array_of(collection, "A header collection")?.values() {
            list.push(header_from_value(header)?);
        }
    }
    let mut headers = Headers::new(list).map_err(|e| thrown(&e))?;
    if let Value::Int(line_length) = get(object, "lineLength") {
        headers.set_max_line_length(line_length);
    }
    Ok(headers)
}

// ---- Parts ------------------------------------------------------------

fn body_value(body: &Body) -> Result<Value, Thrown> {
    match body {
        Body::String(s) => Ok(bytes(s)),
        Body::Stream(_) => Err(not_shown("A part body that is a stream")),
        Body::File(file) => {
            let object = new_object(classes::FILE);
            set(&object, "path", bytes(file.get_path()));
            set(
                &object,
                "filename",
                optional_bytes(file.get_stored_filename()),
            );
            Ok(Value::Object(object))
        }
    }
}

/// The file a PHP `File` object holds.
pub(super) fn file_from_value(value: &Value) -> Result<File, Thrown> {
    let object = object_of(value, classes::FILE, "The file")?;
    let path = string_of(&get(object, "path"), "File::$path")?;
    let filename = optional_string_of(&get(object, "filename"), "File::$filename")?;
    Ok(File::new(path, filename.as_deref()))
}

/// `TextPart::$body`: a string or a `File`.
fn body_of(object: &Object) -> Result<Body, Thrown> {
    match get(object, "body") {
        file @ Value::Object(_) => file_from_value(&file).map(Body::File),
        other => string_of(&other, "TextPart::$body").map(Body::String),
    }
}

fn write_text_part(object: &Object, part: &TextPart) -> Result<(), Thrown> {
    set(object, "headers", headers_to_value(part.get_headers())?);
    set(object, "body", body_value(part.body())?);
    set(object, "charset", optional_str(part.get_charset()));
    set(object, "subtype", Value::from(part.get_media_subtype()));
    set(object, "disposition", optional_str(part.get_disposition()));
    set(object, "name", optional_bytes(part.get_name()));
    set(
        object,
        "encoding",
        optional_str(part.get_explicit_encoding()),
    );
    Ok(())
}

/// Writes the state of `part` into the properties of `object`.
pub(super) fn write_data_part(object: &Object, part: &DataPart) -> Result<(), Thrown> {
    write_text_part(object, part.as_text_part())?;
    set(object, "filename", optional_bytes(part.get_filename()));
    set(object, "mediaType", Value::from(part.get_media_type()));
    let cid = if part.has_content_id() {
        Value::from(part.get_content_id().map_err(|e| thrown(&e))?)
    } else {
        Value::Null
    };
    set(object, "cid", cid);
    Ok(())
}

/// Writes the state of `part` into the properties of `object`.
pub(super) fn write_text(object: &Object, part: &TextPart) -> Result<(), Thrown> {
    write_text_part(object, part)
}

/// Writes the state of `part` into the properties of `object`.
pub(super) fn write_multipart(object: &Object, part: &MultipartPart) -> Result<(), Thrown> {
    set(object, "headers", headers_to_value(part.get_headers())?);
    set(object, "boundary", optional_str(part.stored_boundary()));
    let parts = part.get_parts().map_err(|e| thrown(&e))?;
    let mut parts = parts.iter();
    // `RelatedPart::getParts()` starts with the main part, `$parts` does not hold it
    if let Multipart::Related { main } = part.kind() {
        set(object, "mainPart", part_to_value(main)?);
        parts.next();
    }
    let parts = parts.map(part_to_value).collect::<Result<Vec<_>, _>>()?;
    set(object, "parts", Value::Array(PhpArray::list(parts)));
    Ok(())
}

/// A part as a PHP object of its class: a `TextPart`, a `DataPart`, an
/// `AlternativePart`, a `MixedPart` or a `RelatedPart`.
///
/// # Errors
///
/// A part of another class, or a body that is a stream.
pub fn part_to_value(part: &Part) -> Result<Value, Thrown> {
    let object = new_object(part.class());
    match part {
        Part::Text(p) => write_text_part(&object, p)?,
        Part::Data(p) => write_data_part(&object, p)?,
        Part::Multipart(p)
            if matches!(
                p.kind(),
                Multipart::Alternative | Multipart::Mixed | Multipart::Related { .. }
            ) =>
        {
            write_multipart(&object, p)?;
        }
        other => return Err(not_shown(&format!("A part of class {}", other.class()))),
    }
    Ok(Value::Object(object))
}

fn text_part_of(object: &Object) -> Result<TextPart, Thrown> {
    let body = body_of(object)?;
    let charset =
        optional_string_of(&get(object, "charset"), "TextPart::$charset")?.map(|s| utf8(&s));
    let subtype = utf8(&string_of(&get(object, "subtype"), "TextPart::$subtype")?);
    let encoding =
        optional_string_of(&get(object, "encoding"), "TextPart::$encoding")?.map(|s| utf8(&s));
    let mut part = TextPart::new(body, charset.as_deref(), &subtype, encoding.as_deref())
        .map_err(|e| thrown(&e))?;
    fill_text_part(object, &mut part)?;
    Ok(part)
}

fn fill_text_part(object: &Object, part: &mut TextPart) -> Result<(), Thrown> {
    if let Some(disposition) =
        optional_string_of(&get(object, "disposition"), "TextPart::$disposition")?
    {
        part.set_disposition(&utf8(&disposition));
    }
    if let Some(name) = optional_string_of(&get(object, "name"), "TextPart::$name")? {
        part.set_name(name);
    }
    *part.get_headers_mut() = headers_from_value(&get(object, "headers"))?;
    Ok(())
}

fn data_part_of(object: &Object) -> Result<DataPart, Thrown> {
    let body = body_of(object)?;
    let media_type = utf8(&string_of(
        &get(object, "mediaType"),
        "DataPart::$mediaType",
    )?);
    let subtype = utf8(&string_of(&get(object, "subtype"), "TextPart::$subtype")?);
    let encoding =
        optional_string_of(&get(object, "encoding"), "TextPart::$encoding")?.map(|s| utf8(&s));
    let filename = optional_string_of(&get(object, "filename"), "DataPart::$filename")?;
    let mut part = DataPart::new(
        body,
        filename.as_deref(),
        Some(&format!("{media_type}/{subtype}")),
        encoding.as_deref(),
    )
    .map_err(|e| thrown(&e))?;
    // the name and disposition are the ones the object holds now
    let text = part.as_text_part_mut();
    fill_text_part(object, text)?;
    if let Some(cid) = optional_string_of(&get(object, "cid"), "DataPart::$cid")? {
        part.set_content_id(&utf8(&cid)).map_err(|e| thrown(&e))?;
    }
    Ok(part)
}

/// The part a PHP part object holds.
///
/// # Errors
///
/// PHP's `TypeError` for another value or a property of the wrong type,
/// a part class that is not here, and the part checks.
pub fn part_from_value(value: &Value) -> Result<Part, Thrown> {
    let object = object_of(value, classes::ABSTRACT_PART, "The part")?;
    let class = object.class().to_owned();
    if class == DataPart::CLASS {
        data_part_of(object).map(Part::Data)
    } else if class == TextPart::CLASS {
        text_part_of(object).map(Part::Text)
    } else if [
        classes::ALTERNATIVE_PART,
        classes::MIXED_PART,
        classes::RELATED_PART,
    ]
    .contains(&class.as_str())
    {
        multipart_of(object, &class).map(Part::Multipart)
    } else {
        Err(not_shown(&format!("A part of class {class}")))
    }
}

fn multipart_of(object: &Object, class: &str) -> Result<MultipartPart, Thrown> {
    let parts = array_of(&get(object, "parts"), "AbstractMultipartPart::$parts")?
        .values()
        .map(part_from_value)
        .collect::<Result<Vec<_>, _>>()?;
    let mut part = if class == classes::MIXED_PART {
        MultipartPart::mixed(parts)
    } else if class == classes::RELATED_PART {
        let main = part_from_value(&get(object, "mainPart"))?;
        let mut parts = parts.into_iter();
        let Some(first) = parts.next() else {
            return Err(not_shown("A RelatedPart without a related part"));
        };
        MultipartPart::related(main, first, parts).map_err(|e| thrown(&e))?
    } else {
        MultipartPart::alternative(parts)
    };
    if let Some(boundary) =
        optional_string_of(&get(object, "boundary"), "AbstractMultipartPart::$boundary")?
    {
        part.set_boundary(&utf8(&boundary));
    }
    *part.get_headers_mut() = headers_from_value(&get(object, "headers"))?;
    Ok(part)
}

fn optional_part_value(part: Option<&Part>) -> Result<Value, Thrown> {
    part.map_or(Ok(Value::Null), part_to_value)
}

fn optional_part_of(value: &Value) -> Result<Option<Part>, Thrown> {
    match value {
        Value::Null => Ok(None),
        other => part_from_value(other).map(Some),
    }
}

// ---- Messages ---------------------------------------------------------

fn write_message(object: &Object, message: &Message) -> Result<(), Thrown> {
    set(object, "headers", headers_to_value(message.get_headers())?);
    set(object, "body", optional_part_value(message.get_body())?);
    Ok(())
}

fn optional_body_value(body: Option<&Body>) -> Result<Value, Thrown> {
    body.map_or(Ok(Value::Null), body_value)
}

/// A message as a PHP object of its class: a `RawMessage` (a string or
/// an array of strings), a `Message` or an `Email`.
///
/// # Errors
///
/// What the PHP objects here do not hold: a `DraftEmail`, a message
/// read from a stream or a generator, a part that is not a `TextPart` or
/// a `DataPart`.
pub fn message_to_value(message: &AnyMessage) -> Result<Value, Thrown> {
    match message {
        AnyMessage::Raw(raw) => raw_to_value(raw),
        AnyMessage::Message(message) => {
            let object = new_object(Message::CLASS);
            write_message(&object, message)?;
            Ok(Value::Object(object))
        }
        AnyMessage::Email(email) => {
            if email.is_draft() {
                return Err(not_shown("A DraftEmail"));
            }
            let subclass = email_subclass(email.class())?;
            let object = new_object(email.class());
            write_message(&object, email.as_message())?;
            set(&object, "text", optional_body_value(email.get_text_body())?);
            set(
                &object,
                "textCharset",
                optional_str(email.get_text_charset()),
            );
            set(&object, "html", optional_body_value(email.get_html_body())?);
            set(
                &object,
                "htmlCharset",
                optional_str(email.get_html_charset()),
            );
            let mut attachments = PhpArray::new();
            for attachment in email.get_attachments() {
                let part = new_object(DataPart::CLASS);
                write_data_part(&part, &attachment)?;
                let _ = attachments.push(Value::Object(part));
            }
            set(&object, "attachments", Value::Array(attachments));
            set(
                &object,
                "cachedBody",
                optional_part_value(email.get_cached_body().as_ref())?,
            );
            if let Some(subclass) = subclass {
                for (name, value) in (subclass.write)(email)? {
                    set(&object, name, value);
                }
            }
            Ok(Value::Object(object))
        }
    }
}

fn raw_to_value(raw: &RawMessage) -> Result<Value, Thrown> {
    let message = raw.with_message(|message| match message {
        RawBody::String(s) => Ok(bytes(s)),
        RawBody::Chunks(chunks) => Ok(Value::Array(PhpArray::list(
            chunks.iter().map(|c| bytes(c)),
        ))),
        RawBody::Generator(_) | RawBody::Stream(_) => {
            Err(not_shown("A raw message read from a generator or a stream"))
        }
    })?;
    let object = new_object(RawMessage::CLASS);
    set(&object, "message", message);
    if raw.is_generator_closed() {
        set(&object, "isGeneratorClosed", Value::Bool(true));
    }
    Ok(Value::Object(object))
}

fn optional_text_of(value: &Value, what: &str) -> Result<Option<Body>, Thrown> {
    optional_string_of(value, what).map(|b| b.map(Body::String))
}

/// The message a PHP `RawMessage`, `Message` or `Email` object holds (an
/// `Email`'s generated body is not kept: the Rust message makes it
/// again).
///
/// # Errors
///
/// PHP's `TypeError` for another value or a property of the wrong type,
/// what the PHP objects here do not hold, and the checks of the parts.
pub fn message_from_value(value: &Value) -> Result<AnyMessage, Thrown> {
    let object = object_of(value, RawMessage::CLASS, "The message")?;
    let class = object.class().to_owned();
    if class == RawMessage::CLASS {
        return match get(object, "message") {
            Value::String(s) => Ok(AnyMessage::Raw(RawMessage::new(s.as_bytes().to_vec()))),
            Value::Array(chunks) => {
                let chunks = chunks
                    .values()
                    .map(|c| string_of(c, "A message chunk"))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(AnyMessage::Raw(RawMessage::from_chunks(chunks)))
            }
            other => Err(not_shown(&format!(
                "A raw message holding {}",
                other.debug_type()
            ))),
        };
    }
    let headers = headers_from_value(&get(object, "headers"))?;
    let body = optional_part_of(&get(object, "body"))?;
    if class == Message::CLASS {
        return Ok(AnyMessage::Message(Box::new(Message::new(
            Some(headers),
            body,
        ))));
    }
    let subclass = email_subclass(&class)?;
    let mut email = Email::new(Some(headers), body);
    let e = |e: symfony_mime::Error| thrown(&e);
    let text = optional_text_of(&get(object, "text"), "Email::$text")?;
    if let Some(charset) = optional_string_of(&get(object, "textCharset"), "Email::$textCharset")? {
        email.text(text, &utf8(&charset)).map_err(e)?;
    }
    let html = optional_text_of(&get(object, "html"), "Email::$html")?;
    if let Some(charset) = optional_string_of(&get(object, "htmlCharset"), "Email::$htmlCharset")? {
        email.html(html, &utf8(&charset)).map_err(e)?;
    }
    for attachment in array_of(&get(object, "attachments"), "Email::$attachments")?.values() {
        let part = object_of(attachment, DataPart::CLASS, "An attachment")?;
        email.add_part(data_part_of(part)?);
    }
    if let Some(subclass) = subclass {
        email = (subclass.read)(email, &|name| get(object, name))?;
    }
    Ok(AnyMessage::Email(Box::new(email)))
}

/// A private property a class declares: name, type (`None` for none)
/// and default.
pub type DeclaredProperty = (&'static str, Option<&'static str>, Value);

/// The property values of an e-mail: name and value.
pub type PropertyValues = Vec<(&'static str, Value)>;

/// Reads an e-mail's state: the e-mail and the object's property
/// values by name.
pub type ReadEmail = fn(Email, &dyn Fn(&str) -> Value) -> Result<Email, Thrown>;

/// How the serializer reads and writes the state of a subclass of
/// `Email` that another crate ports (twig-bridge's `TemplatedEmail`): the
/// private properties the class declares, and their values.
#[derive(Clone, Copy)]
pub struct EmailSubclassClass {
    /// The PHP class.
    pub class: &'static str,
    /// The private properties the class declares, in order: name, type
    /// (`None` for none) and default.
    pub properties: fn() -> Vec<DeclaredProperty>,
    /// The values of those properties for an e-mail of the class.
    pub write: fn(&Email) -> Result<PropertyValues, Thrown>,
    /// The e-mail of the class: `email` (what `Email` holds) with the
    /// state read from the object's properties (`property(name)`).
    pub read: ReadEmail,
}

impl fmt::Debug for EmailSubclassClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EmailSubclassClass")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

/// The registered subclasses of `Email`, by lower-case name.
static EMAIL_SUBCLASSES: LazyLock<RwLock<HashMap<String, EmailSubclassClass>>> =
    LazyLock::new(RwLock::default);

/// Declares a subclass of `Email` (its class, its properties and its
/// objects), so that `MimeMessageNormalizer` normalizes and denormalizes
/// its e-mails.
pub fn register_email_subclass(class: EmailSubclassClass) {
    classes::declare_email_subclass(class.class, &(class.properties)());
    EMAIL_SUBCLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(class.class.to_ascii_lowercase(), class);
}

/// The registered subclass `class` (`None` for `Email`).
fn email_subclass(class: &str) -> Result<Option<EmailSubclassClass>, Thrown> {
    if class == Email::CLASS {
        return Ok(None);
    }
    EMAIL_SUBCLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&class.to_ascii_lowercase())
        .copied()
        .map(Some)
        .ok_or_else(|| not_shown(&format!("A message of class {class}")))
}
