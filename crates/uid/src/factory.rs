//! Port of Symfony\Component\Uid\Factory: `UuidFactory`, `UlidFactory`,
//! `RandomBasedUuidFactory`, `TimeBasedUuidFactory`, `NameBasedUuidFactory` and
//! `MockUuidFactory` (with its three anonymous factory classes).
//!
//! A factory class is one of this component's UUID classes
//! ([`UuidClass`]); an application's own subclass is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid Factory/UuidFactory.php Factory/UlidFactory.php Factory/RandomBasedUuidFactory.php Factory/TimeBasedUuidFactory.php Factory/NameBasedUuidFactory.php Factory/MockUuidFactory.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use crate::abstract_uid::AbstractUid as _;
use crate::exception::{Error, Result};
use crate::ulid::Ulid;
use crate::uuid::{self, Uuid, UuidClass};
use crate::value::{Uid, UidValue};

/// A `Uuid|string` argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UuidArg {
    /// A `Uuid` object.
    Uuid(Uuid),
    /// A string.
    String(String),
}

impl From<Uuid> for UuidArg {
    fn from(uuid: Uuid) -> Self {
        Self::Uuid(uuid)
    }
}

impl From<&str> for UuidArg {
    fn from(text: &str) -> Self {
        Self::String(text.to_owned())
    }
}

/// A `string|int` class argument of `UuidFactory`: a class name, or a
/// version number (`is_numeric()`), which names `UuidV<n>`.
///
/// # Errors
///
/// `NotPorted` for a class that is not one of this component's.
pub fn uuid_class(class: &str) -> Result<UuidClass> {
    let name = if !class.is_empty() && class.bytes().all(|b| b.is_ascii_digit()) {
        format!("{}V{class}", UuidClass::Uuid.name())
    } else {
        class.trim_start_matches('\\').to_owned()
    };
    [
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
    ]
    .into_iter()
    .find(|c| c.name().eq_ignore_ascii_case(&name))
    .ok_or_else(|| Error::not_ported(format!("Class \"{name}\" not found")))
}

fn to_uuid(arg: UuidArg) -> Result<Uuid> {
    match arg {
        UuidArg::Uuid(uuid) => Ok(uuid),
        UuidArg::String(text) => Uuid::from_string(text.as_bytes()),
    }
}

/// `UuidFactory`.
#[derive(Debug, Clone)]
pub struct UuidFactory {
    default_class: UuidClass,
    time_based_class: UuidClass,
    name_based_class: UuidClass,
    random_based_class: UuidClass,
    time_based_node: Option<Uuid>,
    name_based_namespace: Option<Uuid>,
}

impl Default for UuidFactory {
    fn default() -> Self {
        Self {
            default_class: UuidClass::V7,
            time_based_class: UuidClass::V7,
            name_based_class: UuidClass::V5,
            random_based_class: UuidClass::V4,
            time_based_node: None,
            name_based_namespace: None,
        }
    }
}

/// The key of a private property of `UuidFactory` in `(array) $factory`.
fn private_name(name: &str) -> Key {
    Key::from(format!("\0{UUID_FACTORY}\0{name}"))
}

impl UuidFactory {
    /// `new UuidFactory($defaultClass, $timeBasedClass, $nameBasedClass,
    /// $randomBasedClass, $timeBasedNode, $nameBasedNamespace)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a node or namespace that is no UUID.
    pub fn new(
        default_class: UuidClass,
        time_based_class: UuidClass,
        name_based_class: UuidClass,
        random_based_class: UuidClass,
        time_based_node: Option<UuidArg>,
        name_based_namespace: Option<UuidArg>,
    ) -> Result<Self> {
        Ok(Self {
            default_class,
            time_based_class,
            name_based_class,
            random_based_class,
            time_based_node: time_based_node.map(to_uuid).transpose()?,
            name_based_namespace: name_based_namespace.map(namespace).transpose()?,
        })
    }

    /// `create()`.
    ///
    /// # Errors
    ///
    /// `ArgumentCountError` (`NotPorted`) for a class that needs a value.
    pub fn create(&self) -> Result<Uuid> {
        Uuid::new_of(self.default_class, None)
    }

