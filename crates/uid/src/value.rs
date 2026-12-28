//! A symfony/uid object as a PHP value ([`UidValue`]): its class,
//! `protected $uid`, the string conversions, `jsonSerialize()`, the
//! `to*()` methods and `getDateTime()` of a time-based uid (var-dumper's
//! `SymfonyCaster`), for the value resolvers that give uids (console's and
//! http-kernel's `UidValueResolver`).
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};

use crate::{AbstractUid, Ulid, Uuid};

/// A uid: a UUID or a ULID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uid {
    /// A `Uuid` (or a subclass).
    Uuid(Uuid),
    /// A `Ulid` (or a subclass).
    Ulid(Ulid),
}

impl Uid {
    /// The uid as symfony/uid's `AbstractUid`.
    pub fn as_abstract(&self) -> &dyn AbstractUid {
        match self {
            Self::Uuid(uuid) => uuid,
            Self::Ulid(ulid) => ulid,
        }
    }
}

/// A uid object as a PHP value: its class, `protected $uid`, the string
/// conversions, `jsonSerialize()` and the `to*()` methods.
#[derive(Debug, Clone)]
pub struct UidValue {
    uid: Uid,
}

impl UidValue {
    /// The uid as a value.
    pub fn value(uid: Uid) -> Value {
        Value::new_object(Self { uid })
    }

    /// The uid of a value that holds a `UidValue`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Uid> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(object.uid.clone())
    }
}

impl UidValue {
    /// `getDateTime()` of a `TimeBasedUidInterface` uid; `None` for
    /// another class (which has no such method).
    fn date_time(
        &self,
    ) -> Option<crate::exception::Result<php2rs_compatibility_tools::date::DateTimeImmutable>> {
        match &self.uid {
            Uid::Uuid(uuid) => uuid.get_date_time(),
            Uid::Ulid(ulid) => Some(ulid.get_date_time()),
        }
    }
}

impl PhpObject for UidValue {
    fn class(&self) -> &str {
        self.uid.as_abstract().class()
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("\0*\0uid", Value::from(self.uid.as_abstract().uid()));
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.uid.as_abstract().to_string()))
    }

    fn is_stringable(&self) -> bool {
        true
    }

    fn json_serialize(&self) -> Option<Result<Value, Thrown>> {
        Some(Ok(Value::from(self.uid.as_abstract().to_string())))
    }

    fn instance_of(&self, class: &str) -> bool {
        match &self.uid {
            Uid::Uuid(uuid) => uuid.instance_of(class),
            Uid::Ulid(ulid) => ulid.instance_of(class),
        }
    }

    fn methods(&self) -> Vec<String> {
        let mut methods = [
            "toBinary",
            "toBase58",
            "toBase32",
            "toRfc4122",
            "toRfc9562",
            "toHex",
            "hash",
            "toString",
            "__toString",
            "jsonSerialize",
        ]
        .map(str::to_owned)
        .to_vec();
        if self.date_time().is_some() {
            methods.push("getDateTime".to_owned());
        }
        methods
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let uid = self.uid.as_abstract();
        let value = match name.to_ascii_lowercase().as_str() {
            "tobinary" => Value::String(PhpString::from(uid.to_binary())),
            "tobase58" => Value::from(uid.to_base58()),
            "tobase32" => Value::from(uid.to_base32()),
            "torfc4122" | "torfc9562" => Value::from(uid.to_rfc4122()),
            "tohex" => Value::from(uid.to_hex()),
            "hash" | "tostring" | "__tostring" | "jsonserialize" => Value::from(uid.to_string()),
            "getdatetime" => {
                return self.date_time().map(|date| {
                    date.map(Value::new_object)
                        .map_err(|e| Thrown::new(e.class().name(), e.message(), 0))
                });
            }
            _ => return None,
        };
        Some(Ok(value))
    }
}
