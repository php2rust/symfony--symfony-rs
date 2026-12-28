//! Port of Symfony\Component\Form\EntryTypeProviderInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form EntryTypeProviderInterface.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, PhpObject, Value};

use crate::exception::Error;
use crate::php;

/// `EntryTypeProviderInterface::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\EntryTypeProviderInterface";

/// A shared entry type provider.
pub type EntryTypeProviderRef = Arc<dyn EntryTypeProviderInterface>;

/// `EntryTypeProviderInterface`: tells `PolymorphicCollectionType` which
/// of its `entry_types` an entry should use.
///
/// Both methods return one of the keys of the `entry_types` option. They
/// are given the same entry in two different shapes, hence the two
/// methods: the model data before the form is populated, and the raw
/// submitted data.
pub trait EntryTypeProviderInterface: Send + Sync {
    /// The class name (`$provider::class`).
    fn class(&self) -> &str;

    /// `forModelData($data)`.
    ///
    /// # Errors
    ///
    /// What the provider throws.
    fn for_model_data(&self, data: &Value) -> Result<Key, Error>;

    /// `forSubmittedData($data)`.
    ///
    /// # Errors
    ///
    /// What the provider throws.
    fn for_submitted_data(&self, data: &Value) -> Result<Key, Error>;
}

/// A provider as a PHP object: the value of the `entry_type_provider`
/// option.
struct EntryTypeProviderObject(EntryTypeProviderRef);

impl std::fmt::Debug for EntryTypeProviderObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.class())
    }
}

impl PhpObject for EntryTypeProviderObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(CLASS) || class.eq_ignore_ascii_case(self.class())
    }
}

/// An object of a PHP class that implements the interface.
struct ObjectProvider(Object);

impl ObjectProvider {
    fn call(&self, method: &str, data: &Value) -> Result<Key, Error> {
        let name = engine::call(&self.0, method, std::slice::from_ref(data)).map_err(Error::php)?;
        php::array_key(&name)
    }
}

impl EntryTypeProviderInterface for ObjectProvider {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn for_model_data(&self, data: &Value) -> Result<Key, Error> {
        self.call("forModelData", data)
    }

    fn for_submitted_data(&self, data: &Value) -> Result<Key, Error> {
        self.call("forSubmittedData", data)
    }
}

/// The provider as the value of the `entry_type_provider` option.
pub fn entry_type_provider_value(provider: EntryTypeProviderRef) -> Value {
    Value::new_object(EntryTypeProviderObject(provider))
}

/// The provider a value holds ([`entry_type_provider_value`]), or an
/// object that implements the interface.
pub fn entry_type_provider_of(value: &Value) -> Option<EntryTypeProviderRef> {
    let object = value.as_object()?;
    if let Some(provider) = object.downcast_ref::<EntryTypeProviderObject>() {
        return Some(Arc::clone(&provider.0));
    }
    php::instance_of(value, CLASS)
        .then(|| Arc::new(ObjectProvider(object.clone())) as EntryTypeProviderRef)
}
