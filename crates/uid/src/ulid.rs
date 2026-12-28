//! Port of Symfony\Component\Uid\Ulid.php, NilUlid.php and MaxUlid.php.
//!
//! One Rust type holds the three classes; [`Ulid::class`] says which one
//! an object is.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Ulid.php NilUlid.php MaxUlid.php

use php2rs_compatibility_tools::date::DateTimeImmutable;

use crate::abstract_uid::{
    AbstractUid, base_convert, bin2hex, from_crockford, hex_to_base32, hex2bin, substr, zero_pad,
};
use crate::binary_util::{self, BASE58};
use crate::exception::{Error, Result};
use crate::generator;
use crate::uuid::{RFC4122, left_pad_zero, matches};

/// `Ulid::FORMAT_BINARY`.
pub const FORMAT_BINARY: i64 = 1;
/// `Ulid::FORMAT_BASE_32`.
pub const FORMAT_BASE_32: i64 = 1 << 1;
/// `Ulid::FORMAT_BASE_58`.
pub const FORMAT_BASE_58: i64 = 1 << 2;
/// `Ulid::FORMAT_RFC_4122`.
pub const FORMAT_RFC_4122: i64 = 1 << 3;
/// `Ulid::FORMAT_RFC_9562`.
pub const FORMAT_RFC_9562: i64 = FORMAT_RFC_4122;
/// `Ulid::FORMAT_ALL`.
pub const FORMAT_ALL: i64 = -1;

/// `Ulid::NIL`.
pub(crate) const NIL: &str = "00000000000000000000000000";
/// `Ulid::MAX`.
pub(crate) const MAX: &str = "7ZZZZZZZZZZZZZZZZZZZZZZZZZ";

const ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZabcdefghjkmnpqrstvwxyz";

/// The PHP class of a ULID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UlidClass {
    /// `Ulid`.
    Ulid,
    /// `NilUlid`.
    Nil,
    /// `MaxUlid`.
    Max,
}

impl UlidClass {
    /// The class name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ulid => "Symfony\\Component\\Uid\\Ulid",
            Self::Nil => "Symfony\\Component\\Uid\\NilUlid",
            Self::Max => "Symfony\\Component\\Uid\\MaxUlid",
        }
    }
}

/// A class `static::` names: one of this component's, or an
/// application's subclass of `Ulid` (its name).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Static<'a> {
    /// A class of this component.
    Class(UlidClass),
    /// A subclass of `Ulid` itself.
    Subclass(&'a str),
}

/// A ULID object.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ulid {
    class: UlidClass,
    subclass: Option<String>,
    uid: String,
}

impl Ulid {
    /// An object of a class with this text, unchecked.
    pub(crate) const fn unchecked(class: UlidClass, uid: String) -> Self {
        Self {
            class,
            subclass: None,
            uid,
        }
    }

    fn of(class: Static<'_>, uid: String) -> Self {
        match class {
            Static::Class(class) => Self::unchecked(class, uid),
            Static::Subclass(name) => Self {
                class: UlidClass::Ulid,
                subclass: Some(name.to_owned()),
                uid,
            },
        }
    }

    /// `new Ulid($ulid)`: `None` makes a new ULID.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("Invalid ULID.").
    pub fn new(ulid: Option<&[u8]>) -> Result<Self> {
        Self::new_as(Static::Class(UlidClass::Ulid), ulid)
    }

    /// `new $class($ulid)`: `NilUlid` and `MaxUlid` ignore the argument.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("Invalid ULID.").
    pub fn new_as(class: Static<'_>, ulid: Option<&[u8]>) -> Result<Self> {
        match class {
            Static::Class(UlidClass::Nil) => {
                return Ok(Self::unchecked(UlidClass::Nil, NIL.to_owned()));
            }
            Static::Class(UlidClass::Max) => {
                return Ok(Self::unchecked(UlidClass::Max, MAX.to_owned()));
            }
            _ => {}
        }
        let Some(ulid) = ulid else {
            return Ok(Self::of(class, generator::ulid(None)?));
        };
        if ulid == NIL.as_bytes() {
            return Ok(Self::of(class, NIL.to_owned()));
        }
        let upper = String::from_utf8_lossy(&ulid.to_ascii_uppercase()).into_owned();
        if upper != MAX && !Self::is_valid_as(Static::Class(UlidClass::Ulid), ulid, FORMAT_BASE_32)
        {
            return Err(Error::invalid_argument("Invalid ULID.", Some(ulid)));
        }
        Ok(Self::of(class, upper))
    }

