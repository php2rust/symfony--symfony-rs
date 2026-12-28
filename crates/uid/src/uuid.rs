//! Port of Symfony\Component\Uid\Uuid.php and its subclasses (`NilUuid`,
//! `MaxUuid`, `UuidV1`, `UuidV3`, `UuidV4`, `UuidV5`, `UuidV6`, `UuidV7`, `UuidV8`).
//!
//! One Rust type holds all of them: [`Uuid::class`] says which PHP class
//! an object is, and a `static::` call names it with a [`UuidClass`]
//! (and the name of an application's subclass of `Uuid`, see
//! [`Uuid::from_string_as`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Uuid.php NilUuid.php MaxUuid.php UuidV1.php UuidV3.php UuidV4.php UuidV5.php UuidV6.php UuidV7.php UuidV8.php

use std::sync::LazyLock;

use md5::Digest as _;
use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::regex::Pcre;

use crate::abstract_uid::{AbstractUid, bin2hex, hex_to_rfc4122, hex2bin, substr};
use crate::binary_util::{self, BASE58};
use crate::exception::{Error, Result};
use crate::generator;
use crate::ulid::{Ulid, UlidClass};

/// `Uuid::NAMESPACE_DNS`.
pub const NAMESPACE_DNS: &str = "6ba7b810-9dad-11d1-80b4-00c04fd430c8";
/// `Uuid::NAMESPACE_URL`.
pub const NAMESPACE_URL: &str = "6ba7b811-9dad-11d1-80b4-00c04fd430c8";
/// `Uuid::NAMESPACE_OID`.
pub const NAMESPACE_OID: &str = "6ba7b812-9dad-11d1-80b4-00c04fd430c8";
/// `Uuid::NAMESPACE_X500`.
pub const NAMESPACE_X500: &str = "6ba7b814-9dad-11d1-80b4-00c04fd430c8";

/// `Uuid::FORMAT_BINARY`.
pub const FORMAT_BINARY: i64 = 1;
/// `Uuid::FORMAT_BASE_32`.
pub const FORMAT_BASE_32: i64 = 1 << 1;
/// `Uuid::FORMAT_BASE_58`.
pub const FORMAT_BASE_58: i64 = 1 << 2;
/// `Uuid::FORMAT_RFC_4122`.
pub const FORMAT_RFC_4122: i64 = 1 << 3;
/// `Uuid::FORMAT_RFC_9562`.
pub const FORMAT_RFC_9562: i64 = FORMAT_RFC_4122;
/// `Uuid::FORMAT_ALL`.
pub const FORMAT_ALL: i64 = -1;

/// `Uuid::NIL`.
pub(crate) const NIL: &str = "00000000-0000-0000-0000-000000000000";
/// `Uuid::MAX`.
pub(crate) const MAX: &str = "ffffffff-ffff-ffff-ffff-ffffffffffff";

/// `{^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$}Di`.
pub(crate) static RFC4122: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(br"{^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$}Di").ok());

/// `{^[0-9a-f]{8}(?:-[0-9a-f]{4}){2}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$}Di`.
static VALID: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(br"{^[0-9a-f]{8}(?:-[0-9a-f]{4}){2}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$}Di").ok()
});

pub(crate) fn matches(pattern: &LazyLock<Option<Pcre>>, subject: &[u8]) -> bool {
    pattern
        .as_ref()
        .is_some_and(|p| p.is_match(subject).unwrap_or(false))
}

/// The PHP class of a UUID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UuidClass {
    /// `Uuid`.
    Uuid,
    /// `NilUuid`.
    Nil,
    /// `MaxUuid`.
    Max,
    /// `UuidV1`.
    V1,
    /// `UuidV3`.
    V3,
    /// `UuidV4`.
    V4,
    /// `UuidV5`.
    V5,
    /// `UuidV6`.
    V6,
    /// `UuidV7`.
    V7,
    /// `UuidV8`.
    V8,
}

