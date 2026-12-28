//! Port of Symfony\Component\WebLink\JsonLinksetSerializer.php: links as an
//! `application/linkset+json` document (RFC 9264), grouped by their context
//! (the `anchor` attribute) and then by relation type. Templated links and
//! links without a relation type are left out.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/web-link JsonLinksetSerializer.php

use php2rs_compatibility_tools::value::json::{self, EncodeFailure, JSON_THROW_ON_ERROR};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, ops, url};

use crate::exception::{invalid_argument, invalid_argument_after};
use crate::link::Link;

/// The target attributes that RFC 8288 defines as non-repeatable strings.
const SINGLE_VALUED_ATTRIBUTES: [&[u8]; 3] = [b"media", b"title", b"type"];

/// `JsonLinksetSerializer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonLinksetSerializer;

/// The links of one context: the anchor, and the targets by relation type.
struct Context {
    anchor: Option<PhpString>,
    rels: PhpArray,
}

/// `stringify($value)`.
fn stringify(value: &Value) -> Result<PhpString, Thrown> {
    match value {
        Value::Bool(true) => Ok(PhpString::default()),
        value => ops::to_string(value),
    }
}

/// `decodeExtendedValue($value)`: an RFC 8187 value as its unescaped content
/// and its language tag.
fn decode_extended_value(value: &Value) -> Result<Value, Thrown> {
    let value = stringify(value)?;
    let mut parts = value.as_bytes().splitn(3, |b| *b == b'\'');
    let (Some(_), Some(language), Some(encoded)) = (parts.next(), parts.next(), parts.next())
    else {
        return Ok(Value::Array(PhpArray::from_iter([(
            "value",
            Value::String(value.clone()),
        )])));
    };
    let decoded = Value::String(PhpString::from(url::rawurldecode(encoded)));
    let mut item = PhpArray::from_iter([("value", decoded)]);
    if !language.is_empty() {
        item.insert("language", Value::String(PhpString::from(language)));
    }
    Ok(Value::Array(item))
}

/// `serializeAttributes($attributes)`, added to `target` without its keys
/// that are there (`['href' => …] + …`).
fn serialize_attributes(target: &mut PhpArray, attributes: &PhpArray) -> Result<(), Thrown> {
    for (key, value) in attributes.iter() {
        if matches!(value, Value::Bool(false)) {
            continue;
        }
        let values: Vec<&Value> = match value {
            Value::Array(values) => values.values().collect(),
            value => vec![value],
        };
        let name = key.bytes();
        let value = if name.ends_with(b"*") {
            list(&values, decode_extended_value)?
        } else if SINGLE_VALUED_ATTRIBUTES.contains(&&*name) {
            Value::String(match values.first() {
                Some(value) => stringify(value)?,
                None => PhpString::default(),
            })
        } else {
            list(&values, |value| stringify(value).map(Value::String))?
        };
        if target.get(key).is_none() {
            target.insert(key.clone(), value);
        }
    }
    Ok(())
}

/// `array_map($map, $values)`.
fn list(values: &[&Value], map: fn(&Value) -> Result<Value, Thrown>) -> Result<Value, Thrown> {
    let values = values
        .iter()
        .map(|value| map(value))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Value::Array(PhpArray::list(values)))
}

/// The anchor of a link: `null` and `false` are no anchor, and only the first
/// of several counts.
fn anchor_of(anchor: Option<Value>) -> Result<Option<PhpString>, Thrown> {
    let anchor = match anchor {
        Some(Value::Array(anchors)) => anchors.values().next().cloned(),
        anchor => anchor,
    };
    match anchor {
        None | Some(Value::Null | Value::Bool(false)) => Ok(None),
        Some(anchor) => stringify(&anchor).map(Some),
    }
}

impl JsonLinksetSerializer {
    /// `new JsonLinksetSerializer()`.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// `serialize($links, $flags = 0)`: `flags` are the options of
    /// `json_encode()`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a link with the `anchor` relation type,
    /// and for links that cannot be encoded to JSON; an attribute value that
    /// PHP cannot make a string of.
    #[expect(
        clippy::unused_self,
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn serialize<'a>(
        &self,
        links: impl IntoIterator<Item = &'a Link>,
        flags: i64,
    ) -> Result<String, Thrown> {
        let mut contexts: Vec<Context> = Vec::new();
        let mut positions = std::collections::HashMap::new();

        for link in links {
            if link.is_templated() {
                continue;
            }

            let mut attributes = link.get_attributes().clone();
            let anchor = anchor_of(attributes.remove(&Key::from("anchor")))?;
            let mut target = PhpArray::from_iter([("href", Value::from(link.get_href()))]);
            serialize_attributes(&mut target, &attributes)?;

            for rel in link.get_rels() {
                if rel == "anchor" {
                    return Err(invalid_argument(
                        "A link with the \"anchor\" relation type cannot be represented in an \"application/linkset+json\" document.",
                    ));
                }

                let position = *positions
                    .entry(anchor.as_ref().map(|a| a.as_bytes().to_vec()))
                    .or_insert_with(|| {
                        contexts.push(Context {
                            anchor: anchor.clone(),
                            rels: PhpArray::new(),
                        });
                        contexts.len() - 1
                    });
                let Some(context) = contexts.get_mut(position) else {
                    continue;
                };
                let rel = Key::from_bytes(rel.as_bytes());
                if let Some(Value::Array(targets)) = context.rels.get_mut(&rel) {
                    // A list always has a next index.
                    let _ = targets.push(Value::Array(target.clone()));
                } else {
                    let targets = PhpArray::list([Value::Array(target.clone())]);
                    context.rels.insert(rel, Value::Array(targets));
                }
            }
        }

        let linkset = contexts.into_iter().map(|context| {
            let mut object = PhpArray::new();
            if let Some(anchor) = context.anchor {
                object.insert("anchor", Value::String(anchor));
            }
            for (rel, targets) in context.rels.iter() {
                object.insert(rel.clone(), targets.clone());
            }
            Value::Array(object)
        });
        let document = PhpArray::from_iter([("linkset", Value::Array(PhpArray::list(linkset)))]);

        let previous = match json::encode(&Value::Array(document), JSON_THROW_ON_ERROR | flags, 512)
        {
            Ok(encoded) => return Ok(encoded.json.unwrap_or_default()),
            Err(EncodeFailure::Json { error, previous }) => {
                let mut thrown = Thrown::new("JsonException", error.message(), error.code());
                thrown.previous = previous.map(Box::new);
                thrown
            }
            Err(EncodeFailure::Thrown(thrown)) => return Err(thrown),
        };
        Err(invalid_argument_after(
            format!(
                "The link set cannot be serialized to JSON: \"{}\".",
                previous.message.to_string_lossy()
            ),
            previous,
        ))
    }
}
