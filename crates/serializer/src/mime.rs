//! The messages, parts, headers and addresses of symfony/mime as PHP
//! objects, for `MimeMessageNormalizer`: an object holds what PHP keeps
//! in the private properties of its class, so the property normalizer
//! reads and fills it as it reads and fills PHP's, and its methods run
//! on the Rust Mime component (`symfony-mime`).
//!
//! [`message_to_value`] and the other `*_to_value` functions give the
//! PHP object of a Rust value; [`message_from_value`] and the other
//! `*_from_value` functions give back the Rust value an object holds.
//!
//! Upstream: none

mod classes;
mod convert;

use std::fmt;
use std::sync::{Arc, Weak};

pub use classes::{ABSTRACT_HEADER, ABSTRACT_PART, ADDRESS, GROUP, HEADER_INTERFACE, declare};
pub use convert::{
    DeclaredProperty, EmailSubclassClass, PropertyValues, ReadEmail, address_from_value,
    address_to_value, header_from_value, header_to_value, headers_from_value, headers_to_value,
    message_from_value, message_to_value, part_from_value, part_to_value, register_email_subclass,
};
use convert::{
    address_list_entry_of, address_list_of, address_list_value, array_of, bytes, file_from_value,
    new_object, optional_string_of, string_of, thrown, write_data_part, write_header,
    write_multipart, write_text,
};
use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyStore, engine};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Thrown, Value};
use symfony_mime::address::Address;
use symfony_mime::header::{
    DateHeader, Header, HeaderBody, Headers, IdentificationHeader, MailboxHeader,
    MailboxListHeader, ParameterizedHeader, PathHeader, UnstructuredHeader,
};
use symfony_mime::part::{Body, DataPart, MultipartPart, TextPart};
use symfony_mime::raw_message::RawMessage;
use symfony_mime::{Group, Message};

use crate::php::date_child::DateChild;

/// An object of one of the Mime classes.
pub struct MimeObject {
    info: Arc<ClassInfo>,
    store: PropertyStore,
    me: Weak<Self>,
}

impl fmt::Debug for MimeObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MimeObject")
            .field("class", &self.info.name)
            .field("store", &self.store)
            .finish_non_exhaustive()
    }
}

impl MimeObject {
    /// An object of `info`'s class, its constructor not run.
    pub(crate) fn object(info: Arc<ClassInfo>) -> Object {
        Arc::new_cyclic(|me| Self {
            store: PropertyStore::new(&info),
            info,
            me: me.clone(),
        })
    }

    fn this(&self) -> Value {
        self.me
            .upgrade()
            .map_or(Value::Null, |me| Value::Object(me as Object))
    }

    fn set(&self, name: &str, value: Value) {
        self.store.set(name, value);
    }

    fn get(&self, name: &str) -> Value {
        self.store.get(name).unwrap_or(Value::Null)
    }

    fn is(&self, class: &str) -> bool {
        self.info.name.eq_ignore_ascii_case(class)
    }

    /// `Class::method(): Argument #n ($name)`, for type errors.
    fn argument(&self, method: &str, index: usize, name: &str) -> String {
        let class = self
            .info
            .get_method(method)
            .map_or(self.info.name.as_str(), |m| m.class.as_str());
        format!("{class}::{method}(): Argument #{} (${name})", index + 1)
    }