impl UuidClass {
    /// The class name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Uuid => "Symfony\\Component\\Uid\\Uuid",
            Self::Nil => "Symfony\\Component\\Uid\\NilUuid",
            Self::Max => "Symfony\\Component\\Uid\\MaxUuid",
            Self::V1 => "Symfony\\Component\\Uid\\UuidV1",
            Self::V3 => "Symfony\\Component\\Uid\\UuidV3",
            Self::V4 => "Symfony\\Component\\Uid\\UuidV4",
            Self::V5 => "Symfony\\Component\\Uid\\UuidV5",
            Self::V6 => "Symfony\\Component\\Uid\\UuidV6",
            Self::V7 => "Symfony\\Component\\Uid\\UuidV7",
            Self::V8 => "Symfony\\Component\\Uid\\UuidV8",
        }
    }

    /// `static::TYPE`.
    pub const fn type_(self) -> i64 {
        match self {
            Self::Uuid => 0,
            Self::Nil | Self::Max => -1,
            Self::V1 => 1,
            Self::V3 => 3,
            Self::V4 => 4,
            Self::V5 => 5,
            Self::V6 => 6,
            Self::V7 => 7,
            Self::V8 => 8,
        }
    }

    /// The class of a version digit (`(int) $uuid[14]`), for
    /// `Uuid::fromString()`.
    const fn of_version(version: i64) -> Self {
        match version {
            1 => Self::V1,
            3 => Self::V3,
            4 => Self::V4,
            5 => Self::V5,
            6 => Self::V6,
            7 => Self::V7,
            8 => Self::V8,
            _ => Self::Uuid,
        }
    }

    /// Whether the class implements `TimeBasedUidInterface`.
    pub const fn is_time_based(self) -> bool {
        matches!(self, Self::V1 | Self::V6 | Self::V7)
    }
}

/// A class `static::` names: one of this component's, or an
/// application's subclass of `Uuid` (its name; `TYPE` 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Static<'a> {
    /// A class of this component.
    Class(UuidClass),
    /// A subclass of `Uuid` itself.
    Subclass(&'a str),
    /// A subclass of another class of this component (`class
    /// TestCustomUid extends UuidV1`): its `TYPE` and constructor are
    /// the parent's.
    SubclassOf(UuidClass, &'a str),
}

impl Static<'_> {
    const fn base(self) -> UuidClass {
        match self {
            Self::Class(class) => class,
            Self::Subclass(_) => UuidClass::Uuid,
            Self::SubclassOf(parent, _) => parent,
        }
    }
}

/// A UUID object.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Uuid {
    class: UuidClass,
    subclass: Option<String>,
    uid: String,
}

/// `(int) $uuid[14]`: a hex letter reads as 0.
fn version_digit(uuid: &str) -> i64 {
    uuid.as_bytes()
        .get(14)
        .and_then(|&c| char::from(c).to_digit(10))
        .map_or(0, i64::from)
}

fn invalid(class: UuidClass, uuid: &str) -> Error {
    let suffix = match class.type_() {
        0 => String::new(),
        t => format!("v{t}"),
    };
    Error::invalid_argument(format!("Invalid UUID{suffix}."), Some(uuid.as_bytes()))
}

impl Uuid {
    /// `new static($uuid, $checkVariant)` (`Uuid::__construct()`).
    fn construct(class: Static<'_>, uuid: &str, check_variant: bool) -> Result<Self> {
        let base = class.base();
        let ty = matches(&RFC4122, uuid.as_bytes()).then(|| version_digit(uuid));
        let valid = ty.is_some_and(|ty| match base.type_() {
            0 => true,
            t => t == ty,
        });
        if !valid {
            return Err(invalid(base, uuid));
        }

        let lowered = uuid.to_ascii_lowercase();
        if check_variant && !matches!(lowered.as_bytes()[19], b'8' | b'9' | b'a' | b'b') {
            return Err(invalid(base, uuid));
        }
        Ok(Self {
            class: base,
            subclass: match class {
                Static::Subclass(name) | Static::SubclassOf(_, name) => Some(name.to_owned()),
                Static::Class(_) => None,
            },
            uid: lowered,
        })
    }

    /// `new Uuid($uuid, $checkVariant)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("Invalid UUID.").
    pub fn new(uuid: &str, check_variant: bool) -> Result<Self> {
        Self::construct(Static::Class(UuidClass::Uuid), uuid, check_variant)
    }