    /// `Ulid::isValid($ulid, $format)`.
    pub fn is_valid(ulid: &[u8], format: i64) -> bool {
        Self::is_valid_as(Static::Class(UlidClass::Ulid), ulid, format)
    }

    /// `$class::isValid($ulid, $format)`.
    pub fn is_valid_as(class: Static<'_>, ulid: &[u8], format: i64) -> bool {
        if ulid.len() == 26 && format & FORMAT_BASE_32 == 0 {
            return false;
        }
        let Some(ulid) = transform_to_base32(ulid, format) else {
            return false;
        };
        let upper = ulid.to_ascii_uppercase();
        let nil_or_max =
            |c: UlidClass| matches!(class, Static::Class(k) if k == UlidClass::Ulid || k == c);
        if upper == NIL.as_bytes() && nil_or_max(UlidClass::Nil) {
            return true;
        }
        if upper == MAX.as_bytes() && nil_or_max(UlidClass::Max) {
            return true;
        }
        if matches!(class, Static::Class(UlidClass::Nil | UlidClass::Max)) {
            return false;
        }
        ulid.len() == 26 && ulid.iter().all(|c| ALPHABET.contains(c)) && upper[0] <= b'7'
    }

    /// `Ulid::fromString($ulid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`.
    pub fn from_string(ulid: &[u8]) -> Result<Self> {
        Self::from_string_as(Static::Class(UlidClass::Ulid), ulid)
    }

    /// `$class::fromString($ulid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`.
    pub fn from_string_as(class: Static<'_>, ulid: &[u8]) -> Result<Self> {
        let mut ulid = ulid.to_vec();
        if ulid.len() == 36 && matches(&RFC4122, &ulid) {
            let text = String::from_utf8_lossy(&ulid).replace('-', "");
            ulid = hex2bin(&text).unwrap_or_default();
        } else if ulid.len() == 22 && ulid.iter().all(|c| BASE58.contains(c)) {
            ulid = left_pad_zero(binary_util::from_base(&ulid, BASE58), 16);
        }

        if ulid.len() != 16 {
            let z: Vec<u8> = ulid
                .iter()
                .map(|&c| if c == b'z' { b'Z' } else { c })
                .collect();
            if z == NIL.as_bytes() {
                return Self::new_as(Static::Class(UlidClass::Nil), None);
            }
            if z == MAX.as_bytes() {
                return Self::new_as(Static::Class(UlidClass::Max), None);
            }
            return Self::new_as(class, Some(&ulid));
        }

        let base32 = hex_to_base32(&bin2hex(&ulid));
        if base32 == NIL {
            return Self::new_as(Static::Class(UlidClass::Nil), None);
        }
        if base32 == MAX {
            return Self::new_as(Static::Class(UlidClass::Max), None);
        }
        let mut u = Self::new_as(class, Some(NIL.as_bytes()))?;
        u.uid = base32;
        Ok(u)
    }

    /// `$class::fromBinary($uid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`.
    pub fn from_binary(class: Static<'_>, uid: &[u8]) -> Result<Self> {
        if uid.len() != 16 {
            return Err(Error::invalid_argument(
                "Invalid binary uid provided.",
                Some(uid),
            ));
        }
        Self::from_string_as(class, uid)
    }

    /// `$class::fromBase58($uid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`.
    pub fn from_base58(class: Static<'_>, uid: &[u8]) -> Result<Self> {
        if uid.len() != 22 {
            return Err(Error::invalid_argument(
                "Invalid base-58 uid provided.",
                Some(uid),
            ));
        }
        Self::from_string_as(class, uid)
    }

    /// `$class::fromBase32($uid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`.
    pub fn from_base32(class: Static<'_>, uid: &[u8]) -> Result<Self> {
        if uid.len() != 26 {
            return Err(Error::invalid_argument(
                "Invalid base-32 uid provided.",
                Some(uid),
            ));
        }
        Self::from_string_as(class, uid)
    }

    /// `$class::fromRfc4122($uid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`.
    pub fn from_rfc4122(class: Static<'_>, uid: &[u8]) -> Result<Self> {
        if uid.len() != 36 {
            return Err(Error::invalid_argument(
                "Invalid RFC4122 uid provided.",
                Some(uid),
            ));
        }
        Self::from_string_as(class, uid)
    }

    /// `Ulid::generate($time)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("The timestamp must be positive.").
    pub fn generate(time: Option<&DateTimeImmutable>) -> Result<String> {
        generator::ulid(time)
    }

    /// `Ulid::createBoundaries($time)`: the lowest and highest ULIDs of a
    /// millisecond (now for `None`), for range comparisons.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("The timestamp must be positive.").
    pub fn create_boundaries(time: Option<&DateTimeImmutable>) -> Result<[Self; 2]> {
        Self::create_boundaries_as(Static::Class(UlidClass::Ulid), time)
    }