    fn run(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let arg = |i: usize| arguments.get(i).cloned().unwrap_or(Value::Null);
        if name.eq_ignore_ascii_case("__construct") {
            self.construct(arguments).map(|()| Value::Null)
        } else if self.info.is_a(HEADER_INTERFACE) {
            self.header_method(name, arguments)
        } else if self.is(Headers::CLASS) {
            self.headers_method(name, arguments)
        } else if self.is(ADDRESS) {
            let address = address_from_value(&self.this())?;
            match name.to_ascii_lowercase().as_str() {
                "getaddress" => Ok(bytes(address.get_address())),
                "getname" => Ok(bytes(address.get_name())),
                "tostring" => address
                    .to_string()
                    .map(|s| bytes(&s))
                    .map_err(|e| thrown(&e)),
                _ => Err(undefined(&self.info.name, name)),
            }
        } else if self.is(GROUP) {
            match name.to_ascii_lowercase().as_str() {
                "getname" => Ok(self.get("name")),
                "getaddresses" => Ok(self.get("addresses")),
                _ => Err(undefined(&self.info.name, name)),
            }
        } else if self.is(classes::FILE) {
            self.file_method(name)
        } else if self.info.is_a(ABSTRACT_PART) {
            match name.to_ascii_lowercase().as_str() {
                "getheaders" => Ok(self.get("headers")),
                // `array_merge([$this->mainPart], parent::getParts())`
                "getparts" if self.is(classes::RELATED_PART) => {
                    let parts = array_of(&self.get("parts"), "AbstractMultipartPart::$parts")?;
                    let main = std::iter::once(self.get("mainPart"));
                    Ok(Value::Array(PhpArray::list(
                        main.chain(parts.values().cloned()),
                    )))
                }
                "getparts" => Ok(self.get("parts")),
                "getbody" => Ok(self.get("body")),
                "getdisposition" => Ok(self.get("disposition")),
                "getname" => Ok(self.get("name")),
                "getfilename" => Ok(self.get("filename")),
                "getcontenttype" => {
                    let media = string_of(&self.get("mediaType"), "DataPart::$mediaType")?;
                    let subtype = string_of(&self.get("subtype"), "TextPart::$subtype")?;
                    Ok(bytes(&[media, b"/".to_vec(), subtype].concat()))
                }
                _ => Err(undefined(&self.info.name, name)),
            }
        } else {
            self.message_method(name, &arg(0))
        }
    }

    /// The methods of `File`.
    fn file_method(&self, name: &str) -> Result<Value, Thrown> {
        let file = file_from_value(&self.this())?;
        match name.to_ascii_lowercase().as_str() {
            "getpath" => Ok(bytes(file.get_path())),
            "getcontenttype" => Ok(Value::from(file.get_content_type())),
            // `filesize()` gives false with a warning for a file that is not there, and false is the int 0
            "getsize" => Ok(Value::Int(
                file.get_size()
                    .ok()
                    .and_then(|size| i64::try_from(size).ok())
                    .unwrap_or(0),
            )),
            "getfilename" => {
                let filename = bytes(&file.get_filename());
                self.set("filename", filename.clone());
                Ok(filename)
            }
            _ => Err(undefined(&self.info.name, name)),
        }
    }

    fn message_method(&self, name: &str, _argument: &Value) -> Result<Value, Thrown> {
        match name.to_ascii_lowercase().as_str() {
            "tostring" => message_from_value(&self.this())?
                .to_string()
                .map(|s| bytes(&s))
                .map_err(|e| thrown(&e)),
            "getheaders" => Ok(self.get("headers")),
            "getbody" => Ok(self.get("body")),
            "gettextbody" => Ok(self.get("text")),
            "gettextcharset" => Ok(self.get("textCharset")),
            "gethtmlbody" => Ok(self.get("html")),
            "gethtmlcharset" => Ok(self.get("htmlCharset")),
            "getattachments" => Ok(self.get("attachments")),
            "getsubject" => {
                let headers = headers_from_value(&self.get("headers"))?;
                Ok(match headers.get_header_body("subject") {
                    Some(HeaderBody::Text(subject)) => bytes(&subject),
                    _ => Value::Null,
                })
            }
            _ => Err(undefined(&self.info.name, name)),
        }
    }

