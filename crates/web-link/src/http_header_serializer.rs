//! Port of Symfony\Component\WebLink\HttpHeaderSerializer.php: links as
//! the value of an HTTP `Link` header. Templated links are left out.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link HttpHeaderSerializer.php

use php2rs_compatibility_tools::value::{PhpString, Thrown, Value, ops};

use crate::link::Link;

/// `HttpHeaderSerializer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HttpHeaderSerializer;

/// `escape($value)`: the quotes and the backslashes of a quoted-string
/// value get a backslash.
fn escape(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    for &b in value {
        if matches!(b, b'"' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// `sprintf('%s="%s"', $key, self::escape($value))`.
fn quoted(key: &[u8], value: &Value) -> Result<Vec<u8>, Thrown> {
    let value = ops::to_string(value)?;
    let mut part = key.to_vec();
    part.extend_from_slice(b"=\"");
    part.extend(escape(value.as_bytes()));
    part.push(b'"');
    Ok(part)
}

impl HttpHeaderSerializer {
    /// `new HttpHeaderSerializer()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `serialize($links)`: `None` when no link is left.
    ///
    /// # Errors
    ///
    /// An attribute value that PHP cannot make a string of (an object
    /// that is not `Stringable`).
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn serialize<'a>(
        &self,
        links: impl IntoIterator<Item = &'a Link>,
    ) -> Result<Option<PhpString>, Thrown> {
        let mut elements: Vec<Vec<u8>> = Vec::new();
        for link in links {
            if link.is_templated() {
                continue;
            }
            let rels = Value::from(link.get_rels().join(" "));
            let mut parts: Vec<Vec<u8>> = vec![Vec::new(), quoted(b"rel", &rels)?];
            for (key, value) in link.get_attributes().iter() {
                let key = key.bytes();
                match value {
                    Value::Array(values) => {
                        for v in values.values() {
                            parts.push(quoted(&key, v)?);
                        }
                    }
                    Value::Bool(true) => parts.push(key.to_vec()),
                    Value::Bool(false) => {}
                    value => parts.push(quoted(&key, value)?),
                }
            }
            let mut element = format!(
                "<{}>",
                link.get_href().replace('<', "%3C").replace('>', "%3E")
            )
            .into_bytes();
            element.extend(parts.join(&b"; "[..]));
            elements.push(element);
        }
        Ok((!elements.is_empty()).then(|| PhpString::from(elements.join(&b","[..]))))
    }
}

/// `Symfony\Component\WebLink\HttpHeaderSerializer`.
pub const CLASS: &str = "Symfony\\Component\\WebLink\\HttpHeaderSerializer";

impl HttpHeaderSerializer {
    /// The serializer as a PHP value (the `web_link.http_header_serializer`
    /// service).
    #[must_use]
    pub fn value(self) -> Value {
        Value::new_object(self)
    }

    /// The serializer a PHP value holds ([`HttpHeaderSerializer::value`]).
    #[must_use]
    pub fn of(value: &Value) -> Option<Self> {
        value.as_object()?.downcast_ref::<Self>().copied()
    }
}

impl php2rs_compatibility_tools::value::PhpObject for HttpHeaderSerializer {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(CLASS)
    }
}