    /// `new $class($uuid)` for a class of this component: `None` makes a
    /// new UUID (`UuidV1`, `UuidV4`, `UuidV6`, `UuidV7`), `NilUuid` and
    /// `MaxUuid` take no argument.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("Invalid `UUIDvN`."); a missing value
    /// for `UuidV3`, `UuidV5`, `UuidV8` or `Uuid` is PHP's
    /// `ArgumentCountError`, refused here as `NotPorted`.
    pub fn new_of(class: UuidClass, uuid: Option<&str>) -> Result<Self> {
        let simple = |uid: String| Self {
            class,
            subclass: None,
            uid,
        };
        match (class, uuid) {
            (UuidClass::Nil, _) => Ok(simple(NIL.to_owned())),
            (UuidClass::Max, _) => Ok(simple(MAX.to_owned())),
            (UuidClass::V1, None) => Ok(simple(generator::v1(None, None)?)),
            (UuidClass::V4, None) => Ok(simple(generator::v4())),
            (UuidClass::V6, None) => Ok(simple(generator::v6(None, None)?)),
            (UuidClass::V7, None) => Ok(simple(generator::v7(None)?)),
            (UuidClass::Uuid, Some(uuid)) => Self::new(uuid, false),
            (_, Some(uuid)) => Self::construct(Static::Class(class), uuid, true),
            (_, None) => Err(Error::not_ported(format!(
                "Too few arguments to function {}::__construct()",
                class.name()
            ))),
        }
    }

    /// `Uuid::fromString($uuid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`.
    pub fn from_string(uuid: &[u8]) -> Result<Self> {
        Self::from_string_as(Static::Class(UuidClass::Uuid), uuid)
    }

