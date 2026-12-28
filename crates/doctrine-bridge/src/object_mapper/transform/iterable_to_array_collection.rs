//! Port of Symfony\Bridge\Doctrine\ObjectMapper\Transform\IterableToArrayCollection:
//! maps each item of an iterable with the object mapper into an
//! `ArrayCollection`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge ObjectMapper/Transform/IterableToArrayCollection.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_orm::collection_object::{ArrayCollectionObject, CollectionRef, to_array};
use php2rust_doctrine_orm::run_now::run_now;
use symfony_object_mapper::object_mapper_interface::mapper_of;
use symfony_object_mapper::transform::MapCollection;
use symfony_object_mapper::{
    ObjectMapperInterface, object_mapper_aware_interface, transform_callable_interface,
};

/// `class IterableToArrayCollection implements TransformCallableInterface,
/// ObjectMapperAwareInterface`.
#[derive(Debug)]
pub struct IterableToArrayCollection {
    map_collection: MapCollection,
}

impl IterableToArrayCollection {
    /// `IterableToArrayCollection::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\ObjectMapper\\Transform\\IterableToArrayCollection";

    /// `new IterableToArrayCollection($mapCollection)`.
    #[must_use]
    pub const fn new(map_collection: MapCollection) -> Self {
        Self { map_collection }
    }

    /// `withObjectMapper($objectMapper)`: a clone whose items that mapper
    /// maps.
    #[must_use]
    pub fn with_object_mapper(&self, object_mapper: Arc<dyn ObjectMapperInterface>) -> Self {
        Self::new(self.map_collection.with_object_mapper(object_mapper))
    }

    /// `__invoke($value, $source, $target)`.
    ///
    /// # Errors
    ///
    /// What loading a collection throws, and what [`MapCollection`] throws.
    pub fn invoke(&self, value: &Value) -> Result<Value, Thrown> {
        // A collection of the ORM loads its items first.
        let mapped = if CollectionRef::of(value).is_some() {
            let items = run_now(to_array(value))?;
            self.map_collection.invoke(&Value::Array(items))
        } else {
            self.map_collection.invoke(value)
        }
        .map_err(symfony_object_mapper::exception::Error::into_thrown)?;

        Ok(ArrayCollectionObject::value(match mapped {
            Value::Array(items) => items,
            _ => PhpArray::new(),
        }))
    }
}

impl PhpObject for IterableToArrayCollection {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            transform_callable_interface::INTERFACE,
            object_mapper_aware_interface::INTERFACE,
        ]
        .iter()
        .any(|i| i.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        vec!["withObjectMapper".to_owned(), "__invoke".to_owned()]
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("withObjectMapper") {
            let mapper = arguments.first().and_then(mapper_of)?;
            return Some(Ok(Value::new_object(self.with_object_mapper(mapper))));
        }
        name.eq_ignore_ascii_case("__invoke")
            .then(|| self.invoke(arguments.first().unwrap_or(&Value::Null)))
    }
}
