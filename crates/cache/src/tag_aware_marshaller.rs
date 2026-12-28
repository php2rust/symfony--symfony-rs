//! Port of Symfony\Component\Cache\Marshaller\TagAwareMarshaller.php: the
//! marshaller of the tag-aware pools. A value with its tags (`['value' =>
//! ..., 'tags' => [...], 'meta' => <8 bytes>]`) is written in a compact
//! format: `"\x9D"`, the 8 bytes of meta, the length of the serialized
//! tags as 4 big-endian bytes whose first is replaced by `"\x5F"`, the
//! tags, then the value. Other values go to the decorated marshaller.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Marshaller/TagAwareMarshaller.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::Throwable;

use crate::marshaller::{DefaultMarshaller, Marshalled, MarshallerInterface};

/// `class TagAwareMarshaller`.
#[derive(Debug, Clone)]
pub struct TagAwareMarshaller {
    marshaller: Arc<dyn MarshallerInterface>,
}

impl TagAwareMarshaller {
    /// `new TagAwareMarshaller($marshaller)`: over a `DefaultMarshaller`
    /// by default.
    pub fn new(marshaller: Option<Arc<dyn MarshallerInterface>>) -> Self {
        Self {
            marshaller: marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default())),
        }
    }
}

/// The value, tags and meta of a value in the compact shape: an array
/// with exactly `tags` (an array), `value`, and an 8-byte string `meta`
/// if any.
fn compact(value: &Value) -> Option<&PhpArray> {
    let Value::Array(array) = value else {
        return None;
    };
    if !matches!(array.get(&Key::from("tags")), Some(Value::Array(_)))
        || array.get(&Key::from("value")).is_none()
    {
        return None;
    }
    let meta =
        matches!(array.get(&Key::from("meta")), Some(Value::String(m)) if m.as_bytes().len() == 8);
    (array.len() == 2 + usize::from(meta)).then_some(array)
}

impl MarshallerInterface for TagAwareMarshaller {
    fn marshall(&self, values: &[(Vec<u8>, Value)]) -> Result<Marshalled, Throwable> {
        let mut failed = Vec::new();
        let mut serialized = Vec::new();
        let mut not_serialized = Vec::new();

        for (id, value) in values {
            let Some(array) = compact(value) else {
                // other arbitrary values are serialized using the decorated
                // marshaller below
                not_serialized.push((id.clone(), value.clone()));
                continue;
            };
            // magic numbers in the form 9D-..-..-..-..-00-..-..-..-5F allow
            // detecting this format quickly in unmarshall()
            let parts: Vec<(Vec<u8>, Value)> = array
                .iter()
                .map(|(k, v)| {
                    let key = match k {
                        Key::Int(i) => i.to_string().into_bytes(),
                        Key::Str(s) => s.as_bytes().to_vec(),
                    };
                    (key, v.clone())
                })
                .collect();
            let (v, f) = self.marshaller.marshall(&parts)?;
            if !f.is_empty() {
                failed.push(id.clone());
                continue;
            }
            let part = |name: &[u8]| {
                v.iter()
                    .find(|(k, _)| k == name)
                    .map_or_else(Vec::new, |(_, s)| s.as_bytes().to_vec())
            };
            let has_tags =
                matches!(array.get(&Key::from("tags")), Some(Value::Array(t)) if !t.is_empty());
            let tags = if has_tags { part(b"tags") } else { Vec::new() };
            let meta = match array.get(&Key::from("meta")) {
                Some(Value::String(meta)) => meta.as_bytes().to_vec(),
                _ => vec![0; 8],
            };
            let mut data = vec![0x9d];
            data.extend_from_slice(&meta);
            let len = u32::try_from(tags.len()).unwrap_or(u32::MAX);
            data.extend_from_slice(&len.to_be_bytes());
            data.extend_from_slice(&tags);
            data.extend_from_slice(&part(b"value"));
            data[9] = 0x5f;
            serialized.push((id.clone(), PhpString::from(data)));
        }

        if !not_serialized.is_empty() {
            let (more, f) = self.marshaller.marshall(&not_serialized)?;
            for (id, value) in more {
                if !serialized.iter().any(|(i, _)| *i == id) {
                    serialized.push((id, value));
                }
            }
            failed.extend(f);
        }

        Ok((serialized, failed))
    }

    fn unmarshall(&self, value: &[u8]) -> Result<Value, Throwable> {
        // detect the compact format used in marshall() using magic numbers
        // in the form 9D-..-..-..-..-00-..-..-..-5F
        if 13 >= value.len() || value[0] != 0x9d || value[5] != 0 || value[9] != 0x5f {
            return self.marshaller.unmarshall(value);
        }

        // data consists of value, tags and metadata which we need to unpack
        let tag_len = u32::from_be_bytes([0, value[10], value[11], value[12]]) as usize;
        let meta = &value[1..9];
        let tags_end = (13 + tag_len).min(value.len());

        let mut array = PhpArray::new();
        array.insert("value", self.marshaller.unmarshall(&value[tags_end..])?);
        array.insert(
            "tags",
            if tag_len == 0 {
                Value::Array(PhpArray::new())
            } else {
                self.marshaller.unmarshall(&value[13..tags_end])?
            },
        );
        array.insert(
            "meta",
            if meta == [0; 8] {
                Value::Null
            } else {
                Value::String(PhpString::from(meta.to_vec()))
            },
        );
        Ok(Value::Array(array))
    }
}
