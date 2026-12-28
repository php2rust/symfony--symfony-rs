//! symfony/uid objects as PHP values, for `UidNormalizer` (feature
//! `uid`): a [`UidObject`] holds a `Uuid` or a `Ulid` of the
//! `symfony-uid` crate, and [`declare_classes`] puts the component's
//! classes in the class table with their `fromString()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_uid::{AbstractUid, Ulid, UlidClass, Uuid, UuidClass, ulid, uuid};

use crate::normalizer::uid_normalizer::ABSTRACT_UID;
use crate::php;

/// The UUID classes of the component.
const UUID_CLASSES: [UuidClass; 10] = [
    UuidClass::Uuid,
    UuidClass::Nil,
    UuidClass::Max,
    UuidClass::V1,
    UuidClass::V3,
    UuidClass::V4,
    UuidClass::V5,
    UuidClass::V6,
    UuidClass::V7,
    UuidClass::V8,
];

/// The ULID classes of the component.
const ULID_CLASSES: [UlidClass; 3] = [UlidClass::Ulid, UlidClass::Nil, UlidClass::Max];

/// `Symfony\Component\Uid\HashableInterface`.
const HASHABLE: &str = "Symfony\\Component\\Uid\\HashableInterface";

/// `Symfony\Component\Uid\TimeBasedUidInterface`.
const TIME_BASED: &str = "Symfony\\Component\\Uid\\TimeBasedUidInterface";

/// A uid: a UUID or a ULID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uid {
    /// A `Uuid` (or a subclass).
    Uuid(Uuid),
    /// A `Ulid` (or a subclass).
    Ulid(Ulid),
}

impl Uid {
    fn as_abstract(&self) -> &dyn AbstractUid {
        match self {
            Self::Uuid(uuid) => uuid,
            Self::Ulid(ulid) => ulid,
        }
    }
}

/// A uid object as a PHP value.
#[derive(Debug, Clone)]
pub struct UidObject {
    uid: Uid,
}

impl UidObject {
    /// The uid as a value.
    pub fn value(uid: Uid) -> Value {
        Value::new_object(Self { uid })
    }

    /// The uid of a value that holds a `UidObject`.
    #[must_use]
    pub fn of(value: &Value) -> Option<Uid> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(object.uid.clone())
    }

    /// The uid.
    pub const fn uid(&self) -> &Uid {
        &self.uid
    }
}

impl PhpObject for UidObject {
    fn class(&self) -> &str {
        self.uid.as_abstract().class()
    }

    fn properties(&self) -> PhpArray {
        // `protected string $uid`.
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
        let class = class.trim_start_matches('\\');
        let own = match &self.uid {
            Uid::Uuid(uuid) => uuid.instance_of(class),
            Uid::Ulid(ulid) => ulid.instance_of(class),
        };
        own || class_table::is_a(self.class(), class)
    }

    fn methods(&self) -> Vec<String> {
        [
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
        .to_vec()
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
            _ => return None,
        };
        Some(Ok(value))
    }
}

/// A uid error as the PHP exception.
fn thrown(error: &symfony_uid::Error) -> Thrown {
    Thrown::new(error.class().name(), error.message(), 0)
}

/// The `string $name` argument of `$class::fromString()`.
fn string_argument(class: &str, name: &str, arguments: &[Value]) -> Result<Vec<u8>, Thrown> {
    match arguments.first() {
        Some(Value::String(s)) => Ok(s.as_bytes().to_vec()),
        other => Err(Thrown::new(
            "TypeError",
            format!(
                "{class}::fromString(): Argument #1 (${name}) must be of type string, {} given",
                other.map_or_else(|| "null".to_owned(), Value::debug_type)
            ),
            0,
        )),
    }
}

