//! Port of Symfony\Component\ObjectMapper\Transform\MapCollection.php:
//! maps each item of an iterable with the object mapper.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper Transform/MapCollection.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};

use crate::exception::{Error, Result};
use crate::object_mapper_interface::{ObjectMapperInterface, Target, mapper_of};
use crate::{ObjectMapper, object_mapper_aware_interface, transform_callable_interface};

/// `Symfony\Component\ObjectMapper\Transform\MapCollection`.
pub const CLASS: &str = "Symfony\\Component\\ObjectMapper\\Transform\\MapCollection";

/// `class MapCollection implements TransformCallableInterface,
/// ObjectMapperAwareInterface`.
pub struct MapCollection {
    object_mapper: Mutex<Option<Arc<dyn ObjectMapperInterface>>>,
    /// The class to map each item to (`null`: the item's own metadata).
    pub target_class: Option<String>,
}

impl std::fmt::Debug for MapCollection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapCollection")
            .field("target_class", &self.target_class)
            .finish_non_exhaustive()
    }
}

impl MapCollection {
    /// `new MapCollection($objectMapper, $targetClass)`.
    pub fn new(
        object_mapper: Option<Arc<dyn ObjectMapperInterface>>,
        target_class: Option<&str>,
    ) -> Self {
        Self {
            object_mapper: Mutex::new(object_mapper),
            target_class: target_class.map(str::to_owned),
        }
    }

    /// `withObjectMapper($objectMapper)`: a clone with that mapper.
    #[must_use]
    pub fn with_object_mapper(&self, object_mapper: Arc<dyn ObjectMapperInterface>) -> Self {
        Self::new(Some(object_mapper), self.target_class.as_deref())
    }

    /// `__invoke($value, $source, $target)`.
    ///
    /// # Errors
    ///
    /// A `MappingException` when the value is not iterable; what mapping
    /// an item throws.
    pub fn invoke(&self, value: &Value) -> Result<Value> {
        let items: Vec<(Key, Value)> = match value {
            Value::Array(array) => array.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            Value::Object(object) => match object.traverse() {
                Some(pairs) => pairs?
                    .into_iter()
                    .map(|(k, v)| (Key::from_value(&k).unwrap_or(Key::Int(0)), v))
                    .collect(),
                None => return Err(not_iterable(value)),
            },
            _ => return Err(not_iterable(value)),
        };
        let mapper = self
            .object_mapper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(|| ObjectMapper::new() as Arc<dyn ObjectMapperInterface>)
            .clone();
        let target = self
            .target_class
            .as_ref()
            .map_or(Target::None, |c| Target::Class(c.clone()));
        let mut values = PhpArray::new();
        for (key, item) in items {
            let Value::Object(source) = item else {
                return Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::map(): Argument #1 ($source) must be of type object, {} given",
                        mapper.class(),
                        item.value_name()
                    ),
                    0,
                )
                .into());
            };
            let result = mapper.map(&source, target.clone())?;
            values.insert(key, Value::Object(result));
        }
        Ok(Value::Array(values))
    }
}

fn not_iterable(value: &Value) -> Error {
    Error::mapping(format!(
        "The MapCollection transform expects an iterable, \"{}\" given.",
        value.debug_type()
    ))
}

impl PhpObject for MapCollection {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            "targetClass",
            self.target_class
                .as_deref()
                .map_or(Value::Null, Value::string),
        );
        properties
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

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("withObjectMapper") {
            let mapper = arguments.first().and_then(mapper_of)?;
            return Some(Ok(Value::new_object(self.with_object_mapper(mapper))));
        }
        name.eq_ignore_ascii_case("__invoke").then(|| {
            let value = arguments.first().cloned().unwrap_or(Value::Null);
            self.invoke(&value).map_err(Error::into_thrown)
        })
    }
}