    /// `$class::fromString($uuid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`.
    pub fn from_string_as(class: Static<'_>, uuid: &[u8]) -> Result<Self> {
        let uuid = transform_to_rfc9562(uuid, FORMAT_ALL).unwrap_or_default();
        let uuid_text = String::from_utf8_lossy(&uuid).into_owned();

        if class != Static::Class(UuidClass::Uuid) || uuid.len() != 36 {
            return match class {
                Static::Class(c) => Self::new_of(c, Some(&uuid_text)),
                Static::Subclass(_) | Static::SubclassOf(UuidClass::Uuid, _) => {
                    Self::construct(class, &uuid_text, false)
                }
                // `NilUuid::__construct()` and `MaxUuid::__construct()`
                // take no argument: PHP drops the extra one.
                Static::SubclassOf(parent @ (UuidClass::Nil | UuidClass::Max), name) => {
                    Self::new_of(parent, None).map(|uuid| Self {
                        subclass: Some(name.to_owned()),
                        ..uuid
                    })
                }
                // The versioned constructors call
                // `parent::__construct($uuid, true)`.
                Static::SubclassOf(_, _) => Self::construct(class, &uuid_text, true),
            };
        }

        if uuid_text == NIL {
            return Self::new_of(UuidClass::Nil, None);
        }
        let uuid_text = uuid_text.replace('F', "f");
        if uuid_text == MAX {
            return Self::new_of(UuidClass::Max, None);
        }

        if !matches!(
            uuid_text.as_bytes()[19],
            b'8' | b'9' | b'a' | b'b' | b'A' | b'B'
        ) {
            return Self::new(&uuid_text, false);
        }

        match UuidClass::of_version(version_digit(&uuid_text)) {
            UuidClass::Uuid => Self::new(&uuid_text, false),
            c => Self::new_of(c, Some(&uuid_text)),
        }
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

    /// `Uuid::v1()`.
    pub fn v1() -> Self {
        Self {
            class: UuidClass::V1,
            subclass: None,
            uid: generator::v1(None, None).unwrap_or_else(|_| NIL.to_owned()),
        }
    }

    /// `Uuid::v3($namespace, $name)`.
    pub fn v3(namespace: &Self, name: &[u8]) -> Self {
        let mut input = namespace_bytes(namespace);
        input.extend_from_slice(name);
        let digest = md5::Md5::digest(&input);
        Self {
            class: UuidClass::V3,
            subclass: None,
            uid: format_uuid(&digest, '3'),
        }
    }

    /// `Uuid::v4()`.
    pub fn v4() -> Self {
        Self {
            class: UuidClass::V4,
            subclass: None,
            uid: generator::v4(),
        }
    }

    /// `Uuid::v5($namespace, $name)`.
    pub fn v5(namespace: &Self, name: &[u8]) -> Self {
        let mut input = namespace_bytes(namespace);
        input.extend_from_slice(name);
        let digest = sha1::Sha1::digest(&input);
        Self {
            class: UuidClass::V5,
            subclass: None,
            uid: format_uuid(&digest[..16], '5'),
        }
    }

    /// `Uuid::v6()`.
    ///
    /// # Errors
    ///
    /// None in practice: the clock is after 1582.
    pub fn v6() -> Result<Self> {
        Self::new_of(UuidClass::V6, None)
    }

    /// `Uuid::v7()`.
    ///
    /// # Errors
    ///
    /// None in practice: the clock is after 1970.
    pub fn v7() -> Result<Self> {
        Self::new_of(UuidClass::V7, None)
    }

    /// `Uuid::v8($uuid)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("Invalid `UUIDv8`.").
    pub fn v8(uuid: &str) -> Result<Self> {
        Self::new_of(UuidClass::V8, Some(uuid))
    }

    /// `UuidV1::generate($time, $node)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a date before 1582-10-15.
    pub fn generate_v1(time: Option<&DateTimeImmutable>, node: Option<&Self>) -> Result<String> {
        generator::v1(time, node)
    }

    /// `UuidV6::generate($time, $node)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a date before 1582-10-15.
    pub fn generate_v6(time: Option<&DateTimeImmutable>, node: Option<&Self>) -> Result<String> {
        generator::v6(time, node)
    }

    /// `UuidV7::generate($time)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("The timestamp must be positive.").
    pub fn generate_v7(time: Option<&DateTimeImmutable>) -> Result<String> {
        generator::v7(time)
    }

    /// `UuidV6::createBoundaries($time)`: the lowest and highest UUIDs of a
    /// clock tick of 100 nanoseconds (now for `None`), for range comparisons.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a date before 1582-10-15.
    pub fn create_v6_boundaries(time: Option<&DateTimeImmutable>) -> Result<[Self; 2]> {
        let [min, max] = generator::v6_boundaries(time)?;
        Ok([
            Self::new_of(UuidClass::V6, Some(&min))?,
            Self::new_of(UuidClass::V6, Some(&max))?,
        ])
    }

    /// `UuidV7::createBoundaries($time)`: the lowest and highest UUIDs of a
    /// millisecond (now for `None`), for range comparisons.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("The timestamp must be positive.").
    pub fn create_v7_boundaries(time: Option<&DateTimeImmutable>) -> Result<[Self; 2]> {
        let [min, max] = generator::v7_boundaries(time)?;
        Ok([
            Self::new_of(UuidClass::V7, Some(&min))?,
            Self::new_of(UuidClass::V7, Some(&max))?,
        ])
    }

    /// `Uuid::isValid($uuid, $format)`.
    pub fn is_valid(uuid: &[u8], format: i64) -> bool {
        Self::is_valid_as(Static::Class(UuidClass::Uuid), uuid, format)
    }

    /// `$class::isValid($uuid, $format)`.
    pub fn is_valid_as(class: Static<'_>, uuid: &[u8], format: i64) -> bool {
        if uuid.len() == 36 && format & FORMAT_RFC_9562 == 0 {
            return false;
        }
        let Some(uuid) = transform_to_rfc9562(uuid, format) else {
            return false;
        };
        let is_uuid = class == Static::Class(UuidClass::Uuid);
        if uuid == NIL.as_bytes() && (is_uuid || class == Static::Class(UuidClass::Nil)) {
            return true;
        }
        let lowered: Vec<u8> = uuid
            .iter()
            .map(|&c| if c == b'F' { b'f' } else { c })
            .collect();
        if lowered == MAX.as_bytes() && (is_uuid || class == Static::Class(UuidClass::Max)) {
            return true;
        }
        if !matches(&VALID, &uuid) {
            return false;
        }
        is_uuid || class.base().type_() == version_digit(&String::from_utf8_lossy(&uuid))
    }

    /// The class.
    pub const fn class(&self) -> UuidClass {
        self.class
    }

    /// The name of the application's subclass of `Uuid` this object is
    /// of, if any.
    pub fn subclass(&self) -> Option<&str> {
        self.subclass.as_deref()
    }

    /// `$uuid instanceof $class`.
    pub fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        let is = |name: &str| name.eq_ignore_ascii_case(class);
        is(AbstractUid::class(self))
            || is(self.class.name())
            || is(UuidClass::Uuid.name())
            || is("Symfony\\Component\\Uid\\AbstractUid")
            || is("Symfony\\Component\\Uid\\HashableInterface")
            || is("JsonSerializable")
            || is("Stringable")
            || (self.class.is_time_based() && is("Symfony\\Component\\Uid\\TimeBasedUidInterface"))
            || (matches!(self.class, UuidClass::V6 | UuidClass::V7)
                && is("Symfony\\Component\\Uid\\TimeOrderedUidInterface"))
    }

