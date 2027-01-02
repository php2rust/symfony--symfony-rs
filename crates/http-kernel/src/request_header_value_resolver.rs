//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\RequestHeaderValueResolver.php
//! and Attribute/MapRequestHeader.php: a controller argument from a
//! request header, as a string, a list (the parsed `Accept*` headers) or
//! an `AcceptHeader`.
//!
//! An `AcceptHeader` argument is an [`AcceptHeaderObject`], a PHP object
//! holding http-foundation's `AcceptHeader`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/RequestHeaderValueResolver.php Attribute/MapRequestHeader.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::accept_header::AcceptHeader;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::argument_resolver::{VALUE_RESOLVER_CLASS, ValueResolverInterface};
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};
use crate::query_parameter_value_resolver::missing_value;
use crate::value_resolver::near_miss;

/// `Symfony\Component\HttpFoundation\AcceptHeader`.
pub const ACCEPT_HEADER_CLASS: &str = "Symfony\\Component\\HttpFoundation\\AcceptHeader";

/// `#[MapRequestHeader($name, $resolver, $validationFailedStatusCode)]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapRequestHeader {
    /// The name of the header; `None` takes the argument's name.
    pub name: Option<PhpString>,
    /// The class name of the resolver to use.
    pub resolver: String,
    /// The HTTP code to return if the validation fails.
    pub validation_failed_status_code: i64,
}

impl MapRequestHeader {
    /// `Symfony\Component\HttpKernel\Attribute\MapRequestHeader`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\MapRequestHeader";

