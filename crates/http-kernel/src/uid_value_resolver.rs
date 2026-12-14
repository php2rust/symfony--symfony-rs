//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\UidValueResolver.php:
//! a symfony/uid object from a string request attribute, for an argument
//! typed with a subclass of `AbstractUid`; a 404 when the string is not a
//! valid uid of that class.
//!
//! PHP knows every class by name. Here the component's own classes
//! (`Uuid`, `UuidV1` ... `UuidV8`, `NilUuid`, `MaxUuid`, `Ulid`,
//! `NilUlid`, `MaxUlid`) are known, and an application's subclass of one
//! of them is read from the `DependencyInjection` class registry the
//! resolver is given ([`UidValueResolver::with_classes`]): its parent
//! chain names the component class whose `fromString()` it inherits.
//! The uids are [`UidValue`] objects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/UidValueResolver.php

use std::sync::Arc;

use php_value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_uid::{AbstractUid, Ulid, UlidClass, Uuid, UuidClass, ulid, uuid};

use crate::argument_resolver::ValueResolverInterface;
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};

/// `Symfony\Component\Uid\AbstractUid`.
pub const ABSTRACT_UID: &str = "Symfony\\Component\\Uid\\AbstractUid";

/// The UUID classes of symfony/uid.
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

/// The ULID classes of symfony/uid.
const ULID_CLASSES: [UlidClass; 3] = [UlidClass::Ulid, UlidClass::Nil, UlidClass::Max];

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

/// The component class a uid class is or extends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    /// `AbstractUid` itself.
    Abstract,
    Uuid(UuidClass),
    Ulid(UlidClass),
}

/// The component class named `name`, if it is one.
fn component_class(name: &str) -> Option<Base> {
    let is = |class: &str| class.eq_ignore_ascii_case(name);
    if is(ABSTRACT_UID) {
        return Some(Base::Abstract);
    }
    UUID_CLASSES
        .into_iter()
        .find(|c| is(c.name()))
        .map(Base::Uuid)
        .or_else(|| {
            ULID_CLASSES
                .into_iter()
                .find(|c| is(c.name()))
                .map(Base::Ulid)
        })
}

/// A class `UidValueResolver` resolves: a component class or an
/// application's subclass of one.
pub(crate) struct UidClass {
    /// The class name as the argument type gives it, or the registry's.
    name: String,
    base: Base,
    origin: Origin,
}

/// Where a uid class comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// symfony/uid's own class.
    Component,
    /// An application's subclass, abstract or not.
    Application { is_abstract: bool },
}

/// `UidValueResolver`.
#[derive(Debug, Clone, Default)]
pub struct UidValueResolver {
    classes: Option<Arc<ClassRegistry>>,
}

impl UidValueResolver {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UidValueResolver";

    /// `new UidValueResolver()`: the component's classes.
    pub fn new() -> Self {
        Self::default()
    }

    /// The resolver, also knowing the application's uid classes declared
    /// in `classes`.
    pub fn with_classes(classes: Option<Arc<ClassRegistry>>) -> Self {
        Self { classes }
    }

    /// The uid class `name` is: `is_subclass_of($name, AbstractUid::class,
    /// true)`, with the component class it extends.
    pub(crate) fn uid_class(&self, name: &str) -> Option<UidClass> {
        let name = name.trim_start_matches('\\');
        if let Some(base) = component_class(name) {
            return (base != Base::Abstract).then(|| UidClass {
                name: name.to_owned(),
                base,
                origin: Origin::Component,
            });
        }
        let registry = self.classes.as_ref()?;
        let metadata = registry.class(name)?;
        let mut parent = metadata.parent.clone();
        while let Some(current) = parent {
            if let Some(base) = component_class(&current) {
                return Some(UidClass {
                    name: metadata.name.clone(),
                    base,
                    origin: Origin::Application {
                        is_abstract: metadata.is_abstract,
                    },
                });
            }
            parent = registry.class(&current).and_then(|c| c.parent.clone());
        }
        None
    }
}

/// `$uidClass::fromString($value)`.
pub(crate) fn from_string(class: &UidClass, value: &[u8]) -> Result<Uid, Throwable> {
    if class.origin == (Origin::Application { is_abstract: true }) {
        return Err(PhpException::new(
            PhpClass::Error,
            format!("Cannot instantiate abstract class {}", class.name),
        )
        .throwable());
    }
    let subclass = (class.origin != Origin::Component).then_some(class.name.as_str());
    let uid = match class.base {
        Base::Uuid(base) => {
            let of = match subclass {
                None => uuid::Static::Class(base),
                Some(name) if base == UuidClass::Uuid => uuid::Static::Subclass(name),
                Some(name) => uuid::Static::SubclassOf(base, name),
            };
            Uuid::from_string_as(of, value).map(Uid::Uuid)
        }
        Base::Ulid(base) => {
            let of = match subclass {
                Some(name) if base == UlidClass::Ulid => ulid::Static::Subclass(name),
                // A subclass of `NilUlid` or `MaxUlid`: symfony/uid's
                // crate has no such class.
                Some(name) => {
                    return Err(PhpException::new(
                        PhpClass::LogicException,
                        format!("{name}: a subclass of {} is not ported.", base.name()),
                    )
                    .throwable());
                }
                None => ulid::Static::Class(base),
            };
            Ulid::from_string_as(of, value).map(Uid::Ulid)
        }
        Base::Abstract => {
            return Err(PhpException::new(
                PhpClass::Error,
                format!("Cannot call abstract method {ABSTRACT_UID}::fromString()"),
            )
            .throwable());
        }
    };
    uid.map_err(|e| Arc::new(e) as Throwable)
}

/// `$uidClass::fromString($value)` of a value: a string, else the
/// `\TypeError` of `fromString(string $uuid)` (or `$ulid`), which
/// `Uuid` and `Ulid` declare.
pub(crate) fn from_value(class: &UidClass, value: &Value) -> Result<Value, Throwable> {
    let Value::String(text) = value else {
        let (declaring, parameter) = match class.base {
            Base::Ulid(_) => (UlidClass::Ulid.name(), "ulid"),
            Base::Uuid(_) => (UuidClass::Uuid.name(), "uuid"),
            Base::Abstract => (ABSTRACT_UID, "uid"),
        };
        return Err(PhpException::new(
            PhpClass::TypeError,
            format!(
                "{declaring}::fromString(): Argument #1 (${parameter}) must be of type string, {} given",
                value.debug_type()
            ),
        )
        .throwable());
    };
    from_string(class, text.as_bytes()).map(UidValue::value)
}

impl ValueResolverInterface for UidValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let name = argument.get_name();
        let value = request.with(|r| r.attributes().get(name, Value::Null));
        let Value::String(value) = value else {
            return Ok(Vec::new());
        };
        let Some(class) = argument.get_type().and_then(|t| self.uid_class(t)) else {
            return Ok(Vec::new());
        };
        if argument.is_variadic() {
            return Ok(Vec::new());
        }

        match from_string(&class, value.as_bytes()) {
            Ok(uid) => Ok(vec![UidValue::value(uid)]),
            Err(e) if crate::exception::instance_of(e.as_ref(), "InvalidArgumentException") => {
                Err(HttpException::not_found(HttpArgs {
                    message: PhpString::from(format!(
                        "The uid for the \"{name}\" parameter is invalid."
                    )),
                    previous: Some(e),
                    ..HttpArgs::default()
                })
                .throwable())
            }
            Err(e) => Err(e),
        }
    }
}
