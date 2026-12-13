//! Port of Symfony\Bridge\Doctrine\Form\ChoiceList\IdReader.php: a utility
//! for reading object IDs.
//!
//! The class is mocked in upstream's tests, so the methods the other
//! classes call are the [`IdReaderInterface`] trait; [`IdReader`] is the
//! class. An id reader is also a PHP object ([`id_reader_value`]), so a
//! form option or a closure's `$this` can hold it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/ChoiceList/IdReader.php

#![expect(
    clippy::disallowed_types,
    reason = "the object manager and the id readers are shared objects (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::Arc;

use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_persistence::ObjectManager;
use php2rust_doctrine_persistence::mapping::ClassMetadata;
use symfony_form::exception::{Class, Error};

/// `IdReader::class`.
pub const ID_READER: &str = "Symfony\\Bridge\\Doctrine\\Form\\ChoiceList\\IdReader";

/// The methods of `IdReader` that other classes call.
pub trait IdReaderInterface: Send + Sync {
    /// `isSingleId()`: whether the class has a single-column ID.
    fn is_single_id(&self) -> bool;

    /// `isIntId()`: whether the class has a single-column integer ID.
    fn is_int_id(&self) -> bool;

    /// `getIdValue($object)`: the ID value for an object. This method
    /// assumes that the object has a single-column ID.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when the object is not managed, and what the
    /// object manager throws.
    fn get_id_value(&self, object: Option<&Value>) -> Result<String, Error>;

    /// `getIdField()`: the name of the ID field. This method assumes that
    /// the object has a single-column ID.
    fn get_id_field(&self) -> String;
}

/// A shared id reader.
pub type IdReaderRef = Arc<dyn IdReaderInterface>;

/// `class IdReader`.
pub struct IdReader {
    om: Arc<dyn ObjectManager>,
    class_metadata: Arc<dyn ClassMetadata>,
    single_id: bool,
    int_id: bool,
    id_field: String,
    association_id_reader: Option<Box<Self>>,
}

impl IdReader {
    /// `new IdReader($om, $classMetadata)`.
    ///
    /// # Errors
    ///
    /// What reading the metadata of an association's target class throws.
    pub fn new(
        om: Arc<dyn ObjectManager>,
        class_metadata: Arc<dyn ClassMetadata>,
    ) -> Result<Self, Error> {
        let ids = class_metadata.get_identifier_field_names();
        let id_field = ids.first().cloned().unwrap_or_default();
        let id_type = class_metadata
            .get_type_of_field(&id_field)
            .map_err(Error::php)?;

        let mut single_id = 1 == ids.len();
        let int_id;
        let mut association_id_reader = None;

        // single field association are resolved, since the schema column could be an int
        if single_id && class_metadata.has_association(&id_field) {
            let target = class_metadata
                .get_association_target_class(&id_field)
                .map_err(Error::php)?
                .unwrap_or_default();
            let reader = Self::new(
                Arc::clone(&om),
                om.get_class_metadata(&target).map_err(Error::php)?,
            )?;
            single_id = reader.is_single_id();
            int_id = reader.is_int_id();
            association_id_reader = Some(Box::new(reader));
        } else {
            int_id = single_id
                && matches!(
                    id_type.as_deref(),
                    Some("integer" | "smallint" | "bigint")
                );
        }

        Ok(Self {
            om,
            class_metadata,
            single_id,
            int_id,
            id_field,
            association_id_reader,
        })
    }

    /// The id value of `object`, which may be another association's
    /// target (`getIdValue($idValue)`).
    fn id_value_of(&self, object: &Value) -> Result<String, Error> {
        let Some(object) = object.as_object().filter(|_| object.is_truthy()) else {
            return Ok(String::new());
        };

        if !self.om.contains(object) {
            return Err(Error::new(
                Class::Runtime,
                format!(
                    "Entity of type \"{}\" passed to the choice field must be managed. Maybe you forget to persist it in the entity manager?",
                    Value::Object(Object::clone(object)).debug_type()
                ),
            ));
        }

        self.om.initialize_object(object).map_err(Error::php)?;

        let id_value = self
            .class_metadata
            .get_identifier_values(object)
            .map_err(Error::php)?
            .iter()
            .next()
            .map(|(_, value)| value.clone())
            .unwrap_or(Value::Bool(false));

        if let Some(reader) = &self.association_id_reader {
            return reader.id_value_of(&id_value);
        }

        string_cast(&id_value)
    }
}

/// `(string) $value`.
fn string_cast(value: &Value) -> Result<String, Error> {
    symfony_form::php::string_cast(value).map(|s| s.to_string_lossy().into_owned())
}

impl IdReaderInterface for IdReader {
    fn is_single_id(&self) -> bool {
        self.single_id
    }

    fn is_int_id(&self) -> bool {
        self.int_id
    }

    fn get_id_value(&self, object: Option<&Value>) -> Result<String, Error> {
        object.map_or_else(|| Ok(String::new()), |object| self.id_value_of(object))
    }

    fn get_id_field(&self) -> String {
        self.id_field.clone()
    }
}

/// An id reader as a PHP object.
struct IdReaderObject(IdReaderRef);

impl fmt::Debug for IdReaderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(ID_READER)
    }
}

impl PhpObject for IdReaderObject {
    fn class(&self) -> &str {
        ID_READER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["isSingleId", "isIntId", "getIdValue", "getIdField"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "issingleid" => Value::Bool(self.0.is_single_id()),
            "isintid" => Value::Bool(self.0.is_int_id()),
            "getidfield" => Value::from(self.0.get_id_field().as_str()),
            "getidvalue" => {
                return Some(
                    self.0
                        .get_id_value(arguments.first())
                        .map(|value| Value::from(value.as_str()))
                        .map_err(|e| e.to_thrown()),
                );
            }
            _ => return None,
        }))
    }
}

/// The id reader as a PHP object: the same object for the same reader is
/// up to the caller (keep the value).
pub fn id_reader_value(reader: IdReaderRef) -> Value {
    Value::new_object(IdReaderObject(reader))
}

/// The id reader a value holds.
pub fn id_reader_of(value: &Value) -> Option<IdReaderRef> {
    value
        .as_object()?
        .downcast_ref::<IdReaderObject>()
        .map(|object| Arc::clone(&object.0))
}
