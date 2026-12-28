//! Port of Symfony\Component\DependencyInjection\Config\ContainerParametersResource.php:
//! the container parameters a cache depends on.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Config/ContainerParametersResource.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_config::resource::{ResourceInterface, xxh128};
use symfony_config::{Class, Error};

/// `Symfony\Component\DependencyInjection\Config\ContainerParametersResource`.
pub const CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Config\\ContainerParametersResource";

/// `ContainerParametersResource`.
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerParametersResource {
    parameters: PhpArray,
}

impl ContainerParametersResource {
    /// `new ContainerParametersResource($parameters)`.
    pub const fn new(parameters: PhpArray) -> Self {
        Self { parameters }
    }

    /// The resource `unserialize()` restores from
    /// [`ResourceInterface::serialize`].
    pub fn from_serialized(data: &PhpArray) -> Result<Self, Error> {
        match data.get(&Key::from("parameters")) {
            Some(Value::Array(parameters)) => Ok(Self::new(parameters.clone())),
            Some(other) => Err(Error::new(
                Class::TypeError,
                format!(
                    "Cannot assign {} to property {CLASS}::$parameters of type array",
                    other.debug_type()
                ),
            )),
            None => Err(Error::new(
                Class::Error,
                format!(
                    "Typed property {CLASS}::$parameters must not be accessed before initialization"
                ),
            )),
        }
    }

    /// `getParameters()`.
    pub const fn get_parameters(&self) -> &PhpArray {
        &self.parameters
    }
}

impl ResourceInterface for ContainerParametersResource {
    fn class(&self) -> &str {
        CLASS
    }

    /// `'container_parameters_'.hash('xxh128', serialize($parameters))`.
    fn to_string(&self) -> Vec<u8> {
        let serialized = php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(
            self.parameters.clone(),
        ));
        [
            b"container_parameters_".as_slice(),
            &xxh128(serialized.as_bytes()),
        ]
        .concat()
    }

    fn serialize(&self) -> Result<PhpArray, Error> {
        Ok(php_array!["parameters" => Value::Array(self.parameters.clone())])
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}
