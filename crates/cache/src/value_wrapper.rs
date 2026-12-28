//! Port of Symfony\Component\Cache\Traits\ValueWrapper.php: the
//! namespace-less class `"\xA9"` that a pool stores in place of a value
//! when the item has metadata (its expiry, the time it took to compute,
//! its tags), and the packed form `__serialize()` gives it.
//!
//! PHP's class name is the single byte `0xA9`, which is not a Rust
//! string, so the wrapper is not a `PhpObject`: [`Packed`] is what the
//! pools store, a value or a wrapper. `VarExporter::export()` writes a
//! wrapper as `\deepclone_from_array([...], null, true)` with its
//! `__serialize()` array as the state (symfony-var-exporter's
//! `deep_clone`, so the value can hold objects); [`ValueWrapper::export`]
//! writes that code and [`ValueWrapper::from_deepclone_array`] reads it
//! back (`__unserialize()`), or reads a value with objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/ValueWrapper.php

use php2rs_compatibility_tools::value::value::new_object;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};
use symfony_cache_contracts::{METADATA_CTIME, METADATA_EXPIRY, METADATA_TAGS};
use symfony_var_exporter::VarExporter;
use symfony_var_exporter::deep_clone::{self, Restored, State};
use symfony_var_exporter::php_file::Parser;

/// The class name, `"\xA9"`.
pub const CLASS: &[u8] = b"\xA9";

const EXPIRY_OFFSET: i64 = 1_648_206_727;
const INT32_MAX: i64 = 2_147_483_647;

/// A copy of `value` with objects of its own.
pub fn fresh(value: &Value) -> Value {
    php2rs_compatibility_tools::value::deep_clone::deep_clone(value)
        .unwrap_or_else(|_| value.clone())
}

/// A value as a pool stores it: the value, or a wrapper with metadata.
#[derive(Debug, Clone, PartialEq)]
pub enum Packed {
    /// The value itself.
    Value(Value),
    /// `new ValueWrapper($value, $metadata)`.
    Wrapped(ValueWrapper),
}

impl Packed {
    /// What the PHP code of a cached file gives each time it runs: new
    /// objects. A value that cannot be copied is given as it is.
    #[must_use]
    pub fn fresh(&self) -> Self {
        match self {
            Self::Value(value) => Self::Value(fresh(value)),
            Self::Wrapped(wrapper) => Self::Wrapped(ValueWrapper {
                value: fresh(&wrapper.value),
                metadata: wrapper.metadata.clone(),
            }),
        }
    }

    /// `get_debug_type()` of the stored value.
    pub fn debug_type(&self) -> String {
        match self {
            Self::Value(value) => value.debug_type(),
            Self::Wrapped(_) => String::from_utf8_lossy(CLASS).into_owned(),
        }
    }
}

/// `class "\xA9"`: a value and its metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueWrapper {
    pub value: Value,
    pub metadata: PhpArray,
}

impl ValueWrapper {
    /// `new ValueWrapper($value, $metadata)`.
    pub const fn new(value: Value, metadata: PhpArray) -> Self {
        Self { value, metadata }
    }

    /// The wrapper as the PHP object a pool stores.
    pub fn into_value(self) -> Value {
        crate::marshaller::pack(&Packed::Wrapped(self))
    }