    /// `new MapRequestHeader($name)` with the default resolver and a 400.
    pub fn new(name: Option<&str>) -> Self {
        Self {
            name: name.map(PhpString::from),
            resolver: RequestHeaderValueResolver::CLASS.to_owned(),
            validation_failed_status_code: 400,
        }
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for MapRequestHeader {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("resolver", Value::string(self.resolver.as_str()));
        properties.insert("disabled", Value::Bool(false));
        properties.insert("name", self.name.clone().map_or(Value::Null, Value::String));
        properties.insert(
            "validationFailedStatusCode",
            Value::Int(self.validation_failed_status_code),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(Self::CLASS) || class.eq_ignore_ascii_case(VALUE_RESOLVER_CLASS)
    }
}

/// An `AcceptHeader` object.
#[derive(Debug, Clone, PartialEq)]
pub struct AcceptHeaderObject(pub AcceptHeader);

impl AcceptHeaderObject {
    /// The header a value holds, if it is one.
    pub fn of(value: &Value) -> Option<&AcceptHeader> {
        match value {
            Value::Object(o) => o.downcast_ref::<Self>().map(|h| &h.0),
            _ => None,
        }
    }
}

impl php2rs_compatibility_tools::value::PhpObject for AcceptHeaderObject {
    fn class(&self) -> &str {
        ACCEPT_HEADER_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `RequestHeaderValueResolver`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RequestHeaderValueResolver;

impl RequestHeaderValueResolver {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\RequestHeaderValueResolver";
}

/// `strtolower(preg_replace('/[a-z]\K[A-Z]/', '-$0', $name))`.
fn kebab(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut previous_lower = false;
    for c in name.chars() {
        if previous_lower && c.is_ascii_uppercase() {
            out.push('-');
        }
        previous_lower = c.is_ascii_lowercase();
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn strings(values: impl IntoIterator<Item = PhpString>) -> Value {
    Value::Array(PhpArray::list(values.into_iter().map(Value::String)))
}

fn foundation(error: symfony_http_foundation::exception::Error) -> Throwable {
    Arc::new(error)
}

/// The attribute's fields, from the ported struct or another object's
/// properties.
fn attribute_fields(attribute: &Value) -> (Option<PhpString>, i64) {
    let Value::Object(o) = attribute else {
        return (None, 400);
    };
    if let Some(a) = o.downcast_ref::<MapRequestHeader>() {
        return (a.name.clone(), a.validation_failed_status_code);
    }
    let properties = o.properties();
    let name = properties
        .get(&Key::from("name"))
        .and_then(Value::to_php_string);
    let code = match properties.get(&Key::from("validationFailedStatusCode")) {
        Some(Value::Int(code)) => *code,
        _ => 400,
    };
    (name, code)
}

impl ValueResolverInterface for RequestHeaderValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn is_source(&self) -> bool {
        true
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let Some(attribute) = argument
            .get_attributes_of_type(MapRequestHeader::CLASS, 0)
            .into_iter()
            .next()
        else {
            return Ok(Vec::new());
        };

        let type_name = argument.get_type().unwrap_or_default();
        let (name, status_code) = attribute_fields(&attribute);
        let name = name.unwrap_or_else(|| PhpString::from(kebab(argument.get_name())));
        let name_str = name.to_string_lossy().into_owned();
        let missing = || {
            HttpException::from_status_code(
                status_code,
                HttpArgs::message(format!("Missing header \"{name_str}\".")),
            )
            .throwable()
        };

        if !["string", "array", ACCEPT_HEADER_CLASS].contains(&type_name) {
            if !argument.is_variadic() && argument.has_class_type() {
                if !request.with(|r| r.headers().has(&name_str)) {
                    if argument.is_nullable() || argument.has_default_value() {
                        // don't let the next resolvers look for a value elsewhere, as EntityValueResolver does with the "id" attribute
                        return Ok(vec![missing_value(argument)?]);
                    }

                    return Err(missing());
                }

                // Stage the raw header under the argument name so that a
                // resolver able to build this type, such as
                // DateTimeValueResolver or UidValueResolver, picks it up from
                // the attributes.
                request.with_mut(|r| {
                    let header = r.headers().get(&name_str, None);
                    r.attributes_mut().set(
                        argument.get_name(),
                        header.map_or(Value::Null, Value::String),
                    );
                });

                return Err(near_miss(format!(
                    "#[MapRequestHeader] cannot build controller argument \"${}\" of type \"{type_name}\" by itself; no resolver converted the staged value.",
                    argument.get_name()
                )));
            }
            return Err(PhpException::new(
                PhpClass::LogicException,
                format!(
                    "Could not resolve the argument typed \"{type_name}\". Valid types are \"array\", \"string\" or \"{ACCEPT_HEADER_CLASS}\"."
                ),
            )
            .throwable());
        }

        let mut value = Value::Null;

        if request.with(|r| r.headers().has(&name_str)) {
            value = request.with_mut(|r| -> Result<Value, Throwable> {
                Ok(match type_name {
                    "string" => r
                        .headers()
                        .get(&name_str, None)
                        .map_or(Value::Null, Value::String),
                    "array" => match name_str.to_ascii_lowercase().as_str() {
                        "accept" => strings(r.get_acceptable_content_types().map_err(foundation)?),
                        "accept-charset" => strings(r.get_charsets()),
                        "accept-language" => Value::Array(r.get_languages().map_err(foundation)?),
                        "accept-encoding" => strings(r.get_encodings()),
                        _ => Value::Array(PhpArray::list(
                            r.headers()
                                .all_of(&name_str)
                                .into_iter()
                                .map(|v| v.map_or(Value::Null, Value::String)),
                        )),
                    },
                    _ => {
                        let header = r.headers().get(&name_str, None);
                        Value::Object(Arc::new(AcceptHeaderObject(AcceptHeader::from_string(
                            header.as_ref().map(PhpString::as_bytes),
                        ))))
                    }
                })
            })?;
        } else if argument.has_default_value() {
            value = argument.get_default_value()?;
        }

        if value.is_null() && type_name == "array" {
            value = Value::Array(PhpArray::new());
        }

        if value.is_null() && !argument.is_nullable() {
            return Err(missing());
        }

        Ok(vec![value])
    }
}
