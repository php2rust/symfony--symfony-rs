//! Port of Symfony\Component\Messenger\Envelope.php: a message and its
//! stamps.
//!
//! The message is any PHP object (a php-value [`Object`]). Stamps are
//! filed by class, in the order their classes were first added.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Envelope.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::stamp::{STAMP_INTERFACE, Stamp, StampInterface};
use crate::transport::serialization::classes::{declared, to_stamp, type_error};

/// A stamp whose class `unserialize()` did not know or was not allowed to
/// load: an `__PHP_Incomplete_Class`, filed under the class it was written
/// with.
#[derive(Debug, Clone)]
pub struct IncompleteStamp(pub Object);

impl IncompleteStamp {
    pub const CLASS: &'static str = "__PHP_Incomplete_Class";
}

impl PhpObject for IncompleteStamp {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }
}

impl StampInterface for IncompleteStamp {}

/// `Envelope`: immutable; the `with*()` methods give a changed copy.
#[derive(Debug, Clone)]
pub struct Envelope {
    stamps: Vec<(String, Vec<Stamp>)>,
    message: Object,
}

impl Envelope {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Envelope";

    /// `new Envelope($message, $stamps)`.
    pub fn new(message: Object, stamps: Vec<Stamp>) -> Self {
        let mut envelope = Self {
            stamps: Vec::new(),
            message,
        };
        for stamp in stamps {
            envelope.push(stamp);
        }
        envelope
    }

    fn push(&mut self, stamp: Stamp) {
        let class = stamp.class().to_owned();
        match self.stamps.iter_mut().find(|(c, _)| *c == class) {
            Some((_, list)) => list.push(stamp),
            None => self.stamps.push((class, vec![stamp])),
        }
    }

    /// `Envelope::wrap($message, $stamps)`: the message's envelope when it
    /// is one, else a new one; then the stamps added.
    pub fn wrap(message: Object, stamps: Vec<Stamp>) -> Self {
        let envelope = message
            .downcast_ref::<Self>()
            .cloned()
            .unwrap_or_else(|| Self::new(message, Vec::new()));
        envelope.with(stamps)
    }

    /// `with(...$stamps)`.
    #[must_use]
    pub fn with(&self, stamps: impl IntoIterator<Item = Stamp>) -> Self {
        let mut cloned = self.clone();
        for stamp in stamps {
            cloned.push(stamp);
        }
        cloned
    }

    /// `with($stamp)` for one stamp.
    #[must_use]
    pub fn with_stamp(&self, stamp: impl StampInterface) -> Self {
        self.with([Arc::new(stamp) as Stamp])
    }

    /// `withoutAll($stampFqcn)`.
    #[must_use]
    pub fn without_all(&self, stamp_fqcn: &str) -> Self {
        let mut cloned = self.clone();
        cloned.stamps.retain(|(class, _)| class != stamp_fqcn);
        cloned
    }