    /// `getDateTime()` of a `UuidV1`, `UuidV6` or `UuidV7`; `None` for
    /// another class (which has no such method).
    ///
    /// # Errors
    ///
    /// A date this port does not read.
    pub fn get_date_time(&self) -> Option<Result<DateTimeImmutable>> {
        let uid = &self.uid;
        Some(match self.class {
            UuidClass::V1 => binary_util::hex_to_date_time(&format!(
                "0{}{}{}",
                substr(uid, 15, 3),
                substr(uid, 9, 4),
                substr(uid, 0, 8)
            )),
            UuidClass::V6 => binary_util::hex_to_date_time(&format!(
                "0{}{}{}",
                substr(uid, 0, 8),
                substr(uid, 9, 4),
                substr(uid, 15, 3)
            )),
            UuidClass::V7 => v7_date_time(uid),
            _ => return None,
        })
    }

    /// `getNode()` of a `UuidV1` or `UuidV6`.
    pub fn get_node(&self) -> Option<&str> {
        match self.class {
            UuidClass::V1 => Some(&self.uid[self.uid.len() - 12..]),
            UuidClass::V6 => Some(&self.uid[24..]),
            _ => None,
        }
    }

    /// `toV6()` of a `UuidV1`.
    pub fn to_v6(&self) -> Option<Self> {
        if self.class != UuidClass::V1 {
            return None;
        }
        Some(Self {
            class: UuidClass::V6,
            subclass: None,
            uid: v1_to_v6(&self.uid),
        })
    }

    /// `toV7()` of a `UuidV1` or `UuidV6`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a timestamp before the Unix epoch.
    pub fn to_v7(&self) -> Option<Result<Self>> {
        match self.class {
            UuidClass::V1 => self.to_v6().and_then(|v6| v6.to_v7()),
            UuidClass::V6 => Some(
                v6_to_v7(&self.uid)
                    .and_then(|uid| Self::construct(Static::Class(UuidClass::V7), &uid, true)),
            ),
            _ => None,
        }
    }
}

impl AbstractUid for Uuid {
    fn uid(&self) -> &str {
        &self.uid
    }

    fn class(&self) -> &str {
        self.subclass
            .as_deref()
            .unwrap_or_else(|| self.class.name())
    }

    fn to_binary(&self) -> Vec<u8> {
        hex2bin(&self.uid.replace('-', "")).unwrap_or_default()
    }

    fn to_rfc4122(&self) -> String {
        self.uid.clone()
    }
}

/// `hex2bin(str_replace('-', '', $namespace->uid))`.
fn namespace_bytes(namespace: &Uuid) -> Vec<u8> {
    hex2bin(&namespace.uid.replace('-', "")).unwrap_or_default()
}