    /// The factory as `serialize()` and `VarExporter` write it: an object
    /// with its class and its private properties. `None` for a factory with a
    /// node or a namespace, whose `Uuid` object is not written.
    pub fn to_serialized(&self) -> Option<Value> {
        if self.time_based_node.is_some() || self.name_based_namespace.is_some() {
            return None;
        }
        let mut properties = PhpArray::new();
        for (name, class) in [
            ("defaultClass", self.default_class),
            ("timeBasedClass", self.time_based_class),
            ("nameBasedClass", self.name_based_class),
            ("randomBasedClass", self.random_based_class),
        ] {
            properties.insert(private_name(name), Value::from(class.name()));
        }
        properties.insert(private_name("timeBasedNode"), Value::Null);
        properties.insert(private_name("nameBasedNamespace"), Value::Null);
        let object = GenericObject::new(UUID_FACTORY, properties);
        Some(Value::new_object(object))
    }

    /// The factory of [`to_serialized()`](Self::to_serialized); `None` for
    /// another value.
    pub fn from_serialized(value: &Value) -> Option<Self> {
        let properties = value.as_object()?.properties();
        let class = |name: &str| {
            let class = properties.get(&private_name(name))?.to_php_string()?;
            uuid_class(&class.to_string_lossy()).ok()
        };
        Some(Self {
            default_class: class("defaultClass")?,
            time_based_class: class("timeBasedClass")?,
            name_based_class: class("nameBasedClass")?,
            random_based_class: class("randomBasedClass")?,
            time_based_node: None,
            name_based_namespace: None,
        })
    }

    /// `randomBased()`.
    pub const fn random_based(&self) -> RandomBasedUuidFactory {
        RandomBasedUuidFactory::new(self.random_based_class)
    }

    /// `timeBased($node)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a node that is no UUID.
    pub fn time_based(&self, node: Option<UuidArg>) -> Result<TimeBasedUuidFactory> {
        let node = match node {
            Some(node) => Some(to_uuid(node)?),
            None => self.time_based_node.clone(),
        };
        Ok(TimeBasedUuidFactory::new(self.time_based_class, node))
    }

    /// `nameBased($namespace)`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a namespace; `InvalidArgumentException` for
    /// a namespace that is no UUID.
    pub fn name_based(&self, namespace: Option<UuidArg>) -> Result<NameBasedUuidFactory> {
        let namespace = match namespace {
            Some(namespace) => self::namespace(namespace)?,
            None => self.name_based_namespace.clone().ok_or_else(|| {
                Error::logic(
                    "A namespace should be defined when using \"Symfony\\Component\\Uid\\Factory\\UuidFactory::nameBased()\".",
                )
            })?,
        };
        Ok(NameBasedUuidFactory::new(self.name_based_class, namespace))
    }
}

/// `UuidFactory::getNamespace()`.
fn namespace(namespace: UuidArg) -> Result<Uuid> {
    let text = match namespace {
        UuidArg::Uuid(uuid) => return Ok(uuid),
        UuidArg::String(text) => text,
    };
    let named = match text.as_str() {
        "dns" => uuid::NAMESPACE_DNS,
        "url" => uuid::NAMESPACE_URL,
        "oid" => uuid::NAMESPACE_OID,
        "x500" => uuid::NAMESPACE_X500,
        _ => return Uuid::from_string(text.as_bytes()),
    };
    Uuid::new_of(UuidClass::V1, Some(named))
}

/// The UUIDs a `MockUuidFactory` hands out, shared with the factories it
/// makes.
type Sequence = Arc<Mutex<VecDeque<MockValue>>>;

/// `MockUuidFactory::create()` on a shared sequence.
fn next(sequence: &Sequence) -> Result<Uuid> {
    let value = sequence
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .pop_front()
        .ok_or_else(|| Error::logic("No more UUIDs in sequence."))?;
    match value {
        MockValue::Uuid(uuid) => Ok(uuid),
        MockValue::String(text) => Uuid::from_string(text.as_bytes()),
        MockValue::Other(debug_type) => Err(Error::invalid_argument(
            format!(
                "Next UUID in sequence is not a valid UUID string or object: \"{debug_type}\" given."
            ),
            None,
        )),
    }
}

