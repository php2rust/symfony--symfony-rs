//! Port of Symfony\Component\Validator\Mapping\Loader\AbstractLoader.php:
//! what the file loaders share, the namespace aliases and
//! `newConstraint()`.
//!
//! A constraint is built through the registry of
//! [`crate::constraints::arguments`]: `new $className(...$options)` binds
//! the options as PHP binds arguments.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Mapping/Loader/AbstractLoader.php

use php2rs_compatibility_tools::value::Value;
use symfony_type_info::class_table;

use crate::ConstraintRef;
use crate::constraints::arguments::{self, Arguments};
use crate::exception::{Class, Error};

/// `AbstractLoader::DEFAULT_NAMESPACE`.
pub const DEFAULT_NAMESPACE: &str = "\\Symfony\\Component\\Validator\\Constraints\\";

/// The state of `AbstractLoader`: the namespace aliases.
#[derive(Debug, Clone, Default)]
pub struct AbstractLoader {
    namespaces: Vec<(String, String)>,
}

impl AbstractLoader {
    /// `addNamespaceAlias($alias, $namespace)`.
    pub fn add_namespace_alias(&mut self, alias: &str, namespace: &str) {
        match self.namespaces.iter_mut().find(|(a, _)| a == alias) {
            Some((_, existing)) => namespace.clone_into(existing),
            None => self
                .namespaces
                .push((alias.to_owned(), namespace.to_owned())),
        }
    }

    /// `newConstraint($name, $options)`: `null` options build the
    /// constraint without arguments, an array is unpacked as the
    /// arguments, any other value is the one argument.
    ///
    /// # Errors
    ///
    /// A `MappingException` for an undefined namespace prefix, PHP's
    /// `Error` for an unknown class, and what binding the arguments and
    /// the constructor throw.
    pub fn new_constraint(&self, name: &str, options: Value) -> Result<ConstraintRef, Error> {
        let class_name = if name.contains('\\')
            && (arguments::is_constraint_class(name) || class_table::class_exists(name))
        {
            name.to_owned()
        } else if let Some((prefix, class_name)) = name.split_once(':') {
            let Some((_, namespace)) = self.namespaces.iter().find(|(a, _)| a == prefix) else {
                return Err(Error::new(
                    Class::Mapping,
                    format!("Undefined namespace prefix \"{prefix}\"."),
                ));
            };
            format!("{namespace}{class_name}")
        } else {
            format!("{DEFAULT_NAMESPACE}{name}")
        };

        let arguments = match options {
            Value::Null => Arguments::new(),
            Value::Array(options) => Arguments::unpack(&options)?,
            option => Arguments::positional([option]),
        };
        arguments::new_constraint(&class_name, arguments)
    }
}

/// The constraint a loader passes to `addConstraint()` and the other
/// methods typed `Constraint $constraint`.
///
/// # Errors
///
/// PHP's `TypeError` for a value that is not a constraint.
#[cfg(any(feature = "yaml", feature = "xml"))]
pub(crate) fn constraint_argument(value: &Value, method: &str) -> Result<ConstraintRef, Error> {
    if let Value::Object(object) = value
        && let Some(constraint) = object.downcast_ref::<crate::validator::ConstraintObject>()
    {
        return Ok(constraint.0.clone());
    }
    Err(Error::php(php2rs_compatibility_tools::value::Thrown::new(
        "TypeError",
        format!(
            "Symfony\\Component\\Validator\\Mapping\\ClassMetadata::{method}(): Argument #{} ($constraint) must be of type Symfony\\Component\\Validator\\Constraint, {} given",
            if method == "addConstraint" { 1 } else { 2 },
            value.debug_type()
        ),
        0,
    )))
}
