//! Port of Symfony\Component\WebLink\JsonLinksetParser.php: the links of an
//! `application/linkset+json` document (RFC 9264). The context of a link
//! becomes its `anchor` attribute.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link JsonLinksetParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, json, ops, url};

use crate::exception::{invalid_argument, invalid_argument_after};
use crate::generic_link_provider::GenericLinkProvider;
use crate::link::Link;

/// `JsonLinksetParser`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonLinksetParser;

/// A name of the document in a message.
fn text(name: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(name)
}

/// `stringify($key, $value)`.
fn stringify(key: &[u8], value: &Value) -> Result<Value, Thrown> {
    match value {
        Value::Bool(value) => Ok(Value::from(if *value { "1" } else { "0" })),
        Value::Int(_) | Value::Float(_) | Value::String(_) => {
            ops::to_string(value).map(Value::String)
        }
        _ => Err(invalid_argument(format!(
            "The \"{}\" target attribute must hold string values.",
            text(key)
        ))),
    }
}

/// `encodeExtendedValue($key, $item)`: the content and the language tag of an
/// internationalized attribute back to RFC 8187.
fn encode_extended_value(key: &[u8], item: &Value) -> Result<Value, Thrown> {
    let member = |name: &str| item.as_array().and_then(|item| item.get(&Key::from(name)));
    let Some(Value::String(value)) = member("value") else {
        return Err(invalid_argument(format!(
            "The \"{}\" target attribute must hold objects with a \"value\" member.",
            text(key)
        )));
    };
    let language = match member("language") {
        None | Some(Value::Null) => &b""[..],
        Some(Value::String(language)) => language.as_bytes(),
        Some(_) => {
            return Err(invalid_argument(format!(
                "The \"language\" member of the \"{}\" target attribute must be a string.",
                text(key)
            )));
        }
    };
    let mut encoded = b"UTF-8'".to_vec();
    encoded.extend_from_slice(language);
    encoded.push(b'\'');
    encoded.extend(url::rawurlencode(value.as_bytes()));
    Ok(Value::String(PhpString::from(encoded)))
}

/// `parseAttribute($key, $value)`.
fn parse_attribute(key: &[u8], value: &Value) -> Result<Value, Thrown> {
    let Value::Array(items) = value else {
        return stringify(key, value);
    };
    let mut values = if !key.ends_with(b"*") {
        items
            .values()
            .map(|item| stringify(key, item))
            .collect::<Result<Vec<_>, _>>()?
    } else if items.is_list() {
        items
            .values()
            .map(|item| encode_extended_value(key, item))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        vec![encode_extended_value(key, value)?]
    };
    if values.len() == 1
        && let Some(value) = values.pop()
    {
        return Ok(value);
    }
    Ok(Value::Array(PhpArray::list(values)))
}

/// `parseTarget($rel, $anchor, $target)`.
fn parse_target(rel: &[u8], anchor: Option<&PhpString>, target: &Value) -> Result<Link, Thrown> {
    let href = Key::from("href");
    let (Some(target), Some(Value::String(address))) = (
        target.as_array(),
        target.as_array().and_then(|target| target.get(&href)),
    ) else {
        return Err(invalid_argument(format!(
            "Each link target object of the \"{}\" relation type must hold an \"href\" member.",
            text(rel)
        )));
    };

    let mut attributes = PhpArray::new();
    if let Some(anchor) = anchor {
        attributes.insert("anchor", Value::String(anchor.clone()));
    }
    for (key, value) in target.iter() {
        if *key != href {
            attributes.insert(key.clone(), parse_attribute(&key.bytes(), value)?);
        }
    }

    Ok(Link::from_parts(
        address.to_string_lossy().into_owned(),
        vec![text(rel).into_owned()],
        attributes,
    ))
}

impl JsonLinksetParser {
    /// `new JsonLinksetParser()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `parse($document)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the document does not follow the
    /// `application/linkset+json` format.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn parse(&self, document: impl AsRef<[u8]>) -> Result<GenericLinkProvider, Thrown> {
        let data = json::decode_assoc(document.as_ref(), 512, false).map_err(|e| {
            invalid_argument_after(
                "The link set is not a valid JSON document.",
                Thrown::new("JsonException", e.message(), e.code()),
            )
        })?;
        let Some(Value::Array(linkset)) = data
            .as_array()
            .and_then(|data| data.get(&Key::from("linkset")))
        else {
            return Err(invalid_argument(
                "The link set must be a JSON object holding a \"linkset\" member.",
            ));
        };

        let anchor_key = Key::from("anchor");
        let mut links = Vec::new();
        for context in linkset.values() {
            let Value::Array(context) = context else {
                return Err(invalid_argument(
                    "Each member of the \"linkset\" array must be a link context object.",
                ));
            };
            let anchor = match context.get(&anchor_key) {
                None | Some(Value::Null) => None,
                Some(Value::String(anchor)) => Some(anchor),
                Some(_) => {
                    return Err(invalid_argument(
                        "The \"anchor\" member of a link context object must be a string.",
                    ));
                }
            };

            for (rel, targets) in context.iter() {
                if *rel == anchor_key {
                    continue;
                }
                let rel = rel.bytes();
                let Value::Array(targets) = targets else {
                    return Err(invalid_argument(format!(
                        "The \"{}\" member of a link context object must be an array of link target objects.",
                        text(&rel)
                    )));
                };
                for target in targets.values() {
                    links.push(Arc::new(parse_target(&rel, anchor, target)?));
                }
            }
        }

        Ok(GenericLinkProvider::from_new_links(links))
    }
}