    /// `withoutStampsOfType($type)`: the stamps of `$type` or of its
    /// subclasses and implementations.
    #[must_use]
    pub fn without_stamps_of_type(&self, r#type: &str) -> Self {
        let mut cloned = self.clone();
        cloned.stamps.retain(|(class, stamps)| {
            !(class == r#type
                || stamps
                    .first()
                    .is_some_and(|stamp| stamp.instance_of(r#type)))
        });
        cloned
    }

    /// `last($stampFqcn)`.
    pub fn last(&self, stamp_fqcn: &str) -> Option<Stamp> {
        self.all_of(stamp_fqcn).last().cloned()
    }

    /// `last(T::class)`, as a `T`.
    pub fn last_of<T: StampInterface + Clone>(&self, stamp_fqcn: &str) -> Option<T> {
        self.last(stamp_fqcn)
            .and_then(|stamp| (&*stamp as &dyn PhpObject).downcast_ref::<T>().cloned())
    }

    /// `all($stampFqcn)`.
    pub fn all_of(&self, stamp_fqcn: &str) -> &[Stamp] {
        self.stamps
            .iter()
            .find(|(class, _)| class == stamp_fqcn)
            .map_or(&[], |(_, stamps)| stamps.as_slice())
    }

    /// `all()`: the stamps by class.
    pub fn all(&self) -> &[(String, Vec<Stamp>)] {
        &self.stamps
    }

    /// `getMessage()`.
    pub fn get_message(&self) -> &Object {
        &self.message
    }

    /// `$envelope->getMessage()::class`.
    pub fn message_class(&self) -> &str {
        self.message.class()
    }

    /// The envelope `unserialize()` rebuilds from its properties, with the
    /// checks of `__wakeup()`: a message is set, and each list of stamps is
    /// a non-empty array of stamps of the class it is filed under (an
    /// incomplete stamp by the class it was written with). PHP also refuses
    /// a property, a list or a stamp that the data binds by reference
    /// (`R:`), so that the clones of one envelope cannot change another
    /// one. The values here have no references: such a mark gives a copy.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for `$stamps` or `$message` of another type, and
    /// `BadMethodCallException` "Cannot unserialize ...".
    pub fn unserialize(properties: &PhpArray) -> Result<Self, Thrown> {
        let mut stamps = PhpArray::new();
        let mut message = None;
        for (name, value) in declared(properties, Self::CLASS) {
            match (name.as_str(), value) {
                ("stamps", Value::Array(array)) => stamps = array,
                ("message", Value::Object(object)) => message = Some(object),
                ("stamps", other) => {
                    return Err(type_error(Self::CLASS, "stamps", "array", &other));
                }
                ("message", other) => {
                    return Err(type_error(Self::CLASS, "message", "object", &other));
                }
                _ => {}
            }
        }
        let refused = || {
            Thrown::new(
                "BadMethodCallException",
                format!("Cannot unserialize {}", Self::CLASS),
                0,
            )
        };
        let message = message.ok_or_else(refused)?;
        let mut filed = Vec::new();
        for (class, list) in stamps.iter() {
            let Value::Array(list) = list else {
                return Err(refused());
            };
            if list.is_empty() {
                return Err(refused());
            }
            let Key::Str(class) = class else {
                return Err(refused());
            };
            let class = class.to_string_lossy().into_owned();
            let mut kept = Vec::new();
            for (_, stamp) in list.iter() {
                let Value::Object(object) = stamp else {
                    return Err(refused());
                };
                let stamp = if object.class() == IncompleteStamp::CLASS {
                    let name = object
                        .properties()
                        .get(&"__PHP_Incomplete_Class_Name".into())
                        .cloned();
                    (name == Some(Value::from(&*class)))
                        .then(|| Arc::new(IncompleteStamp(object.clone())) as Stamp)
                } else {
                    to_stamp(object).filter(|stamp| stamp.class() == class)
                };
                kept.push(stamp.ok_or_else(refused)?);
            }
            filed.push((class, kept));
        }
        Ok(Self {
            stamps: filed,
            message,
        })
    }

    /// The envelope as a PHP object.
    pub fn into_object(self) -> Object {
        Arc::new(self)
    }
}

/// A stamp of an application's class that has no Rust type.
#[derive(Debug)]
struct ObjectStamp(Object);

impl PhpObject for ObjectStamp {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.0.methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.call_method(name, arguments)
    }
}

impl StampInterface for ObjectStamp {}

/// The stamps that PHP code passes (`StampInterface ...$stamps`).
///
/// # Errors
///
/// PHP's `TypeError` for a value that is not a stamp.
pub(crate) fn stamps_of<'a>(values: impl Iterator<Item = &'a Value>) -> Result<Vec<Stamp>, Thrown> {
    values
        .enumerate()
        .map(|(index, value)| {
            value
                .as_object()
                .and_then(|object| {
                    to_stamp(object).or_else(|| {
                        object
                            .instance_of(STAMP_INTERFACE)
                            .then(|| Arc::new(ObjectStamp(Arc::clone(object))) as Stamp)
                    })
                })
                .ok_or_else(|| {
                    Thrown::new(
                        "TypeError",
                        format!(
                            "{}::with(): Argument #{} must be of type {STAMP_INTERFACE}, {} given",
                            Envelope::CLASS,
                            index + 1,
                            value.debug_type()
                        ),
                        0,
                    )
                })
        })
        .collect()
}

/// A stamp as PHP code gets it: an application's own object.
fn stamp_value(stamp: &Stamp) -> Value {
    let object = Arc::clone(stamp) as Object;
    let own = object
        .downcast_ref::<ObjectStamp>()
        .map(|own| Arc::clone(&own.0));
    Value::Object(own.unwrap_or(object))
}

impl Envelope {
    fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        let class = || {
            arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |class| class.to_string_lossy().into_owned())
        };
        Ok(match name {
            "getMessage" => Value::Object(Arc::clone(&self.message)),
            "last" => self
                .last(&class())
                .as_ref()
                .map_or(Value::Null, stamp_value),
            "all" => {
                let list = |stamps: &[Stamp]| PhpArray::list(stamps.iter().map(stamp_value));
                if arguments.first().is_none_or(Value::is_null) {
                    let mut all = PhpArray::new();
                    for (class, stamps) in self.all() {
                        all.insert(class.as_str(), Value::from(list(stamps)));
                    }
                    all.into()
                } else {
                    list(self.all_of(&class())).into()
                }
            }
            "with" => Value::Object(self.with(stamps_of(arguments.iter())?).into_object()),
            "withoutAll" => Value::Object(self.without_all(&class()).into_object()),
            _ => Value::Object(self.without_stamps_of_type(&class()).into_object()),
        })
    }
}

/// The methods of an envelope that PHP code calls by name.
const METHODS: [&str; 6] = [
    "getMessage",
    "last",
    "all",
    "with",
    "withoutAll",
    "withoutStampsOfType",
];

impl PhpObject for Envelope {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn methods(&self) -> Vec<String> {
        METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = METHODS
            .into_iter()
            .find(|known| known.eq_ignore_ascii_case(name))?;
        Some(self.call(name, arguments))
    }

    /// The private properties `serialize()` writes: `stamps` (class =>
    /// list), then `message`.
    fn properties(&self) -> PhpArray {
        let mut stamps = PhpArray::new();
        for (class, list) in &self.stamps {
            let mut values = PhpArray::new();
            for stamp in list {
                values.push(Value::Object(Arc::clone(stamp) as Object)).ok();
            }
            stamps.insert(class.as_str(), Value::Array(values));
        }
        let mut properties = PhpArray::new();
        properties.insert(format!("\0{}\0stamps", Self::CLASS), Value::Array(stamps));
        properties.insert(
            format!("\0{}\0message", Self::CLASS),
            Value::Object(Arc::clone(&self.message)),
        );
        properties
    }
}