/// Declares the classes of symfony/uid (once) and registers their
/// `fromString()`.
pub fn declare_classes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        class_table::declare_interface(HASHABLE, &[]);
        class_table::declare_interface(TIME_BASED, &[]);
        for exception in [
            symfony_uid::exception::Class::InvalidArgument,
            symfony_uid::exception::Class::Logic,
        ] {
            let ancestry = exception.ancestry();
            class_table::declare_class(ClassInfo::new(ancestry[0]).extends_name(ancestry[1]));
        }
        declare_abstract(
            ClassInfo::new(ABSTRACT_UID)
                .implements("JsonSerializable")
                .implements("Stringable")
                .implements(HASHABLE),
        );
        php::register_static_method(
            ABSTRACT_UID,
            "fromString",
            Arc::new(|_: &[Value]| {
                Err(Thrown::new(
                    "Error",
                    format!("Cannot call abstract method {ABSTRACT_UID}::fromString()"),
                    0,
                ))
            }),
        );
        for class in UUID_CLASSES {
            let mut info = ClassInfo::new(class.name());
            info = if class == UuidClass::Uuid {
                info.extends_name(ABSTRACT_UID)
            } else {
                info.extends_name(UuidClass::Uuid.name())
            };
            if class.is_time_based() {
                info = info.implements(TIME_BASED);
            }
            class_table::declare_class(info);
            php::register_static_method(
                class.name(),
                "fromString",
                Arc::new(move |arguments: &[Value]| {
                    let text = string_argument(class.name(), "uuid", arguments)?;
                    Uuid::from_string_as(uuid::Static::Class(class), &text)
                        .map(|uuid| UidObject::value(Uid::Uuid(uuid)))
                        .map_err(|e| thrown(&e))
                }),
            );
        }
        for class in ULID_CLASSES {
            let mut info = ClassInfo::new(class.name());
            info = if class == UlidClass::Ulid {
                info.extends_name(ABSTRACT_UID).implements(TIME_BASED)
            } else {
                info.extends_name(UlidClass::Ulid.name())
            };
            class_table::declare_class(info);
            php::register_static_method(
                class.name(),
                "fromString",
                Arc::new(move |arguments: &[Value]| {
                    let text = string_argument(class.name(), "ulid", arguments)?;
                    Ulid::from_string_as(ulid::Static::Class(class), &text)
                        .map(|ulid| UidObject::value(Uid::Ulid(ulid)))
                        .map_err(|e| thrown(&e))
                }),
            );
        }
    });
}

/// Declares an abstract class.
fn declare_abstract(info: ClassInfo) {
    class_table::declare_with_source(
        info,
        ClassKind::Class,
        ClassSource {
            is_abstract: true,
            ..ClassSource::default()
        },
    );
}

/// The component class an application's uid class extends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parent {
    /// `extends Uuid`.
    Uuid,
    /// `extends Ulid`.
    Ulid,
}

/// Declares an application's subclass of `Uuid` or `Ulid` (abstract or
/// not) and registers its `fromString()`: `new static(...)` of an
/// abstract class is PHP's `Error`.
pub fn declare_subclass(class: &str, parent: Parent, is_abstract: bool) {
    declare_classes();
    let parent_name = match parent {
        Parent::Uuid => UuidClass::Uuid.name(),
        Parent::Ulid => UlidClass::Ulid.name(),
    };
    let info = ClassInfo::new(class).extends_name(parent_name);
    if is_abstract {
        declare_abstract(info);
    } else {
        class_table::declare_class(info);
    }
    let name = class.to_owned();
    php::register_static_method(
        class,
        "fromString",
        Arc::new(move |arguments: &[Value]| {
            let argument = match parent {
                Parent::Uuid => "uuid",
                Parent::Ulid => "ulid",
            };
            let text = string_argument(&name, argument, arguments)?;
            if is_abstract {
                return Err(Thrown::new(
                    "Error",
                    format!("Cannot instantiate abstract class {name}"),
                    0,
                ));
            }
            match parent {
                Parent::Uuid => Uuid::from_string_as(uuid::Static::Subclass(&name), &text)
                    .map(|uuid| UidObject::value(Uid::Uuid(uuid))),
                Parent::Ulid => Ulid::from_string_as(ulid::Static::Subclass(&name), &text)
                    .map(|ulid| UidObject::value(Uid::Ulid(ulid))),
            }
            .map_err(|e| thrown(&e))
        }),
    );
}
