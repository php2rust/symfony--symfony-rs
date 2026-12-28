//! Port of Symfony\Component\Validator\Constraints\Charset.php and
//! CharsetValidator.php: a string in one of the given character encodings,
//! as `mb_detect_encoding()` ([`crate::php::mb_detect_encoding`]) finds it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Charset.php Constraints/CharsetValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, Names, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::php::mb_detect_encoding::{Encodings, mb_detect_encoding};

/// `Charset`.
#[derive(Debug, Clone, PartialEq)]
pub struct Charset {
    pub base: ConstraintBase,
    /// `array|string $encodings`.
    pub encodings: Names,
    pub message: String,
}

impl Charset {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Charset";

    pub const BAD_ENCODING_ERROR: &'static str = "94c5e58b-f892-4e25-8fd6-9d89c80bfe81";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::BAD_ENCODING_ERROR, "BAD_ENCODING_ERROR")];

    /// `new Charset($encodings, $message, $groups, $payload)`; `encodings`
    /// `None` is the default `[]`.
    ///
    /// # Errors
    ///
    /// A `ConstraintDefinitionException` when `encodings` is an empty array.
    pub fn new(
        encodings: Option<Names>,
        message: Option<String>,
        common: Common,
    ) -> Result<Self, Error> {
        let encodings = encodings.unwrap_or_else(|| Names::Many(Vec::new()));
        if matches!(&encodings, Names::Many(names) if names.is_empty()) {
            return Err(Error::new(
                Class::ConstraintDefinition,
                format!(
                    "The \"{}\" constraint requires at least one encoding.",
                    Self::CLASS
                ),
            ));
        }
        Ok(Self {
            base: ConstraintBase::new(common.groups, common.payload),
            encodings,
            message: message.unwrap_or_else(|| {
                "The detected character encoding is invalid ({{ detected }}). Allowed encodings are {{ encodings }}.".to_owned()
            }),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("encodings", self.encodings.to_value());
        properties.insert("message", Value::from(self.message.as_str()));
        properties
    }
}

impl ClassName for Charset {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Charset {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `CharsetValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CharsetValidator;

impl ConstraintValidatorInterface for CharsetValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Charset>(constraint)?;

        if value.is_null() {
            return Ok(());
        }

        let string: PhpString = match value {
            Value::String(string) => string.clone(),
            Value::Object(object) if object.is_stringable() => object
                .to_php_string()
                .unwrap_or_else(|| PhpString::from("")),
            _ => return Err(Error::unexpected_value(value, "string")),
        };

        let encodings = match &constraint.encodings {
            Names::One(list) => Encodings::List(list),
            Names::Many(names) => Encodings::Names(names),
        };
        let detected = mb_detect_encoding(string.as_bytes(), encodings)?;
        // in_array(..., (array) $constraint->encodings, true): false is
        // never in a list of strings
        let allowed = constraint.encodings.as_slice();
        if !detected.is_some_and(|name| allowed.iter().any(|allowed| allowed == name)) {
            // setParameter() casts false to ''
            let detected =
                mb_detect_encoding(string.as_bytes(), Encodings::DetectOrder)?.unwrap_or_default();
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter("{{ detected }}", Value::from(detected))
                .set_parameter("{{ encodings }}", Value::from(allowed.join(", ")))
                .set_code(Charset::BAD_ENCODING_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