    /// `$class::createBoundaries($time)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("The timestamp must be positive.").
    pub fn create_boundaries_as(
        class: Static<'_>,
        time: Option<&DateTimeImmutable>,
    ) -> Result<[Self; 2]> {
        let [min, max] = generator::ulid_boundaries(time)?;
        Ok([
            Self::from_string_as(class, min.as_bytes())?,
            Self::from_string_as(class, max.as_bytes())?,
        ])
    }

    /// The class.
    pub const fn class(&self) -> UlidClass {
        self.class
    }

    /// The name of the application's subclass of `Ulid`, if any.
    pub fn subclass(&self) -> Option<&str> {
        self.subclass.as_deref()
    }

    /// `$ulid instanceof $class`.
    pub fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let is = |name: &str| name.eq_ignore_ascii_case(class);
        is(AbstractUid::class(self))
            || [
                UlidClass::Ulid.name(),
                "Symfony\\Component\\Uid\\AbstractUid",
                "Symfony\\Component\\Uid\\HashableInterface",
                "Symfony\\Component\\Uid\\TimeBasedUidInterface",
                "Symfony\\Component\\Uid\\TimeOrderedUidInterface",
                "JsonSerializable",
                "Stringable",
            ]
            .into_iter()
            .any(is)
    }

    /// `getDateTime()`.
    ///
    /// # Errors
    ///
    /// A date this port does not read.
    pub fn get_date_time(&self) -> Result<DateTimeImmutable> {
        let time = from_crockford(substr(&self.uid, 0, 10));
        let time = i64::from_str_radix(&base_convert(&time, 32, 16), 16).unwrap_or(0);
        let mut time = time.to_string();
        if time.len() < 4 {
            time = format!("000{time}");
        }
        let split = time.len() - 3;
        let formatted = format!("{}.{}", &time[..split], &time[split..]);
        DateTimeImmutable::create_from_format("U.u", &formatted, None).map_err(|e| {
            Error::not_ported(format!("createFromFormat('U.u', '{formatted}'): {e:?}"))
        })
    }
}

impl AbstractUid for Ulid {
    fn uid(&self) -> &str {
        &self.uid
    }

    fn class(&self) -> &str {
        self.subclass
            .as_deref()
            .unwrap_or_else(|| self.class.name())
    }

    fn to_binary(&self) -> Vec<u8> {
        let ulid = from_crockford(&self.uid);
        let hex = format!(
            "{}{}{}{}{}{}{}",
            zero_pad(&base_convert(substr(&ulid, 0, 2), 32, 16), 2),
            zero_pad(&base_convert(substr(&ulid, 2, 4), 32, 16), 5),
            zero_pad(&base_convert(substr(&ulid, 6, 4), 32, 16), 5),
            zero_pad(&base_convert(substr(&ulid, 10, 4), 32, 16), 5),
            zero_pad(&base_convert(substr(&ulid, 14, 4), 32, 16), 5),
            zero_pad(&base_convert(substr(&ulid, 18, 4), 32, 16), 5),
            zero_pad(&base_convert(substr(&ulid, 22, 4), 32, 16), 5),
        );
        hex2bin(&hex).unwrap_or_default()
    }

    fn to_base32(&self) -> String {
        self.uid.clone()
    }
}

/// `Ulid::transformToBase32($ulid, $format)`: `None` is PHP's false.
fn transform_to_base32(ulid: &[u8], format: i64) -> Option<Vec<u8>> {
    let input = ulid.to_vec();
    let mut ulid = ulid.to_vec();
    let from_base58 =
        ulid.len() == 22 && ulid.iter().all(|c| BASE58.contains(c)) && format & FORMAT_BASE_58 != 0;
    if from_base58 {
        ulid = left_pad_zero(binary_util::from_base(&ulid, BASE58), 16);
    }

    if ulid.len() == 16
        && (format & FORMAT_BINARY != 0 || from_base58 && format & FORMAT_BASE_58 != 0)
    {
        ulid = hex_to_base32(&bin2hex(&ulid)).into_bytes();
    } else if ulid.len() == 36 && matches(&RFC4122, &ulid) && format & FORMAT_RFC_4122 != 0 {
        let hex = String::from_utf8_lossy(&ulid).replace('-', "");
        ulid = hex_to_base32(&bin2hex(&hex2bin(&hex).unwrap_or_default())).into_bytes();
    }

    if input == ulid && format & FORMAT_BASE_32 == 0 {
        return None;
    }
    Some(ulid)
}
