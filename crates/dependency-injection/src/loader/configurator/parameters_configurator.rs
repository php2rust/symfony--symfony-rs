//! Port of ParametersConfigurator.php (`$container->parameters()`), with
//! symfony/config's `ParamConfigurator` (`param('name')`) as a value.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Loader/Configurator/ParametersConfigurator.php

use std::fmt;

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::{is_a, process_value};
use crate::dumper::EXPRESSION;
use crate::exception::{Error, Result};
use crate::loader::{SharedContainer, lock};
use crate::object::object_value;

pub(crate) const PARAM_CONFIGURATOR: &str = "Symfony\\Component\\Config\\Loader\\ParamConfigurator";

/// `Symfony\Component\Config\Loader\ParamConfigurator` as a PHP value:
/// `%name%` once cast to a string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamConfigurator(symfony_config::loader::ParamConfigurator, String);

impl ParamConfigurator {
    /// `new ParamConfigurator($name)`.
    pub fn new(name: &str) -> Self {
        Self(
            symfony_config::loader::ParamConfigurator::new(name),
            name.to_string(),
        )
    }
}

/// `__toString()`.
impl fmt::Display for ParamConfigurator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.0.to_string()))
    }
}

impl PhpObject for ParamConfigurator {
    fn class(&self) -> &'static str {
        PARAM_CONFIGURATOR
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("name", Value::from(self.1.as_str()));
        properties
    }

    fn to_php_string(&self) -> Option<PhpString> {
        Some(PhpString::from(self.0.to_string()))
    }
}

impl From<ParamConfigurator> for Value {
    fn from(param: ParamConfigurator) -> Self {
        object_value(param)
    }
}

/// `ParametersConfigurator`.
#[derive(Clone)]
pub struct ParametersConfigurator {
    container: SharedContainer,
}

impl ParametersConfigurator {
    pub const FACTORY: &'static str = "parameters";

    /// `new ParametersConfigurator($container)`.
    pub fn new(container: SharedContainer) -> Self {
        Self { container }
    }

    /// `set($name, $value)`.
    pub fn set(self, name: &str, value: impl Into<Value>) -> Result<Self> {
        let value = value.into();
        if is_a(&value, EXPRESSION) {
            return Err(Error::invalid_argument(format!(
                "Using an expression in parameter \"{name}\" is not allowed."
            )));
        }
        let value = process_value(value, true)?;
        lock(&self.container).set_parameter(name, value)?;
        Ok(self)
    }

    /// `__invoke($name, $value)`.
    pub fn invoke(self, name: &str, value: impl Into<Value>) -> Result<Self> {
        self.set(name, value)
    }
}