    fn construct(&self, arguments: &[Value]) -> Result<(), Thrown> {
        let arg = |i: usize| arguments.get(i).cloned().unwrap_or(Value::Null);
        let string =
            |i: usize, name: &str| string_of(&arg(i), &self.argument("__construct", i, name));
        let e = |e: symfony_mime::Error| thrown(&e);
        let class = self.info.name.clone();
        if class == RawMessage::CLASS {
            self.set("message", arg(0));
        } else if self.info.is_a(Message::CLASS) {
            // `Message::__construct()`, which `Email` and its subclasses inherit
            let headers = match arg(0) {
                Value::Null => Value::Object(new_object(Headers::CLASS)),
                value => {
                    // `clone $headers`
                    headers_to_value(&headers_from_value(&value).map_err(|_| {
                        type_error(
                            &self.argument("__construct", 0, "headers"),
                            &format!("?{}", Headers::CLASS),
                            &value,
                        )
                    })?)?
                }
            };
            self.set("headers", headers);
            let body = arg(1);
            if !matches!(body, Value::Null) && !php_value_is_a(&body, ABSTRACT_PART) {
                return Err(type_error(
                    &self.argument("__construct", 1, "body"),
                    &format!("?{ABSTRACT_PART}"),
                    &body,
                ));
            }
            self.set("body", body);
        } else if class == TextPart::CLASS || class == DataPart::CLASS {
            self.construct_part(&class, arguments)?;
        } else if class == classes::FILE {
            self.set("path", bytes(&string(0, "path")?));
            let filename =
                optional_string_of(&arg(1), &self.argument("__construct", 1, "filename"))?;
            self.set("filename", filename.map_or(Value::Null, |f| bytes(&f)));
        } else if class == classes::RELATED_PART {
            self.construct_related(arguments)?;
        } else if self.info.is_a(classes::ABSTRACT_MULTIPART_PART) {
            // `AbstractPart ...$parts`
            for (i, part) in arguments.iter().enumerate() {
                if !php_value_is_a(part, ABSTRACT_PART) {
                    return Err(type_error(
                        &self.argument("__construct", i, "parts"),
                        ABSTRACT_PART,
                        part,
                    ));
                }
            }
            self.set("headers", Value::Object(new_object(Headers::CLASS)));
            self.set("parts", Value::Array(PhpArray::list(arguments.to_vec())));
        } else if class == Headers::CLASS {
            for header in arguments {
                self.add_header(header.clone())?;
            }
        } else if class == ADDRESS {
            let address = Address::new(
                string(0, "address")?,
                if arguments.len() > 1 {
                    string(1, "name")?
                } else {
                    Vec::new()
                },
            )
            .map_err(e)?;
            self.set("address", bytes(address.get_address()));
            self.set("name", bytes(address.get_name()));
        } else if class == GROUP {
            let addresses = match arguments.get(1) {
                None => Vec::new(),
                Some(addresses) => {
                    array_of(addresses, &self.argument("__construct", 1, "addresses"))?
                        .values()
                        .map(|address| match address {
                            Value::String(s) => {
                                Address::create(String::from_utf8_lossy(s.as_bytes()).as_ref())
                                    .map_err(e)
                            }
                            other => address_from_value(other),
                        })
                        .collect::<Result<Vec<_>, _>>()?
                }
            };
            let group = Group::new(string(0, "name")?, addresses).map_err(e)?;
            self.set("name", bytes(group.get_name()));
            let addresses = group.get_addresses().iter().map(address_to_value);
            self.set("addresses", Value::Array(PhpArray::list(addresses)));
        } else if self.info.is_a(HEADER_INTERFACE) {
            self.construct_header(&class, arguments)?;
        }
        Ok(())
    }

    /// The constructor of `RelatedPart`: a related part without a
    /// `Content-ID` header gets a random one.
    fn construct_related(&self, arguments: &[Value]) -> Result<(), Thrown> {
        for (i, name) in ["mainPart", "part"].into_iter().enumerate() {
            let part = arguments.get(i).cloned().unwrap_or(Value::Null);
            if !php_value_is_a(&part, ABSTRACT_PART) {
                return Err(type_error(
                    &self.argument("__construct", i, name),
                    ABSTRACT_PART,
                    &part,
                ));
            }
        }
        let parts = arguments
            .iter()
            .map(part_from_value)
            .collect::<Result<Vec<_>, _>>()?;
        let mut parts = parts.into_iter();
        let (Some(main), Some(part)) = (parts.next(), parts.next()) else {
            return Ok(());
        };
        let related = MultipartPart::related(main, part, parts).map_err(|e| thrown(&e))?;
        write_multipart(&self.me(), &related)
    }

