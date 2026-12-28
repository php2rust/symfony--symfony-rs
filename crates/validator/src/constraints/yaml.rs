//! Port of Symfony\Component\Validator\Constraints\Yaml.php and
//! YamlValidator.php: a string that symfony/yaml parses.
//!
//! The parser is symfony-yaml's (feature `yaml`; upstream has symfony/yaml
//! in require-dev only). Without the feature, `new Yaml()` gives upstream's
//! `LogicException` for a missing component.
//!
//! The validator's error handler turns an `E_USER_DEPRECATED` that the
//! parse triggers (a class's `__unserialize()` for a `!php/object` value)
//! into a `ParseException`, which the parser gives its line and snippet.
//! The classes `!php/object` may create are those of the environment
//! given to [`YamlValidator::with_environment`] (PHP's defined classes).
//! An earlier error handler is not asked for the other errors (the
//! handlers of `php2rs_compatibility_tools::value::error_handler` are only restored); they are
//! left to PHP's standard handler, which writes nothing here.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Yaml.php Constraints/YamlValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;

/// The named arguments of `new Yaml(...)`.
#[derive(Debug, Clone, Default)]
pub struct YamlOptions {
    pub message: Option<String>,
    /// A mask of symfony/yaml's `Yaml::PARSE_*` flags.
    pub flags: Option<i64>,
    pub common: Common,
}

/// `Yaml`.
#[derive(Debug, Clone, PartialEq)]
pub struct Yaml {
    pub base: ConstraintBase,
    pub message: String,
    pub flags: i64,
}

impl Yaml {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Yaml";

    pub const INVALID_YAML_ERROR: &'static str = "63313a31-837c-42bb-99eb-542c76aacc48";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::INVALID_YAML_ERROR, "INVALID_YAML_ERROR")];

    /// `new Yaml(...)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` without the `yaml` feature.
    pub fn new(options: YamlOptions) -> Result<Self, Error> {
        if !cfg!(feature = "yaml") {
            return Err(Error::new(
                crate::exception::Class::Logic,
                "The Yaml component is required to use the Yaml constraint. Try running \"composer require symfony/yaml\".",
            ));
        }

        Ok(Self {
            message: options
                .message
                .unwrap_or_else(|| "This value is not valid YAML.".to_owned()),
            flags: options.flags.unwrap_or(0),
            base: ConstraintBase::new(options.common.groups, options.common.payload),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("flags", Value::Int(self.flags));
        properties
    }
}

impl ClassName for Yaml {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Yaml {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `YamlValidator`.
#[derive(Debug, Clone, Default)]
pub struct YamlValidator {
    /// The constants and classes the parser sees.
    #[cfg(feature = "yaml")]
    environment: Option<std::sync::Arc<symfony_yaml::Environment>>,
}

impl YamlValidator {
    /// A validator whose parser creates the classes of `environment` for
    /// `!php/object` values.
    #[cfg(feature = "yaml")]
    #[must_use]
    pub fn with_environment(environment: std::sync::Arc<symfony_yaml::Environment>) -> Self {
        Self {
            environment: Some(environment),
        }
    }
}

impl ConstraintValidatorInterface for YamlValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Yaml>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let value = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        #[cfg(feature = "yaml")]
        {
            use php2rs_compatibility_tools::value::error_handler::{self, E_ALL, ErrorLevel};

            let mut parser = self.environment.clone().map_or_else(
                symfony_yaml::parser::Parser::new,
                symfony_yaml::parser::Parser::with_environment,
            );
            let flags = symfony_yaml::Flags(u32::try_from(constraint.flags).unwrap_or(0));
            // @see \Symfony\Component\Yaml\Command\LintCommand::validate(); the
            // line given here is replaced by the parser's, which catches the
            // exception and sets its line and snippet
            let result = error_handler::with_handler(
                E_ALL,
                |error| {
                    if error.level == ErrorLevel::UserDeprecated {
                        let message = error.message.to_string_lossy().into_owned();
                        return Err(symfony_yaml::ParseException::new(message, -1, None, None)
                            .into_thrown());
                    }
                    Ok(false)
                },
                || parser.parse(value.as_bytes(), flags),
            );
            if let Err(e) = result {
                context
                    .build_violation(constraint.message.as_str())?
                    .set_parameter("{{ error }}", Value::String(e.get_message().clone()))
                    .set_parameter("{{ line }}", Value::Int(e.get_parsed_line()))
                    .set_code(Yaml::INVALID_YAML_ERROR)
                    .add_violation()?;
            }
        }
        #[cfg(not(feature = "yaml"))]
        let _ = (value, context, constraint);
        Ok(())
    }
}