/// `RandomBasedUuidFactory`, or `MockUuidFactory::randomBased()`'s.
#[derive(Debug, Clone)]
pub struct RandomBasedUuidFactory(RandomKind);

#[derive(Debug, Clone)]
enum RandomKind {
    Class(UuidClass),
    Mock(Sequence),
}

impl RandomBasedUuidFactory {
    /// `new RandomBasedUuidFactory($class)`.
    pub const fn new(class: UuidClass) -> Self {
        Self(RandomKind::Class(class))
    }

    /// `create()`.
    ///
    /// # Errors
    ///
    /// The mock's errors: an empty sequence or no `UuidV4`.
    pub fn create(&self) -> Result<Uuid> {
        match &self.0 {
            RandomKind::Class(class) => Uuid::new_of(*class, None),
            RandomKind::Mock(sequence) => {
                let uuid = next(sequence)?;
                if uuid.class() != UuidClass::V4 {
                    return Err(Error::invalid_argument(
                        format!(
                            "Next UUID in sequence is not a UuidV4: \"{}\" given.",
                            uuid.class().name()
                        ),
                        None,
                    ));
                }
                Ok(uuid)
            }
        }
    }
}

/// `TimeBasedUuidFactory`, or `MockUuidFactory::timeBased()`'s.
#[derive(Debug, Clone)]
pub struct TimeBasedUuidFactory {
    kind: TimeKind,
    node: Option<Uuid>,
}

#[derive(Debug, Clone)]
enum TimeKind {
    Class(UuidClass),
    Mock(Sequence),
}

impl TimeBasedUuidFactory {
    /// `new TimeBasedUuidFactory($class, $node)`.
    pub const fn new(class: UuidClass, node: Option<Uuid>) -> Self {
        Self {
            kind: TimeKind::Class(class),
            node,
        }
    }

    /// `create($time)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a time the class cannot hold; the
    /// mock's errors.
    pub fn create(&self, time: Option<&DateTimeImmutable>) -> Result<Uuid> {
        let class = match &self.kind {
            TimeKind::Class(class) => *class,
            TimeKind::Mock(sequence) => return self.mock_create(sequence, time),
        };
        if time.is_none() && self.node.is_none() {
            return Uuid::new_of(class, None);
        }
        let generated = match class {
            UuidClass::V1 => Uuid::generate_v1(time, self.node.as_ref())?,
            UuidClass::V6 => Uuid::generate_v6(time, self.node.as_ref())?,
            UuidClass::V7 => Uuid::generate_v7(time)?,
            other => {
                return Err(Error::not_ported(format!(
                    "Call to undefined method {}::generate()",
                    other.name()
                )));
            }
        };
        Uuid::new_of(class, Some(&generated))
    }

    fn mock_create(&self, sequence: &Sequence, time: Option<&DateTimeImmutable>) -> Result<Uuid> {
        let uuid = next(sequence)?;
        let Some(date) = uuid.get_date_time() else {
            return Err(Error::invalid_argument(
                format!(
                    "Next UUID in sequence is not a Uuid and TimeBasedUidInterface: \"{}\" given.",
                    uuid.class().name()
                ),
                None,
            ));
        };
        if let Some(time) = time {
            let date = date?;
            if date != *time {
                return Err(Error::invalid_argument(
                    format!(
                        "Next UUID in sequence does not match the expected time: \"{}\" != \"{}\".",
                        date.format("@U.uT"),
                        time.format("@U.uT")
                    ),
                    None,
                ));
            }
        }
        if let (Some(node), Some(own)) = (&self.node, uuid.get_node()) {
            let expected = &node.to_rfc4122()[24..];
            if own != expected {
                return Err(Error::invalid_argument(
                    format!(
                        "Next UUID in sequence does not match the expected node: \"{own}\" != \"{expected}\"."
                    ),
                    None,
                ));
            }
        }
        Ok(uuid)
    }
}

/// `NameBasedUuidFactory`, or `MockUuidFactory::nameBased()`'s.
#[derive(Debug, Clone)]
pub struct NameBasedUuidFactory {
    kind: NameKind,
}

#[derive(Debug, Clone)]
enum NameKind {
    Class(UuidClass, Uuid),
    Mock(Sequence, UuidArg),
}