    /// The constructor of `TextPart` and `DataPart`.
    fn construct_part(&self, class: &str, arguments: &[Value]) -> Result<(), Thrown> {
        let arg = |i: usize| arguments.get(i).cloned().unwrap_or(Value::Null);
        let string =
            |i: usize, name: &str| string_of(&arg(i), &self.argument("__construct", i, name));
        let e = |e: symfony_mime::Error| thrown(&e);
        let body = match arg(0) {
            Value::String(s) => Body::String(s.as_bytes().to_vec()),
            file if php_value_is_a(&file, classes::FILE) => Body::File(file_from_value(&file)?),
            other => {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "The body of \"{}\" must be a string, a resource, or an instance of \"Symfony\\Component\\Mime\\Part\\File\" (got \"{}\").",
                        TextPart::CLASS,
                        other.debug_type()
                    ),
                    0,
                ));
            }
        };
        let text = |i: usize, n: &str| -> Result<Option<String>, Thrown> {
            Ok(
                optional_string_of(&arg(i), &self.argument("__construct", i, n))?
                    .map(|s| String::from_utf8_lossy(&s).into_owned()),
            )
        };
        if class == TextPart::CLASS {
            let charset = if arguments.len() > 1 {
                text(1, "charset")?
            } else {
                Some("utf-8".to_owned())
            };
            let subtype = if arguments.len() > 2 {
                String::from_utf8_lossy(&string(2, "subtype")?).into_owned()
            } else {
                "plain".to_owned()
            };
            let part = TextPart::new(
                body,
                charset.as_deref(),
                &subtype,
                text(3, "encoding")?.as_deref(),
            )
            .map_err(e)?;
            write_text(&self.me(), &part)?;
        } else {
            let filename =
                optional_string_of(&arg(1), &self.argument("__construct", 1, "filename"))?;
            let part = DataPart::new(
                body,
                filename.as_deref(),
                text(2, "contentType")?.as_deref(),
                text(3, "encoding")?.as_deref(),
            )
            .map_err(e)?;
            write_data_part(&self.me(), &part)?;
        }
        Ok(())
    }

    /// The constructor of a header class.
    fn construct_header(&self, class: &str, arguments: &[Value]) -> Result<(), Thrown> {
        let arg = |i: usize| arguments.get(i).cloned().unwrap_or(Value::Null);
        let string =
            |i: usize, name: &str| string_of(&arg(i), &self.argument("__construct", i, name));
        let name = |i: usize| -> Result<String, Thrown> {
            Ok(String::from_utf8_lossy(&string(i, "name")?).into_owned())
        };
        let e = |e: symfony_mime::Error| thrown(&e);
        let header = if class == UnstructuredHeader::CLASS {
            Header::Unstructured(
                UnstructuredHeader::new(&name(0)?, string(1, "value")?).map_err(e)?,
            )
        } else if class == ParameterizedHeader::CLASS {
            let parameters = parameters_of(&arg(2))?;
            Header::Parameterized(
                ParameterizedHeader::new(&name(0)?, string(1, "value")?, parameters).map_err(e)?,
            )
        } else if class == DateHeader::CLASS {
            let date = DateChild::date_of(&arg(1)).ok_or_else(|| {
                type_error(
                    &self.argument("__construct", 1, "date"),
                    "DateTimeInterface",
                    &arg(1),
                )
            })?;
            Header::Date(DateHeader::new(&name(0)?, date).map_err(e)?)
        } else if class == MailboxHeader::CLASS {
            Header::Mailbox(MailboxHeader::new(&name(0)?, address_from_value(&arg(1))?).map_err(e)?)
        } else if class == PathHeader::CLASS {
            Header::Path(PathHeader::new(&name(0)?, address_from_value(&arg(1))?).map_err(e)?)
        } else if class == MailboxListHeader::CLASS {
            let addresses =
                address_list_of(&arg(1), &self.argument("__construct", 1, "addresses"))?;
            Header::MailboxList(MailboxListHeader::new(&name(0)?, addresses).map_err(e)?)
        } else if class == IdentificationHeader::CLASS {
            Header::Identification(
                IdentificationHeader::new(&name(0)?, ids_of(&arg(1))?).map_err(e)?,
            )
        } else {
            return Err(undefined(class, "__construct"));
        };
        write_header(&self.me(), &header)
    }

    fn me(&self) -> Object {
        match self.this() {
            Value::Object(object) => object,
            _ => unreachable!("an object is alive while its method runs"),
        }
    }

    /// `Headers::add($header)`.
    fn add_header(&self, header: Value) -> Result<(), Thrown> {
        let rust = header_from_value(&header)?;
        Headers::check_header_class(&rust).map_err(|e| thrown(&e))?;
        let Value::Object(object) = &header else {
            unreachable!("header_from_value takes objects only")
        };
        let line_length = self.get("lineLength");
        if let Some(store) = object.property_store() {
            store.set("lineLength", line_length);
        }
        let name = rust.get_name().to_ascii_lowercase();
        let mut all = match self.get("headers") {
            Value::Array(all) => all,
            _ => PhpArray::new(),
        };
        let key = Key::from(name.as_str());
        let defined = all
            .get(&key)
            .is_some_and(|c| matches!(c, Value::Array(c) if !c.is_empty()));
        if Headers::is_unique_header(&name) && defined {
            return Err(Thrown::new(
                symfony_mime::Class::Logic.name(),
                format!(
                    "Impossible to set header \"{}\" as it's already defined and must be unique.",
                    rust.get_name()
                ),
                0,
            ));
        }
        match all.get_mut(&key) {
            Some(Value::Array(list)) => {
                let _ = list.push(header);
            }
            _ => all.insert(key, Value::Array(PhpArray::list([header]))),
        }
        self.set("headers", Value::Array(all));
        Ok(())
    }

    fn headers_method(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let arg = |i: usize| arguments.get(i).cloned().unwrap_or(Value::Null);
        let header_name = |i: usize| -> Result<String, Thrown> {
            Ok(
                String::from_utf8_lossy(&string_of(&arg(i), &self.argument(name, i, "name"))?)
                    .to_ascii_lowercase(),
            )
        };
        match name.to_ascii_lowercase().as_str() {
            "add" => {
                self.add_header(arg(0))?;
                Ok(self.this())
            }
            "addtextheader" => {
                let text = string_of(&arg(1), &self.argument(name, 1, "value"))?;
                let header_name =
                    String::from_utf8_lossy(&string_of(&arg(0), &self.argument(name, 0, "name"))?)
                        .into_owned();
                let header = UnstructuredHeader::new(&header_name, text).map_err(|e| thrown(&e))?;
                self.add_header(header_to_value(&Header::Unstructured(header))?)?;
                Ok(self.this())
            }
            "setmaxlinelength" => {
                let Value::Int(line_length) = arg(0) else {
                    return Err(type_error(
                        &self.argument(name, 0, "lineLength"),
                        "int",
                        &arg(0),
                    ));
                };
                self.set("lineLength", Value::Int(line_length));
                if let Value::Array(all) = self.get("headers") {
                    for collection in all.values() {
                        for header in php_values(collection) {
                            if let Some(store) = header.as_object().and_then(|o| o.property_store())
                            {
                                store.set("lineLength", Value::Int(line_length));
                            }
                        }
                    }
                }
                Ok(Value::Null)
            }
            "getmaxlinelength" => Ok(self.get("lineLength")),
            "has" => {
                let key = Key::from(header_name(0)?.as_str());
                Ok(Value::Bool(
                    matches!(self.get("headers"), Value::Array(all) if all.get(&key).is_some()),
                ))
            }
            "get" => {
                let key = Key::from(header_name(0)?.as_str());
                Ok(match self.get("headers") {
                    Value::Array(all) => all
                        .get(&key)
                        .and_then(|c| php_values(c).into_iter().next())
                        .unwrap_or(Value::Null),
                    _ => Value::Null,
                })
            }
            "getnames" => Ok(match self.get("headers") {
                Value::Array(all) => {
                    Value::Array(PhpArray::list(all.keys().map(|k| Value::from(k.clone()))))
                }
                _ => Value::Array(PhpArray::new()),
            }),
            "remove" => {
                let key = Key::from(header_name(0)?.as_str());
                if let Value::Array(mut all) = self.get("headers") {
                    all.remove(&key);
                    self.set("headers", Value::Array(all));
                }
                Ok(Value::Null)
            }
            _ => Err(undefined(&self.info.name, name)),
        }
    }

    /// The methods of one header class.
    fn kind_method(
        &self,
        name: &str,
        arguments: &[Value],
        header: &mut Header,
    ) -> Result<Value, Thrown> {
        let arg = |i: usize| arguments.get(i).cloned().unwrap_or(Value::Null);
        let text = |i: usize, n: &str| -> Result<String, Thrown> {
            Ok(
                String::from_utf8_lossy(&string_of(&arg(i), &self.argument(name, i, n))?)
                    .into_owned(),
            )
        };
        let e = |e: symfony_mime::Error| thrown(&e);
        Ok(match (name.to_ascii_lowercase().as_str(), header) {
            ("getvalue", Header::Unstructured(h)) => bytes(h.get_value()),
            ("getvalue", Header::Parameterized(h)) => bytes(h.get_value()),
            ("setvalue", Header::Unstructured(h)) => {
                h.set_value(string_of(&arg(0), &self.argument(name, 0, "value"))?);
                Value::Null
            }
            ("setvalue", Header::Parameterized(h)) => {
                h.set_value(string_of(&arg(0), &self.argument(name, 0, "value"))?);
                Value::Null
            }
            ("setdatetime", h @ Header::Date(_)) => {
                let date = DateChild::date_of(&arg(0)).ok_or_else(|| {
                    type_error(
                        &self.argument(name, 0, "dateTime"),
                        "DateTimeInterface",
                        &arg(0),
                    )
                })?;
                h.set_body(HeaderBody::Date(date)).map_err(e)?;
                Value::Null
            }
            ("setaddress", Header::Mailbox(h)) => {
                h.set_address(address_from_value(&arg(0))?);
                Value::Null
            }
            ("setaddress", Header::Path(h)) => {
                h.set_address(address_from_value(&arg(0))?);
                Value::Null
            }
            ("setaddresses", Header::MailboxList(h)) => {
                h.set_addresses(address_list_of(
                    &arg(0),
                    &self.argument(name, 0, "addresses"),
                )?);
                Value::Null
            }
            ("addaddresses", Header::MailboxList(h)) => {
                h.add_addresses(address_list_of(
                    &arg(0),
                    &self.argument(name, 0, "addresses"),
                )?);
                Value::Null
            }
            ("addaddress", Header::MailboxList(h)) => {
                h.add_address(address_list_entry_of(&arg(0))?);
                Value::Null
            }
            ("getid", Header::Identification(h)) => h.get_id().map_or(Value::Null, bytes),
            ("setid" | "setids", Header::Identification(h)) => {
                h.set_ids(ids_of(&arg(0))?).map_err(e)?;
                Value::Null
            }
            ("getparameters", Header::Parameterized(h)) => parameters_value(h.get_parameters()),
            ("getparameter", Header::Parameterized(h)) => {
                bytes(&h.get_parameter(&text(0, "parameter")?))
            }
            ("setparameter", Header::Parameterized(h)) => {
                let value = optional_string_of(&arg(1), &self.argument(name, 1, "value"))?;
                h.set_parameter(&text(0, "parameter")?, value.as_deref())
                    .map_err(e)?;
                Value::Null
            }
            ("setparameters", Header::Parameterized(h)) => {
                h.set_parameters(parameters_of(&arg(0))?).map_err(e)?;
                Value::Null
            }
            _ => return Err(undefined(&self.info.name, name)),
        })
    }

    /// A method of a header class: runs on the Rust header the object
    /// holds, then writes its state back.
    fn header_method(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let arg = |i: usize| arguments.get(i).cloned().unwrap_or(Value::Null);
        let text = |i: usize, n: &str| -> Result<String, Thrown> {
            Ok(
                String::from_utf8_lossy(&string_of(&arg(i), &self.argument(name, i, n))?)
                    .into_owned(),
            )
        };
        let e = |e: symfony_mime::Error| thrown(&e);
        let mut header = header_from_value(&self.this())?;
        let result = match (name.to_ascii_lowercase().as_str(), &mut header) {
            ("getname", h) => Value::from(h.get_name()),
            ("getcharset", h) => Value::from(h.get_charset()),
            ("setcharset", h) => {
                h.set_charset(&text(0, "charset")?);
                Value::Null
            }
            ("getlanguage", h) => h.get_language().map_or(Value::Null, Value::from),
            ("setlanguage", h) => {
                h.set_language(&text(0, "lang")?);
                Value::Null
            }
            ("getmaxlinelength", h) => Value::Int(h.get_max_line_length()),
            ("setmaxlinelength", h) => {
                let Value::Int(line_length) = arg(0) else {
                    return Err(type_error(
                        &self.argument(name, 0, "lineLength"),
                        "int",
                        &arg(0),
                    ));
                };
                h.set_max_line_length(line_length);
                Value::Null
            }
            ("tostring", h) => bytes(&h.to_string().map_err(e)?),
            ("getbodyasstring", h) => bytes(&h.get_body_as_string().map_err(e)?),
            ("getbody", h)
            | ("getdatetime", h @ Header::Date(_))
            | ("getaddress", h @ (Header::Mailbox(_) | Header::Path(_)))
            | ("getaddresses", h @ Header::MailboxList(_))
            | ("getids", h @ Header::Identification(_)) => body_value(&h.get_body()),
            ("setbody", h) => {
                let body = body_of(h, &arg(0))?;
                h.set_body(body).map_err(e)?;
                Value::Null
            }
            (_, h) => self.kind_method(name, arguments, h)?,
        };
        write_header(&self.me(), &header)?;
        Ok(result)
    }
}