/// `Uuid::format($uuid, '-'.$version)`: 16 bytes as a UUID of a version
/// with the RFC variant.
fn format_uuid(bytes: &[u8], version: char) -> String {
    let mut bytes = bytes[..16].to_vec();
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex = bin2hex(&bytes);
    format!(
        "{}-{}-{version}{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[13..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// `Uuid::transformToRfc9562($uuid, $format)`: `None` is PHP's false.
pub(crate) fn transform_to_rfc9562(uuid: &[u8], format: i64) -> Option<Vec<u8>> {
    let input = uuid.to_vec();
    let mut uuid = uuid.to_vec();
    let from_base58 =
        uuid.len() == 22 && uuid.iter().all(|c| BASE58.contains(c)) && format & FORMAT_BASE_58 != 0;
    if from_base58 {
        uuid = left_pad_zero(binary_util::from_base(&uuid, BASE58), 16);
    }

    if uuid.len() == 16 && format & FORMAT_BINARY != 0
        || from_base58 && format & FORMAT_BASE_58 != 0
    {
        uuid = hex_to_rfc4122(&bin2hex(&uuid)).into_bytes();
    } else if uuid.len() == 26
        && Ulid::is_valid(&uuid, crate::ulid::FORMAT_BASE_32)
        && format & FORMAT_BASE_32 != 0
    {
        let base32 = Ulid::unchecked(
            UlidClass::Nil,
            String::from_utf8_lossy(&uuid).to_ascii_uppercase(),
        );
        uuid = base32.to_rfc4122().into_bytes();
    }

    if input == uuid && format & FORMAT_RFC_9562 == 0 {
        // input format doesn't match the input string
        return None;
    }
    Some(uuid)
}

/// `str_pad($bytes, $length, "\0", STR_PAD_LEFT)`.
pub(crate) fn left_pad_zero(bytes: Vec<u8>, length: usize) -> Vec<u8> {
    if bytes.len() >= length {
        return bytes;
    }
    let mut padded = vec![0; length - bytes.len()];
    padded.extend_from_slice(&bytes);
    padded
}

/// `UuidV7::getDateTime()`.
fn v7_date_time(uid: &str) -> Result<DateTimeImmutable> {
    let ms = i64::from_str_radix(&format!("{}{}", substr(uid, 0, 8), substr(uid, 9, 4)), 16)
        .unwrap_or(0);
    let mut time = ms.to_string();
    if time.len() < 4 {
        time = format!("000{time}");
    }
    let rand_a = i64::from_str_radix(substr(uid, 14, 4), 16).unwrap_or(0);
    let sub_ms = 1000 + (rand_a >> 2 & 0x3ff);
    time.push_str(&sub_ms.to_string()[1..]);
    let split = time.len() - 6;
    let formatted = format!("{}.{}", &time[..split], &time[split..]);
    DateTimeImmutable::create_from_format("U.u", &formatted, None)
        .map_err(|e| Error::not_ported(format!("createFromFormat('U.u', '{formatted}'): {e:?}")))
}

/// `UuidV1::toV6()`.
fn v1_to_v6(uuid: &str) -> String {
    format!(
        "{}{}{}-{}-6{}{}{}",
        substr(uuid, 15, 3),
        substr(uuid, 9, 4),
        substr(uuid, 0, 1),
        substr(uuid, 1, 4),
        substr(uuid, 5, 3),
        substr(uuid, 18, 6),
        substr(uuid, 24, 12)
    )
}

/// `UuidV6::toV7()`.
fn v6_to_v7(uuid: &str) -> Result<String> {
    let mut uuid = uuid.as_bytes().to_vec();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let s = text(&uuid);
    let time = binary_util::hex_to_numeric_string(&format!(
        "0{}{}{}",
        substr(&s, 0, 8),
        substr(&s, 9, 4),
        substr(&s, 15, 3)
    ));
    if time.starts_with('-') {
        return Err(Error::invalid_argument(
            "Cannot convert UUID to v7: its timestamp is before the Unix epoch.",
            None,
        ));
    }
    let ms = if time.len() > 4 {
        &time[..time.len() - 4]
    } else {
        "0"
    };
    let extra = 10_000 * i64::from_str_radix(substr(&s, 20, 3), 16).unwrap_or(0)
        + time[time.len() - 4..].parse::<i64>().unwrap_or(0);
    let mut time_hex = format!("{extra:x}");
    if time_hex.len() > 6 {
        let digit = i64::from_str_radix(&text(&uuid[29..30]), 16).unwrap_or(0)
            ^ i64::from_str_radix(&time_hex[..1], 16).unwrap_or(0);
        uuid[29] = format!("{digit:x}").as_bytes()[0];
        time_hex = time_hex[1..].to_owned();
    }
    let s = text(&uuid);
    let ms: i64 = ms.parse().unwrap_or(0);
    let v7 = format!(
        "{:0>12}-7{}-{}{}-{}{:0>6}",
        format!("{ms:x}"),
        substr(&s, 30, 3),
        substr(&s, 19, 1),
        substr(&s, 33, 3),
        substr(&s, 24, 6),
        time_hex
    );
    Ok(format!("{}-{}", &v7[..8], &v7[8..]))
}