impl NameBasedUuidFactory {
    /// `new NameBasedUuidFactory($class, $namespace)`.
    pub const fn new(class: UuidClass, namespace: Uuid) -> Self {
        Self {
            kind: NameKind::Class(class, namespace),
        }
    }

    /// `create($name)`.
    ///
    /// # Errors
    ///
    /// The mock's errors.
    pub fn create(&self, name: &[u8]) -> Result<Uuid> {
        match &self.kind {
            NameKind::Class(class, namespace) => Ok(if *class == UuidClass::V5 {
                Uuid::v5(namespace, name)
            } else {
                Uuid::v3(namespace, name)
            }),
            NameKind::Mock(sequence, namespace) => {
                let uuid = next(sequence)?;
                if !matches!(uuid.class(), UuidClass::V5 | UuidClass::V3) {
                    return Err(Error::invalid_argument(
                        format!(
                            "Next UUID in sequence is not a UuidV5 or UuidV3: \"{}\".",
                            uuid.class().name()
                        ),
                        None,
                    ));
                }
                let factory = UuidFactory {
                    name_based_class: uuid.class(),
                    name_based_namespace: Some(self::namespace(namespace.clone())?),
                    ..UuidFactory::default()
                };
                let expected = factory.name_based(None)?.create(name)?.to_rfc4122();
                if uuid.to_rfc4122() != expected {
                    return Err(Error::invalid_argument(
                        format!(
                            "Next UUID in sequence does not match the expected named UUID: \"{}\" != \"{expected}\".",
                            uuid.to_rfc4122()
                        ),
                        None,
                    ));
                }
                Ok(uuid)
            }
        }
    }
}

/// `UlidFactory`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UlidFactory;

impl UlidFactory {
    /// `create($time)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` ("The timestamp must be positive.").
    #[expect(
        clippy::unused_self,
        reason = "UlidFactory::create() is an instance method upstream"
    )]
    pub fn create(self, time: Option<&DateTimeImmutable>) -> Result<Ulid> {
        match time {
            None => Ulid::new(None),
            Some(time) => Ulid::new(Some(Ulid::generate(Some(time))?.as_bytes())),
        }
    }
}

/// `UuidFactory::class`.
pub const UUID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\UuidFactory";

/// `UlidFactory::class`.
pub const ULID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\UlidFactory";

/// `NameBasedUuidFactory::class`.
pub const NAME_BASED_UUID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\NameBasedUuidFactory";

/// `RandomBasedUuidFactory::class`.
pub const RANDOM_BASED_UUID_FACTORY: &str =
    "Symfony\\Component\\Uid\\Factory\\RandomBasedUuidFactory";

/// `TimeBasedUuidFactory::class`.
pub const TIME_BASED_UUID_FACTORY: &str = "Symfony\\Component\\Uid\\Factory\\TimeBasedUuidFactory";

/// The `Uuid|string|null` argument at `position` of a factory method.
fn uuid_argument(arguments: &[Value], position: usize) -> Option<UuidArg> {
    let value = arguments.get(position).filter(|value| !value.is_null())?;
    match UidValue::of(value) {
        Some(Uid::Uuid(uuid)) => Some(UuidArg::Uuid(uuid)),
        _ => value
            .to_php_string()
            .map(|text| UuidArg::String(text.to_string_lossy().into_owned())),
    }
}

/// The exception `e` as PHP code catches it.
fn thrown(e: &Error) -> Thrown {
    Thrown::new(e.class().name(), e.message(), 0)
}

/// A `UuidFactory` object as a PHP value (the `uuid.factory` service):
/// `Value::new_object(factory)`, read back with `downcast_ref`.
impl php2rs_compatibility_tools::value::PhpObject for UuidFactory {
    fn class(&self) -> &str {
        UUID_FACTORY
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["create", "nameBased", "randomBased", "timeBased"]
            .map(str::to_owned)
            .to_vec()
    }

