//! Port of Symfony\Bridge\Doctrine\Form\DataTransformer\CollectionToArrayTransformer.php.
//!
//! A `ReadableCollection` is one of the ORM's collection objects
//! (`ArrayCollection`, `PersistentCollection`, the lazy criteria
//! collection), or another object that is an instance of
//! `Doctrine\Common\Collections\ReadableCollection` and answers
//! `toArray()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/DataTransformer/CollectionToArrayTransformer.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rust_doctrine_orm::collection_object::{
    self as collection, ArrayCollectionObject, CollectionRef,
};
use php2rust_doctrine_orm::run_now::run_now;
use symfony_form::data_transformer_interface::DataTransformerInterface;
use symfony_form::exception::Error;

/// `Doctrine\Common\Collections\ReadableCollection`.
pub const READABLE_COLLECTION: &str = "Doctrine\\Common\\Collections\\ReadableCollection";

/// `CollectionToArrayTransformer`.
#[derive(Debug, Default, Clone, Copy)]
pub struct CollectionToArrayTransformer;

impl DataTransformerInterface for CollectionToArrayTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        match value {
            Value::Null => Ok(Value::from(PhpArray::new())),
            // For cases when the collection getter returns $collection->toArray()
            // in order to prevent modifications of the returned collection
            Value::Array(_) => Ok(value.clone()),
            Value::Object(object) => {
                if CollectionRef::of(value).is_some() {
                    return run_now(collection::to_array(value))
                        .map(Value::from)
                        .map_err(Error::php);
                }
                if (object.class() == READABLE_COLLECTION
                    || object.instance_of(READABLE_COLLECTION))
                    && let Some(result) = object.call_method("toArray", &[])
                {
                    return result.map_err(Error::php);
                }
                Err(expected())
            }
            _ => Err(expected()),
        }
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let array = match value {
            Value::Null => PhpArray::new(),
            Value::String(s) if s.as_bytes().is_empty() => PhpArray::new(),
            Value::Array(array) => array.clone(),
            Value::Object(object) => object.properties(),
            other => PhpArray::list([other.clone()]),
        };

        Ok(ArrayCollectionObject::value(array))
    }
}

fn expected() -> Error {
    Error::transformation_failed(format!("Expected a \"{READABLE_COLLECTION}\" object."))
}
