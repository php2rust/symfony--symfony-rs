//! Port of Symfony\Component\Config\Resource\ClassExistenceResource.php:
//! fresh while a class's existence is what it was when the resource was
//! created.
//!
//! Whether the class exists is the [`class_index`](super::class_index)'s
//! answer (PLAN.md decision 17), where PHP runs the autoloader with
//! `throwOnRequiredClass()` registered. A class whose loading throws an
//! `\Exception` (a missing parent class...) does not exist; at timestamp
//! 0 or less, `isFresh()` throws that failure as a `ReflectionException`
//! with its message. One whose loading throws an `\Error` (a
//! `ParseError`...) throws it. As upstream, the first answer for a class
//! is kept process-wide (`$existsCache`): a later check of a class that
//! failed to load only throws, as a `ReflectionException`, at timestamp
//! 0 or less.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Resource/ClassExistenceResource.php

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};

use super::class_index::{ClassState, class_state};
use super::{ResourceInterface, SelfCheckingResourceInterface};
use crate::{Class, Error};

pub const CLASS: &str = "Symfony\\Component\\Config\\Resource\\ClassExistenceResource";

/// `[$exists, $errorMessage]`.
type Exists = (bool, Option<String>);

/// `self::$existsCache`: the first answer for each class.
static EXISTS_CACHE: LazyLock<Mutex<HashMap<String, Exists>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn reflection_exception(message: String) -> Error {
    Error::new(
        Class::Other {
            class: "ReflectionException".to_owned(),
            exception: true,
        },
        message,
    )
}

#[derive(Debug)]
pub struct ClassExistenceResource {
    resource: String,
    exists: Mutex<Option<Exists>>,
}

impl ClassExistenceResource {
    /// `new ClassExistenceResource($resource, $exists)`: `exists` when
    /// the existence check has already been done.
    pub fn new(resource: &str, exists: Option<bool>) -> Self {
        Self {
            resource: resource.to_owned(),
            exists: Mutex::new(exists.map(|e| (e, None))),
        }
    }

    /// The resource `unserialize()` restores from
    /// [`ResourceInterface::serialize`]: its first value is the class, its
    /// second `[$exists, $error]` (or a bool, from an older format).
    pub fn from_serialized(data: &PhpArray) -> Result<Self, Error> {
        let mut values = data.values();
        let resource = match values.next() {
            Some(Value::String(s)) => s.to_string_lossy().into_owned(),
            other => {
                return Err(Error::new(
                    Class::TypeError,
                    format!(
                        "Cannot assign {} to property {CLASS}::$resource of type string",
                        other.map_or_else(|| "null".to_owned(), Value::debug_type)
                    ),
                ));
            }
        };
        let exists = match values.next() {
            Some(Value::Bool(b)) => Some((*b, None)),
            Some(Value::Array(pair)) => {
                let exists = pair.get(&Key::Int(0)).is_some_and(Value::is_truthy);
                let error = match pair.get(&Key::Int(1)) {
                    Some(Value::String(s)) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                };
                Some((exists, error))
            }
            _ => None,
        };
        Ok(Self {
            resource,
            exists: Mutex::new(exists),
        })
    }

    /// `getResource()`: the fully-qualified class name.
    pub fn get_resource(&self) -> &str {
        &self.resource
    }

    /// The existence the class index gives now: the cached answer, else
    /// the first one, whose failure to load the class is thrown as
    /// upstream's autoloading `try` throws it.
    fn current(&self, timestamp: i64) -> Result<Exists, Error> {
        let state = class_state(&self.resource);
        let loaded = state == ClassState::Exists;
        let cached = EXISTS_CACHE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&self.resource)
            .cloned();
        if let Some(mut exists) = cached {
            if loaded {
                exists = (true, None);
            } else if timestamp <= 0
                && !exists.0
                && let Some(message) = &exists.1
            {
                return Err(reflection_exception(message.clone()));
            }
            self.cache(&exists);
            return Ok(exists);
        }
        let exists = match state {
            ClassState::Exists => (true, None),
            ClassState::Missing => (false, None),
            ClassState::Fails {
                class,
                exception: false,
                message,
            } => {
                self.cache(&(false, Some(message.clone())));
                return Err(Error::new(
                    Class::Other {
                        class,
                        exception: false,
                    },
                    message,
                ));
            }
            ClassState::Fails { message, .. } => {
                self.cache(&(false, Some(message.clone())));
                if timestamp <= 0 {
                    return Err(reflection_exception(message));
                }
                (false, Some(message))
            }
        };
        self.cache(&exists);
        Ok(exists)
    }

    fn cache(&self, exists: &Exists) {
        EXISTS_CACHE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(self.resource.clone(), exists.clone());
    }
}

impl ResourceInterface for ClassExistenceResource {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn class(&self) -> &str {
        CLASS
    }

    fn to_string(&self) -> Vec<u8> {
        self.resource.as_bytes().to_vec()
    }

    fn serialize(&self) -> Result<PhpArray, Error> {
        let missing = self
            .exists
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_none();
        if missing {
            self.is_fresh(0)?;
        }
        let exists = self
            .exists
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let exists = exists.map_or(Value::Null, |(exists, error)| {
            Value::Array(php_array![
                0 => exists,
                1 => error.map_or(Value::Null, Value::from),
            ])
        });
        Ok(php_array![
            "resource" => self.resource.as_str(),
            "exists" => exists,
        ])
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for ClassExistenceResource {
    /// `isFresh($timestamp)`: `$this->exists[0] xor !$exists[0]`, the
    /// existence first seen against the current one.
    fn is_fresh(&self, timestamp: i64) -> Result<bool, Error> {
        let current = self.current(timestamp)?;
        let mut own = self.exists.lock().unwrap_or_else(PoisonError::into_inner);
        let own = own.get_or_insert_with(|| current.clone());
        Ok(own.0 ^ !current.0)
    }
}
