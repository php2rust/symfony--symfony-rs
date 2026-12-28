//! Port of Symfony\Component\Validator\Constraints\WordCount.php and
//! WordCountValidator.php: a text with a minimum or maximum number of
//! words, the non-blank parts between ICU's word boundaries
//! ([`crate::php::word_parts`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/WordCount.php Constraints/WordCountValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::php::word_parts::word_parts;

/// The named arguments of `new WordCount(...)`.
#[derive(Debug, Clone, Default)]
pub struct WordCountOptions {
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub locale: Option<String>,
    pub min_message: Option<String>,
    pub max_message: Option<String>,
    pub common: Common,
}

/// `WordCount`.
#[derive(Debug, Clone, PartialEq)]
pub struct WordCount {
    pub base: ConstraintBase,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub locale: Option<String>,
    pub min_message: String,
    pub max_message: String,
}

impl WordCount {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\WordCount";

    pub const TOO_SHORT_ERROR: &'static str = "cc4925df-b5a6-42dd-87f3-21919f349bf3";
    pub const TOO_LONG_ERROR: &'static str = "a951a642-f662-4fad-8761-79250eef74cb";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::TOO_SHORT_ERROR, "TOO_SHORT_ERROR"),
        (Self::TOO_LONG_ERROR, "TOO_LONG_ERROR"),
    ];

    /// `new WordCount(...)`.
    ///
    /// # Errors
    ///
    /// A `MissingOptionsException` without `min` and `max`, a
    /// `ConstraintDefinitionException` for a bound below 1 or `min` above
    /// `max`.
    pub fn new(options: WordCountOptions) -> Result<Self, Error> {
        let (min, max) = (options.min, options.max);
        if min.is_none() && max.is_none() {
            return Err(Error::new(
                Class::MissingOptions(vec!["min".to_owned(), "max".to_owned()]),
                format!(
                    "Either option \"min\" or \"max\" must be given for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        }

        if min.is_some_and(|min| min <= 0) {
            return Err(Self::definition_error(
                "requires the min word count to be a positive integer if set",
            ));
        }

        if max.is_some_and(|max| max <= 0) {
            return Err(Self::definition_error(
                "requires the max word count to be a positive integer if set",
            ));
        }

        if let (Some(min), Some(max)) = (min, max)
            && min > max
        {
            return Err(Self::definition_error(
                "requires the min word count to be less than or equal to the max word count",
            ));
        }

        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            min,
            max,
            locale: options.locale,
            min_message: options.min_message.unwrap_or_else(|| {
                "This value is too short. It should contain at least one word.|This value is too short. It should contain at least {{ min }} words.".to_owned()
            }),
            max_message: options.max_message.unwrap_or_else(|| {
                "This value is too long. It should contain one word.|This value is too long. It should contain {{ max }} words or less.".to_owned()
            }),
        })
    }

    fn definition_error(requirement: &str) -> Error {
        Error::new(
            Class::ConstraintDefinition,
            format!("The \"{}\" constraint {requirement}.", Self::CLASS),
        )
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("min", self.min.map_or(Value::Null, Value::Int));
        properties.insert("max", self.max.map_or(Value::Null, Value::Int));
        properties.insert(
            "locale",
            self.locale.as_deref().map_or(Value::Null, Value::from),
        );
        properties.insert("minMessage", Value::from(self.min_message.as_str()));
        properties.insert("maxMessage", Value::from(self.max_message.as_str()));
        properties
    }
}

impl ClassName for WordCount {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(WordCount {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `WordCountValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WordCountValidator;

/// `trim()`: PHP's default characters.
fn trim(bytes: &[u8]) -> &[u8] {
    let blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b);
    let start = bytes.iter().position(|b| !blank(b)).unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !blank(b))
        .map_or(start, |i| i + 1);
    &bytes[start..end]
}

impl ConstraintValidatorInterface for WordCountValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<WordCount>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.as_bytes().is_empty()) {
            return Ok(());
        }

        let text: PhpString = match value {
            Value::String(string) => string.clone(),
            Value::Object(object) if object.is_stringable() => object
                .to_php_string()
                .unwrap_or_else(|| PhpString::from("")),
            _ => return Err(Error::unexpected_value(value, "string")),
        };

        let words = word_parts(text.as_bytes(), constraint.locale.as_deref())?;

        // erase "blank words" and don't count them as words
        let words_count = words.iter().filter(|word| !trim(word).is_empty()).count();
        let words_count = i64::try_from(words_count).unwrap_or(i64::MAX);

        if let Some(min) = constraint.min
            && words_count < min
        {
            context
                .build_violation(constraint.min_message.as_str())?
                .set_parameter("{{ count }}", Value::Int(words_count))
                .set_parameter("{{ min }}", Value::Int(min))
                .set_plural(min)
                .set_invalid_value(value.clone())
                .add_violation()?;
        } else if let Some(max) = constraint.max
            && words_count > max
        {
            context
                .build_violation(constraint.max_message.as_str())?
                .set_parameter("{{ count }}", Value::Int(words_count))
                .set_parameter("{{ max }}", Value::Int(max))
                .set_plural(max)
                .set_invalid_value(value.clone())
                .add_violation()?;
        }
        Ok(())
    }
}