    /// `__serialize()`: `[$pack => $value] + $tags`, where `$pack` holds
    /// the expiry (4 bytes, little-endian, from 2022-03-25) and the
    /// computation time (2 bytes, big-endian, a 10-bit mantissa and an
    /// exponent), with the high bit of byte 4 set when there are tags.
    pub fn serialize(&self) -> PhpArray {
        let ctime = match self.metadata.get(&Key::from(METADATA_CTIME)) {
            Some(value) => php2rs_compatibility_tools::value::ops::to_int(value),
            None => 0,
        };
        // pack 31-bits ctime into 14bits
        let mut c = if ctime > INT32_MAX - 2 {
            INT32_MAX
        } else if ctime > 0 {
            1 + ctime
        } else {
            1
        };
        let mut e = 0;
        while 0x4000_0000 & c == 0 {
            c <<= 1;
            e += 1;
        }
        let c = (0x7fe0 & (c >> 16)) | e;

        let expiry = self
            .metadata
            .get(&Key::from(METADATA_EXPIRY))
            .filter(|v| v.is_truthy())
            .map_or(
                #[expect(clippy::cast_precision_loss, reason = "PHP adds an int to a float")]
                {
                    (INT32_MAX + EXPIRY_OFFSET) as f64
                },
                php2rs_compatibility_tools::value::ops::to_float,
            );
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "PHP's (int) of a float, then pack('V') of its low 32 bits"
        )]
        let expiry = (0.1 + expiry - EXPIRY_OFFSET as f64) as i64;
        let mut pack = Vec::with_capacity(6);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "pack('V') keeps the low 32 bits"
        )]
        pack.extend_from_slice(&(expiry as u32).to_le_bytes());
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "pack('n') keeps the low 16 bits"
        )]
        pack.extend_from_slice(&(c as u16).to_be_bytes());

        let tags = match self.metadata.get(&Key::from(METADATA_TAGS)) {
            Some(Value::Array(tags)) => Some(tags.clone()),
            _ => None,
        };
        if tags.is_some() {
            pack[4] |= 0x80;
        }

        let mut data = PhpArray::new();
        data.insert(Key::from_bytes(&pack), self.value.clone());
        // `+`: the tags whose keys the pack does not already take
        for (key, value) in tags.iter().flat_map(PhpArray::iter) {
            if data.get(key).is_none() {
                data.insert(key.clone(), value.clone());
            }
        }
        data
    }

    /// `__unserialize($data)`: the inverse of [`serialize`](Self::serialize).
    pub fn unserialize(data: &PhpArray) -> Option<Self> {
        let (pack_key, value) = data.first()?;
        let mut pack = key_bytes(pack_key);
        let value = value.clone();
        let has_tags = pack.get(4).is_some_and(|b| b & 0x80 != 0);
        let mut rest = data.clone();
        if has_tags {
            rest.remove(pack_key);
            pack[4] &= 0x7f;
        }
        if pack.len() < 6 {
            return None;
        }
        let expiry = i64::from(u32::from_le_bytes([pack[0], pack[1], pack[2], pack[3]]));
        let ctime = i64::from(u16::from_be_bytes([pack[4], pack[5]]));

        let mut metadata = PhpArray::new();
        // INT32_MAX: the item has no expiry, see serialize()
        if expiry != INT32_MAX {
            metadata.insert(METADATA_EXPIRY, Value::Int(expiry + EXPIRY_OFFSET));
        }
        let ctime = (((0x4000 | ctime) << 16) >> (0x1f & ctime)) - 1;
        if ctime != 0 {
            metadata.insert(METADATA_CTIME, Value::Int(ctime));
        }
        if has_tags {
            metadata.insert(METADATA_TAGS, Value::Array(rest));
        }
        Some(Self { value, metadata })
    }

    /// `VarExporter::export($wrapper)`: `\deepclone_from_array([...], null,
    /// true)`, its `__serialize()` array as the state. Errs as `export()`
    /// does when the value holds an object it cannot export.
    pub fn export(&self) -> Result<Vec<u8>, symfony_var_exporter::Error> {
        let data = deep_clone::to_array_of(CLASS, State::Unserialize(self.serialize()))?;
        VarExporter::export_payload(&data)
    }

    /// What `deepclone_from_array($array)` gives for a payload
    /// `VarExporter::export()` wrote: a wrapper, or a value with objects;
    /// `None` when it cannot be built.
    pub fn from_deepclone_array(array: &PhpArray) -> Option<Packed> {
        let build = |class: &[u8], restored: Restored| {
            (class == CLASS).then(|| match restored {
                Restored::Unserialize(data) => Self::unserialize(&data)
                    .map(|wrapper| new_object(WrapperObject(wrapper)))
                    .ok_or_else(|| symfony_var_exporter::Error("a malformed wrapper".to_owned())),
                Restored::Properties(_) => Err(symfony_var_exporter::Error(
                    "a wrapper is restored with __unserialize()".to_owned(),
                )),
            })
        };
        let value = deep_clone::from_array_with(array, &build).ok()?;
        if let Value::Object(object) = &value
            && let Some(WrapperObject(wrapper)) = object.downcast_ref::<WrapperObject>()
        {
            return Some(Packed::Wrapped(wrapper.clone()));
        }
        Some(Packed::Value(value))
    }

    /// The value of a file's `\deepclone_from_array([...], null, true)`
    /// call: `None` when there is no such call, an error when it cannot
    /// be read.
    pub(crate) fn read_call(parser: &mut Parser<'_>) -> Option<Result<Packed, Unreadable>> {
        let payload = parser.deepclone_payload()?;
        Some(
            payload
                .ok()
                .and_then(|array| Self::from_deepclone_array(&array))
                .ok_or(Unreadable),
        )
    }
}

/// A `\deepclone_from_array()` call that cannot be read: the file is a
/// miss.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unreadable;

/// A wrapper as `deepclone_from_array()` builds it, before it is taken
/// out of the value; never a PHP value otherwise.
#[derive(Debug)]
struct WrapperObject(ValueWrapper);

impl PhpObject for WrapperObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Cache\\Traits\\ValueWrapper"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The bytes of an array key (`(string) $key`).
fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `CacheItem::METADATA_EXPIRY_OFFSET`, for the packed metadata of pools
/// written before Symfony 6.1.
pub(crate) const METADATA_EXPIRY_OFFSET: i64 = 1_527_506_807;

/// `unpack()` of a value packed before Symfony 6.1: an array of one
/// element under a 10-byte key `"\x9D" . pack('VN', $expiry, $ctime) .
/// "\x5F"`.
pub(crate) fn unpack_legacy(value: &Value) -> Option<(Value, PhpArray)> {
    let Value::Array(array) = value else {
        return None;
    };
    if array.len() != 1 {
        return None;
    }
    let (key, inner) = array.first()?;
    let k = match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    };
    if k.len() != 10 || k[0] != 0x9d || k[5] != 0 || k[9] != 0x5f {
        return None;
    }
    let expiry = i64::from(u32::from_le_bytes([k[1], k[2], k[3], k[4]]));
    let ctime = i64::from(u32::from_be_bytes([k[5], k[6], k[7], k[8]]));
    let mut metadata = PhpArray::new();
    metadata.insert(METADATA_EXPIRY, Value::Int(expiry + METADATA_EXPIRY_OFFSET));
    metadata.insert(METADATA_CTIME, Value::Int(ctime));
    Some((inner.clone(), metadata))
}
