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

use php_value::{Object, PhpArray, PhpObject, Value};

use crate::stamp::{Stamp, StampInterface};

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

    /// The envelope as a PHP object.
    pub fn into_object(self) -> Object {
        Arc::new(self)
    }
}

impl PhpObject for Envelope {
    fn class(&self) -> &str {
        Self::CLASS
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
