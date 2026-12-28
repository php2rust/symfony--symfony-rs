//! Port of Symfony\Component\ObjectMapper\ObjectMapperInterface.php: maps
//! an object to another object.
//!
//! A mapper is also a PHP value: PHP code (a decorator, a transform that
//! is object-mapper aware, a fixture class) receives it as an object with
//! a `map()` method ([`mapper_value`]), and a PHP object that implements
//! the interface maps through its own `map()` ([`mapper_of`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/object-mapper ObjectMapperInterface.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::exception::{Error, Result};
use crate::php;

/// `Symfony\Component\ObjectMapper\ObjectMapperInterface`.
pub const INTERFACE: &str = "Symfony\\Component\\ObjectMapper\\ObjectMapperInterface";

/// `object|string|null $target`.
#[derive(Debug, Clone, Default)]
pub enum Target {
    /// `null`: the target the metadata names.
    #[default]
    None,
    /// A class name.
    Class(String),
    /// An object to map into.
    Object(Object),
}

impl Target {
    /// The target as a PHP value.
    pub fn to_value(&self) -> Value {
        match self {
            Self::None => Value::Null,
            Self::Class(class) => Value::string(class.as_str()),
            Self::Object(object) => Value::Object(object.clone()),
        }
    }

    /// A PHP value as a target: `null`, a string or an object.
    pub fn from_value(value: &Value) -> Self {
        match value {
            Value::Object(object) => Self::Object(object.clone()),
            Value::String(class) => Self::Class(class.to_string_lossy().into_owned()),
            _ => Self::None,
        }
    }
}

/// `ObjectMapperInterface`.
pub trait ObjectMapperInterface: Send + Sync {
    /// `map($source, $target)`.
    ///
    /// # Errors
    ///
    /// A `MappingException` when the mapping configuration is wrong, a
    /// `MappingTransformException` when a transformation on an object does
    /// not return an object, a `NoSuchPropertyException` when a property
    /// does not exist, or what PHP code threw.
    fn map(&self, source: &Object, target: Target) -> Result<Object>;

    /// The PHP class of the mapper.
    #[expect(
        clippy::unnecessary_literal_bound,
        reason = "other mappers give the class of a PHP object they hold"
    )]
    fn class(&self) -> &str {
        "Symfony\\Component\\ObjectMapper\\ObjectMapper"
    }

    /// The PHP object the mapper is, when it is one ([`mapper_of`] of a
    /// PHP object gives a mapper that answers it).
    fn php_object(&self) -> Option<Object> {
        None
    }

    /// `$mapper->withObjectMapper($objectMapper)` for a mapper that is
    /// object-mapper aware.
    fn with_object_mapper(
        &self,
        object_mapper: Arc<dyn ObjectMapperInterface>,
    ) -> Option<Arc<dyn ObjectMapperInterface>> {
        let _ = object_mapper;
        None
    }
}

/// A mapper as a PHP object.
#[derive(Clone)]
pub struct MapperObject(pub Arc<dyn ObjectMapperInterface>);

impl fmt::Debug for MapperObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MapperObject")
            .field(&self.0.class())
            .finish()
    }
}

impl PhpObject for MapperObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(INTERFACE)
            || class.eq_ignore_ascii_case(crate::object_mapper_aware_interface::INTERFACE)
                && self.0.with_object_mapper(self.0.clone()).is_some()
    }

    fn methods(&self) -> Vec<String> {
        vec!["map".to_owned(), "withObjectMapper".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<std::result::Result<Value, Thrown>> {
        if name.eq_ignore_ascii_case("map") {
            let Some(Value::Object(source)) = arguments.first() else {
                return Some(Err(Thrown::new(
                    "TypeError",
                    format!(
                        "{}::map(): Argument #1 ($source) must be of type object, {} given",
                        self.0.class(),
                        arguments
                            .first()
                            .map_or_else(|| "null".to_owned(), Value::value_name)
                    ),
                    0,
                )));
            };
            let target = arguments
                .get(1)
                .map_or_else(Target::default, Target::from_value);
            return Some(
                self.0
                    .map(source, target)
                    .map(Value::Object)
                    .map_err(Error::into_thrown),
            );
        }
        if name.eq_ignore_ascii_case("withObjectMapper") {
            let mapper = arguments.first().and_then(mapper_of)?;
            return self
                .0
                .with_object_mapper(mapper)
                .map(|m| Ok(mapper_value(m)));
        }
        None
    }
}

/// The mapper as a PHP value.
pub fn mapper_value(mapper: Arc<dyn ObjectMapperInterface>) -> Value {
    match mapper.php_object() {
        Some(object) => Value::Object(object),
        None => Value::new_object(MapperObject(mapper)),
    }
}

/// A PHP object that implements `ObjectMapperInterface` in PHP: it maps
/// through its own `map()` method.
struct PhpMapper(Object);

impl ObjectMapperInterface for PhpMapper {
    fn map(&self, source: &Object, target: Target) -> Result<Object> {
        match engine::call(
            &self.0,
            "map",
            &[Value::Object(source.clone()), target.to_value()],
        )? {
            Value::Object(mapped) => Ok(mapped),
            other => Err(Thrown::new(
                "TypeError",
                format!(
                    "{}::map(): Return value must be of type object, {} returned",
                    php::debug_type(&self.0),
                    other.value_name()
                ),
                0,
            )
            .into()),
        }
    }

    fn class(&self) -> &str {
        self.0.class()
    }

    fn php_object(&self) -> Option<Object> {
        Some(self.0.clone())
    }
}

/// The mapper a PHP value is: a mapper given as a value, or a PHP object
/// that implements `ObjectMapperInterface`.
pub fn mapper_of(value: &Value) -> Option<Arc<dyn ObjectMapperInterface>> {
    let Value::Object(object) = value else {
        return None;
    };
    if let Some(mapper) = object.downcast_ref::<MapperObject>() {
        return Some(mapper.0.clone());
    }
    php::instance_of(object, INTERFACE)
        .then(|| Arc::new(PhpMapper(object.clone())) as Arc<dyn ObjectMapperInterface>)
}