fn php_values(value: &Value) -> Vec<Value> {
    match value {
        Value::Array(array) => array.values().cloned().collect(),
        _ => Vec::new(),
    }
}

fn php_value_is_a(value: &Value, class: &str) -> bool {
    matches!(value, Value::Object(object) if object.instance_of(class))
}

fn undefined(class: &str, method: &str) -> Thrown {
    Thrown::new(
        "Error",
        format!("Call to undefined method {class}::{method}()"),
        0,
    )
}

fn type_error(argument: &str, expected: &str, given: &Value) -> Thrown {
    Thrown::new(
        "TypeError",
        format!(
            "{argument} must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    )
}

/// A header's body as PHP's `getBody()` gives it.
fn body_value(body: &HeaderBody) -> Value {
    match body {
        HeaderBody::Text(text) => bytes(text),
        HeaderBody::Date(date) => Value::new_object(date.clone()),
        HeaderBody::Address(address) => address_to_value(address),
        HeaderBody::Addresses(addresses) => {
            Value::Array(PhpArray::list(addresses.iter().map(address_to_value)))
        }
        HeaderBody::AddressList(entries) => address_list_value(entries),
        HeaderBody::Ids(ids) => Value::Array(PhpArray::list(ids.iter().map(|id| bytes(id)))),
    }
}

/// The body `setBody($body)` gives a header of the kind of `header`.
fn body_of(header: &Header, value: &Value) -> Result<HeaderBody, Thrown> {
    Ok(match header {
        Header::Unstructured(_) | Header::Parameterized(_) => {
            HeaderBody::Text(string_of(value, "The body")?)
        }
        Header::Date(_) => HeaderBody::Date(
            DateChild::date_of(value)
                .ok_or_else(|| type_error("The body", "DateTimeInterface", value))?,
        ),
        Header::Mailbox(_) | Header::Path(_) => HeaderBody::Address(address_from_value(value)?),
        Header::MailboxList(_) => HeaderBody::AddressList(address_list_of(value, "The body")?),
        Header::Identification(_) => HeaderBody::Ids(ids_of(value)?),
    })
}

/// `string|array $ids`.
fn ids_of(value: &Value) -> Result<Vec<Vec<u8>>, Thrown> {
    match value {
        Value::Array(ids) => ids.values().map(|id| string_of(id, "An id")).collect(),
        other => string_of(other, "The ids").map(|id| vec![id]),
    }
}

/// A header's parameters: name and value.
type Parameters = Vec<(String, Option<Vec<u8>>)>;

fn parameters_of(value: &Value) -> Result<Parameters, Thrown> {
    let mut parameters = Vec::new();
    if let Value::Array(array) = value {
        for (key, value) in array.iter() {
            let key = match key {
                Key::Int(i) => i.to_string(),
                Key::Str(s) => s.to_string_lossy().into_owned(),
            };
            parameters.push((key, optional_string_of(value, "A parameter")?));
        }
    }
    Ok(parameters)
}

fn parameters_value(parameters: &[(String, Option<Vec<u8>>)]) -> Value {
    let mut array = PhpArray::new();
    for (name, value) in parameters {
        array.insert(name.as_str(), value.as_deref().map_or(Value::Null, bytes));
    }
    Value::Array(array)
}

impl PhpObject for MimeObject {
    fn class(&self) -> &str {
        &self.info.name
    }

    fn properties(&self) -> PhpArray {
        engine::public_properties(&self.info, &self.store)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn instance_of(&self, class: &str) -> bool {
        self.info.is_a(class.trim_start_matches('\\'))
    }

    fn methods(&self) -> Vec<String> {
        self.info
            .methods
            .iter()
            .filter(|m| m.is_public())
            .map(|m| m.name.clone())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.info.get_method(name)?;
        Some(self.run(name, arguments))
    }
}
