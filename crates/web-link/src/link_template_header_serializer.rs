//! Port of Symfony\Component\WebLink\LinkTemplateHeaderSerializer.php: links
//! as the value of an HTTP `Link-Template` header (RFC 9652). Only templated
//! links are in it: the others belong to the `Link` header. An attribute with
//! several values is a repeated parameter, of which only the last one counts.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link LinkTemplateHeaderSerializer.php

use php2rs_compatibility_tools::value::{Thrown, Value, ops};

use crate::exception::invalid_argument;
use crate::link::Link;

/// `LinkTemplateHeaderSerializer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LinkTemplateHeaderSerializer;

/// Whether `key` is a structured field parameter key (RFC 9651):
/// `/^[a-z*][a-z0-9_.*-]*$/`, which takes a final newline.
fn is_parameter_key(key: &[u8]) -> bool {
    let key = key.strip_suffix(b"\n").unwrap_or(key);
    key.first()
        .is_some_and(|b| b.is_ascii_lowercase() || *b == b'*')
        && key.iter().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'*' | b'-')
        })
}

/// `serializeString($value)`: a structured field String, or a Display String
/// when it has other characters than printable ASCII.
fn serialize_string(value: &[u8]) -> Result<String, Thrown> {
    let Ok(text) = std::str::from_utf8(value) else {
        return Err(invalid_argument(
            "Non-ASCII strings must be encoded in UTF-8 to be serialized as structured field display strings.",
        ));
    };
    if value.iter().all(|b| matches!(b, 0x20..=0x7e)) {
        return Ok(format!(
            "\"{}\"",
            text.replace('\\', "\\\\").replace('"', "\\\"")
        ));
    }
    let mut out = String::from("%\"");
    for &byte in value {
        if matches!(byte, b'%' | b'"' | 0..=0x1f | 0x7f..) {
            out.push('%');
            out.push(char::from(b"0123456789abcdef"[usize::from(byte >> 4)]));
            out.push(char::from(b"0123456789abcdef"[usize::from(byte & 0xf)]));
        } else {
            out.push(char::from(byte));
        }
    }
    out.push('"');
    Ok(out)
}

impl LinkTemplateHeaderSerializer {
    /// `new LinkTemplateHeaderSerializer()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `serialize($links)`: `None` when no link is templated.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when an attribute cannot be the key of a
    /// structured field parameter, or when a non-ASCII value is not UTF-8; an
    /// attribute value that PHP cannot make a string of.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn serialize<'a>(
        &self,
        links: impl IntoIterator<Item = &'a Link>,
    ) -> Result<Option<String>, Thrown> {
        let mut elements = Vec::new();
        for link in links {
            if !link.is_templated() {
                continue;
            }

            let mut parts = vec![serialize_string(link.get_href().as_bytes())?];
            let rels = link.get_rels();
            if !rels.is_empty() {
                parts.push(format!(
                    "rel={}",
                    serialize_string(rels.join(" ").as_bytes())?
                ));
            }

            for (key, value) in link.get_attributes().iter() {
                let key = key.bytes().to_ascii_lowercase();
                let name = String::from_utf8_lossy(&key);
                if !is_parameter_key(&key) {
                    return Err(invalid_argument(format!(
                        "The \"{name}\" target attribute cannot be serialized as a structured field parameter key."
                    )));
                }

                let items: Vec<&Value> = match value {
                    Value::Array(items) => items.values().collect(),
                    value => vec![value],
                };
                for item in items {
                    match item {
                        Value::Bool(false) => {}
                        Value::Bool(true) => parts.push(name.clone().into_owned()),
                        item => parts.push(format!(
                            "{name}={}",
                            serialize_string(ops::to_string(item)?.as_bytes())?
                        )),
                    }
                }
            }

            elements.push(parts.join("; "));
        }

        Ok((!elements.is_empty()).then(|| elements.join(", ")))
    }
}