    /// The factory methods, which the container calls for the other
    /// factories.
    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        let result = match name.to_ascii_lowercase().as_str() {
            "create" => self.create().map(|uuid| UidValue::value(Uid::Uuid(uuid))),
            "namebased" => self
                .name_based(uuid_argument(arguments, 0))
                .map(Value::new_object),
            "randombased" => Ok(Value::new_object(self.random_based())),
            "timebased" => self
                .time_based(uuid_argument(arguments, 0))
                .map(Value::new_object),
            _ => return None,
        };
        Some(result.map_err(|e| thrown(&e)))
    }
}

/// A `NameBasedUuidFactory` object as a PHP value.
impl php2rs_compatibility_tools::value::PhpObject for NameBasedUuidFactory {
    fn class(&self) -> &str {
        NAME_BASED_UUID_FACTORY
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }
}

/// A `RandomBasedUuidFactory` object as a PHP value.
impl php2rs_compatibility_tools::value::PhpObject for RandomBasedUuidFactory {
    fn class(&self) -> &str {
        RANDOM_BASED_UUID_FACTORY
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }
}

/// A `TimeBasedUuidFactory` object as a PHP value.
impl php2rs_compatibility_tools::value::PhpObject for TimeBasedUuidFactory {
    fn class(&self) -> &str {
        TIME_BASED_UUID_FACTORY
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }
}

/// A `UlidFactory` object as a PHP value (the `ulid.factory` service).
impl php2rs_compatibility_tools::value::PhpObject for UlidFactory {
    fn class(&self) -> &str {
        ULID_FACTORY
    }

    fn properties(&self) -> php2rs_compatibility_tools::value::PhpArray {
        php2rs_compatibility_tools::value::PhpArray::new()
    }
}

/// One value of a `MockUuidFactory` sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MockValue {
    /// A `Uuid` object.
    Uuid(Uuid),
    /// A string.
    String(String),
    /// Another value, by its `get_debug_type()`.
    Other(String),
}

impl From<Uuid> for MockValue {
    fn from(uuid: Uuid) -> Self {
        Self::Uuid(uuid)
    }
}

impl From<&str> for MockValue {
    fn from(text: &str) -> Self {
        Self::String(text.to_owned())
    }
}

/// `MockUuidFactory`.
#[derive(Debug, Clone)]
pub struct MockUuidFactory {
    sequence: Sequence,
    time_based_node: Option<UuidArg>,
    name_based_namespace: Option<UuidArg>,
}

impl MockUuidFactory {
    /// `new MockUuidFactory($uuids, $timeBasedNode, $nameBasedNamespace)`.
    pub fn new(
        uuids: impl IntoIterator<Item = MockValue>,
        time_based_node: Option<UuidArg>,
        name_based_namespace: Option<UuidArg>,
    ) -> Self {
        Self {
            sequence: Arc::new(Mutex::new(uuids.into_iter().collect())),
            time_based_node,
            name_based_namespace,
        }
    }

    /// `create()`.
    ///
    /// # Errors
    ///
    /// `LogicException` ("No more UUIDs in sequence."), or
    /// `InvalidArgumentException` for a value that is no UUID.
    pub fn create(&self) -> Result<Uuid> {
        next(&self.sequence)
    }

    /// `randomBased()`.
    pub fn random_based(&self) -> RandomBasedUuidFactory {
        RandomBasedUuidFactory(RandomKind::Mock(Arc::clone(&self.sequence)))
    }

    /// `timeBased($node)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a node string that is no UUID.
    pub fn time_based(&self, node: Option<UuidArg>) -> Result<TimeBasedUuidFactory> {
        let node = node
            .or_else(|| self.time_based_node.clone())
            .map(to_uuid)
            .transpose()?;
        Ok(TimeBasedUuidFactory {
            kind: TimeKind::Mock(Arc::clone(&self.sequence)),
            node,
        })
    }

    /// `nameBased($namespace)`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a namespace.
    pub fn name_based(&self, namespace: Option<UuidArg>) -> Result<NameBasedUuidFactory> {
        let namespace = namespace.or_else(|| self.name_based_namespace.clone()).ok_or_else(|| {
            Error::logic(
                "A namespace should be defined when using \"Symfony\\Component\\Uid\\Factory\\MockUuidFactory::nameBased()\".",
            )
        })?;
        Ok(NameBasedUuidFactory {
            kind: NameKind::Mock(Arc::clone(&self.sequence), namespace),
        })
    }
}
