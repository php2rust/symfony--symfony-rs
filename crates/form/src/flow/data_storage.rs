//! Port of Symfony\Component\Form\Flow\DataStorage\DataStorageInterface.php,
//! NullDataStorage.php and InMemoryDataStorage.php.
//!
//! A storage is a PHP object in the options (`data_storage`): a
//! [`DataStorageObject`] over the shared storage.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/DataStorage/DataStorageInterface.php Flow/DataStorage/NullDataStorage.php Flow/DataStorage/InMemoryDataStorage.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Value};

use crate::exception::Error;

/// `DataStorageInterface::class`.
pub const INTERFACE: &str = "Symfony\\Component\\Form\\Flow\\DataStorage\\DataStorageInterface";
/// `NullDataStorage::class`.
pub const NULL_CLASS: &str = "Symfony\\Component\\Form\\Flow\\DataStorage\\NullDataStorage";
/// `InMemoryDataStorage::class`.
pub const IN_MEMORY_CLASS: &str =
    "Symfony\\Component\\Form\\Flow\\DataStorage\\InMemoryDataStorage";

/// `DataStorageInterface`: where a flow keeps its data between steps.
pub trait DataStorageInterface: Send + Sync {
    /// `save($data)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn save(&self, data: &Value) -> Result<(), Error>;

    /// `load($default)`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn load(&self, default: Value) -> Result<Value, Error>;

    /// `clear()`.
    ///
    /// # Errors
    ///
    /// What the storage throws.
    fn clear(&self) -> Result<(), Error>;

    /// The class name, and the classes and interfaces it is an instance
    /// of besides [`INTERFACE`].
    fn classes(&self) -> &'static [&'static str];
}

/// A shared storage.
pub type DataStorageRef = Arc<dyn DataStorageInterface>;

/// `NullDataStorage`: keeps nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullDataStorage;

impl DataStorageInterface for NullDataStorage {
    fn save(&self, data: &Value) -> Result<(), Error> {
        // no-op
        let _ = data;
        Ok(())
    }

    fn load(&self, default: Value) -> Result<Value, Error> {
        Ok(default)
    }

    fn clear(&self) -> Result<(), Error> {
        // no-op
        Ok(())
    }

    fn classes(&self) -> &'static [&'static str] {
        &[NULL_CLASS]
    }
}

/// `InMemoryDataStorage`: keeps the data in the object, under its key.
#[derive(Debug)]
pub struct InMemoryDataStorage {
    key: String,
    memory: Mutex<PhpArray>,
}

impl InMemoryDataStorage {
    /// `new InMemoryDataStorage($key)`.
    pub fn new(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            memory: Mutex::default(),
        }
    }

    fn memory(&self) -> std::sync::MutexGuard<'_, PhpArray> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl DataStorageInterface for InMemoryDataStorage {
    fn save(&self, data: &Value) -> Result<(), Error> {
        self.memory()
            .insert(Key::from_bytes(self.key.as_bytes()), data.clone());
        Ok(())
    }

    fn load(&self, default: Value) -> Result<Value, Error> {
        Ok(self
            .memory()
            .get(&Key::from_bytes(self.key.as_bytes()))
            .filter(|data| !matches!(data, Value::Null))
            .cloned()
            .unwrap_or(default))
    }

    fn clear(&self) -> Result<(), Error> {
        self.memory().remove(&Key::from_bytes(self.key.as_bytes()));
        Ok(())
    }

    fn classes(&self) -> &'static [&'static str] {
        &[IN_MEMORY_CLASS]
    }
}

/// A storage as a PHP object.
#[derive(Clone)]
pub struct DataStorageObject(pub DataStorageRef);

impl std::fmt::Debug for DataStorageObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("DataStorageObject")
            .field(&self.class())
            .finish()
    }
}

impl DataStorageObject {
    /// The storage as a PHP value.
    pub fn value(storage: DataStorageRef) -> Value {
        Value::new_object(Self(storage))
    }

    /// The storage a value holds.
    pub fn of(value: &Value) -> Option<DataStorageRef> {
        let object = value.as_object()?.downcast_ref::<Self>()?;
        Some(Arc::clone(&object.0))
    }
}

impl PhpObject for DataStorageObject {
    fn class(&self) -> &str {
        self.0.classes().first().copied().unwrap_or(INTERFACE)
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(INTERFACE)
            || self
                .0
                .classes()
                .iter()
                .any(|name| class.eq_ignore_ascii_case(name))
    }
}
