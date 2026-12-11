//! Port of Symfony\Component\Validator\Constraints\Yaml.php and
//! YamlValidator.php: a string that symfony/yaml parses.
//!
//! The parser is symfony-yaml's (feature `yaml`; upstream has symfony/yaml
//! in require-dev only). Without the feature, `new Yaml()` gives upstream's
//! `LogicException` for a missing component.
//!
//! The validator's error handler turns a deprecation that the parse
//! triggers into a `ParseException`; the Rust parser triggers none (its
//! `unserialize()` of `!php/object` values runs no user code), so that
//! path is not ported.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Yaml.php Constraints/YamlValidator.php

use php_value::{PhpArray, PhpString, Value};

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
#[derive(Debug, Clone, Copy, Default)]
pub struct YamlValidator;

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
            let mut parser = symfony_yaml::parser::Parser::new();
            let flags = symfony_yaml::Flags(u32::try_from(constraint.flags).unwrap_or(0));
            if let Err(e) = parser.parse(value.as_bytes(), flags) {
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
