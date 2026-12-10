//! Port of Symfony\Component\Cache\Traits\ValueWrapper.php: the
//! namespace-less class `"\xA9"` that a pool stores in place of a value
//! when the item has metadata (its expiry, the time it took to compute,
//! its tags), and the packed form `__serialize()` gives it.
//!
//! PHP's class name is the single byte `0xA9`, which is not a Rust
//! string, so the wrapper is not a `PhpObject`: [`Packed`] is what the
//! pools store, a value or a wrapper. `VarExporter::export()` writes a
//! wrapper as `\deepclone_from_array([...], null, true)` with its
//! `__serialize()` array as the state; [`ValueWrapper::export`] writes
//! that code and [`ValueWrapper::from_deepclone_array`] reads it back
//! (`__unserialize()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/ValueWrapper.php

use php_value::{Key, PhpArray, PhpString, Value};
use symfony_cache_contracts::{METADATA_CTIME, METADATA_EXPIRY, METADATA_TAGS};
use symfony_var_exporter::VarExporter;

/// The class name, `"\xA9"`.
pub const CLASS: &[u8] = b"\xA9";

const EXPIRY_OFFSET: i64 = 1_648_206_727;
const INT32_MAX: i64 = 2_147_483_647;

/// A value as a pool stores it: the value, or a wrapper with metadata.
#[derive(Debug, Clone, PartialEq)]
pub enum Packed {
    /// The value itself.
    Value(Value),
    /// `new ValueWrapper($value, $metadata)`.
    Wrapped(ValueWrapper),
}

impl Packed {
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

    /// `__serialize()`: `[$pack => $value] + $tags`, where `$pack` holds
    /// the expiry (4 bytes, little-endian, from 2022-03-25) and the
    /// computation time (2 bytes, big-endian, a 10-bit mantissa and an
    /// exponent), with the high bit of byte 4 set when there are tags.
    pub fn serialize(&self) -> PhpArray {
        let ctime = match self.metadata.get(&Key::from(METADATA_CTIME)) {
            Some(value) => php_value::ops::to_int(value),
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
                php_value::ops::to_float,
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
        metadata.insert(METADATA_EXPIRY, Value::Int(expiry + EXPIRY_OFFSET));
        let ctime = (((0x4000 | ctime) << 16) >> (0x1f & ctime)) - 1;
        if ctime != 0 {
            metadata.insert(METADATA_CTIME, Value::Int(ctime));
        }
        if has_tags {
            metadata.insert(METADATA_TAGS, Value::Array(rest));
        }
        Some(Self { value, metadata })
    }

    /// The `deepclone_to_array()` of the wrapper: its class, one object,
    /// and its `__serialize()` array as the state.
    fn deepclone_array(&self) -> PhpArray {
        let object_meta = list([Value::Array(list([Value::Int(0), Value::Int(-1)]))]);
        let mut states = PhpArray::new();
        states.insert(
            1,
            Value::Array(list([Value::Int(0), Value::Array(self.serialize())])),
        );
        let mut array = PhpArray::new();
        array.insert("classes", Value::String(PhpString::from(CLASS)));
        array.insert("objectMeta", Value::Array(object_meta));
        array.insert("prepared", Value::Int(0));
        array.insert("states", Value::Array(states));
        array
    }

    /// `VarExporter::export($wrapper)`: `\deepclone_from_array([...], null,
    /// true)`. Errs as `export()` does when the value holds an object.
    pub fn export(&self) -> Result<Vec<u8>, symfony_var_exporter::Error> {
        let mut code = b"\\deepclone_from_array(".to_vec();
        code.extend(VarExporter::export_bytes(&Value::Array(
            self.deepclone_array(),
        ))?);
        code.extend_from_slice(b", null, true)");
        Ok(code)
    }

    /// The wrapper `deepclone_from_array($array)` makes, for the array
    /// [`export`](Self::export) writes; `None` for any other array.
    pub fn from_deepclone_array(array: &PhpArray) -> Option<Self> {
        let classes = array.get(&Key::from("classes"))?.as_string()?;
        if classes.as_bytes() != CLASS {
            return None;
        }
        let Value::Array(states) = array.get(&Key::from("states"))? else {
            return None;
        };
        let Value::Array(state) = states.get(&Key::Int(1))? else {
            return None;
        };
        let Value::Array(data) = state.get(&Key::Int(1))? else {
            return None;
        };
        Self::unserialize(data)
    }
}

/// A list of the values.
fn list<const N: usize>(values: [Value; N]) -> PhpArray {
    values
        .into_iter()
        .enumerate()
        .map(|(i, v)| (i64::try_from(i).unwrap_or(i64::MAX), v))
        .collect()
}

/// The bytes of an array key (`(string) $key`).
fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}
