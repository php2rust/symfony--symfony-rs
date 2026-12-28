//! Port of Symfony\Component\Validator\Constraints\Length.php and
//! LengthValidator.php: the length of a string in bytes, code points or
//! grapheme clusters, between `min` and `max`, in a given charset.
//!
//! `mb_check_encoding()` and `mb_strlen()` are written for the charsets
//! this port knows: UTF-8 (also `utf8`), ASCII, ISO-8859-1, ISO-8859-15 and the code
//! pages of symfony-string's `mb` module. Another name counts as an
//! encoding mbstring does not know (the charset violation).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Length.php Constraints/LengthValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_string::{intl, mb};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The `countUnit` option: `Length::COUNT_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CountUnit {
    Bytes,
    #[default]
    Codepoints,
    Graphemes,
}

impl CountUnit {
    /// The constant's value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bytes => "bytes",
            Self::Codepoints => "codepoints",
            Self::Graphemes => "graphemes",
        }
    }

    /// The unit a `countUnit` string names, or upstream's
    /// `InvalidArgumentException`.
    pub fn from_name(name: &str) -> Result<Self, Error> {
        match name {
            "bytes" => Ok(Self::Bytes),
            "codepoints" => Ok(Self::Codepoints),
            "graphemes" => Ok(Self::Graphemes),
            other => Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "The \"countUnit\" option must be one of the \"{}\"::COUNT_* constants (\"{other}\" given).",
                    Length::CLASS
                ),
            )),
        }
    }
}

/// The named arguments of `new Length(...)`.
#[derive(Debug, Clone, Default)]
pub struct LengthOptions {
    pub exactly: Option<i64>,
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub charset: Option<String>,
    pub normalizer: Option<Normalizer>,
    pub count_unit: Option<CountUnit>,
    pub exact_message: Option<String>,
    pub min_message: Option<String>,
    pub max_message: Option<String>,
    pub charset_message: Option<String>,
    pub common: Common,
}

/// `Length`.
#[derive(Debug, Clone, PartialEq)]
pub struct Length {
    pub base: ConstraintBase,
    pub max_message: String,
    pub min_message: String,
    pub exact_message: String,
    pub charset_message: String,
    pub max: Option<i64>,
    pub min: Option<i64>,
    pub charset: String,
    pub normalizer: Option<Normalizer>,
    pub count_unit: CountUnit,
}

impl Length {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Length";
    pub const TOO_SHORT_ERROR: &'static str = "9ff3fdc4-b214-49db-8718-39c315e33d45";
    pub const TOO_LONG_ERROR: &'static str = "d94b19cc-114f-4f44-9cc4-4138e80a87b9";
    pub const NOT_EQUAL_LENGTH_ERROR: &'static str = "4b6f5c76-22b4-409d-af16-fbe823ba9332";
    pub const INVALID_CHARACTERS_ERROR: &'static str = "35e6a710-aa2e-4719-b58e-24b35749b767";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::TOO_SHORT_ERROR, "TOO_SHORT_ERROR"),
        (Self::TOO_LONG_ERROR, "TOO_LONG_ERROR"),
        (Self::NOT_EQUAL_LENGTH_ERROR, "NOT_EQUAL_LENGTH_ERROR"),
        (Self::INVALID_CHARACTERS_ERROR, "INVALID_CHARACTERS_ERROR"),
    ];

    /// `new Length(...)`.
    pub fn new(options: LengthOptions) -> Result<Self, Error> {
        let (mut min, mut max) = (options.min, options.max);
        if options.exactly.is_some() && min.is_none() && max.is_none() {
            min = options.exactly;
            max = options.exactly;
        }

        let constraint = Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            max_message: options.max_message.unwrap_or_else(|| {
                "This value is too long. It should have {{ limit }} character or less.|This value is too long. It should have {{ limit }} characters or less.".to_owned()
            }),
            min_message: options.min_message.unwrap_or_else(|| {
                "This value is too short. It should have {{ limit }} character or more.|This value is too short. It should have {{ limit }} characters or more.".to_owned()
            }),
            exact_message: options.exact_message.unwrap_or_else(|| {
                "This value should have exactly {{ limit }} character.|This value should have exactly {{ limit }} characters.".to_owned()
            }),
            charset_message: options.charset_message.unwrap_or_else(|| {
                "This value does not match the expected {{ charset }} charset.".to_owned()
            }),
            max,
            min,
            charset: options.charset.unwrap_or_else(|| "UTF-8".to_owned()),
            normalizer: options.normalizer,
            count_unit: options.count_unit.unwrap_or_default(),
        };

        if constraint.min.is_none() && constraint.max.is_none() {
            return Err(Error::new(
                Class::MissingOptions(vec!["min".to_owned(), "max".to_owned()]),
                format!(
                    "Either option \"min\" or \"max\" must be given for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        }
        Ok(constraint)
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("maxMessage", Value::from(self.max_message.as_str()));
        properties.insert("minMessage", Value::from(self.min_message.as_str()));
        properties.insert("exactMessage", Value::from(self.exact_message.as_str()));
        properties.insert("charsetMessage", Value::from(self.charset_message.as_str()));
        properties.insert("max", self.max.map_or(Value::Null, Value::Int));
        properties.insert("min", self.min.map_or(Value::Null, Value::Int));
        properties.insert("charset", Value::from(self.charset.as_str()));
        properties.insert("normalizer", Normalizer::to_value(self.normalizer.as_ref()));
        properties.insert("countUnit", Value::from(self.count_unit.as_str()));
        properties
    }
}

impl ClassName for Length {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Length {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// A charset this port can check and count in.
pub(crate) enum Charset {
    Utf8,
    /// A charset of one byte per character that accepts every byte.
    SingleByte,
    /// ASCII: bytes below 0x80.
    Ascii,
}

impl Charset {
    /// The charset mbstring means by `name`, if this port knows it.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "utf-8" | "utf8" => Some(Self::Utf8),
            "ascii" | "us-ascii" => Some(Self::Ascii),
            "iso-8859-1" | "latin1" | "iso-8859-15" | "latin9" => Some(Self::SingleByte),
            _ => mb::CodePage::from_name(name).map(|_| Self::SingleByte),
        }
    }

    /// `mb_check_encoding($s, $charset)`.
    pub(crate) fn check(&self, s: &[u8]) -> bool {
        match self {
            Self::Utf8 => std::str::from_utf8(s).is_ok(),
            Self::Ascii => s.is_ascii(),
            Self::SingleByte => true,
        }
    }

    /// `mb_strlen($s, $charset)` of a string [`Self::check`] accepts.
    pub(crate) fn strlen(&self, s: &[u8]) -> usize {
        match self {
            Self::Utf8 => std::str::from_utf8(s).map_or(0, mb::strlen),
            Self::Ascii | Self::SingleByte => s.len(),
        }
    }
}

/// `LengthValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LengthValidator;

impl ConstraintValidatorInterface for LengthValidator {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept whole to compare"
    )]
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Length>(constraint)?;

        if value.is_null() {
            return Ok(());
        }

        let string_value: PhpString = match value {
            Value::Object(object) => object
                .to_php_string()
                .ok_or_else(|| Error::unexpected_value(value, "string"))?,
            Value::Array(_) | Value::Resource(_) => {
                return Err(Error::unexpected_value(value, "string"));
            }
            scalar => scalar.to_php_string().unwrap_or_default(),
        };

        let string_value = match &constraint.normalizer {
            Some(normalizer) => normalizer
                .call(&string_value)?
                .to_php_string()
                .unwrap_or_default(),
            None => string_value,
        };
        let bytes = string_value.as_bytes();

        let charset = Charset::from_name(&constraint.charset);
        let invalid_charset = charset.as_ref().is_none_or(|charset| !charset.check(bytes));

        let length = match (&charset, invalid_charset) {
            (Some(charset), false) => match constraint.count_unit {
                CountUnit::Bytes => Some(bytes.len()),
                CountUnit::Codepoints => Some(charset.strlen(bytes)),
                CountUnit::Graphemes => std::str::from_utf8(bytes).ok().map(intl::strlen),
            },
            _ => Some(0),
        };

        let Some(length) = length.filter(|_| !invalid_charset) else {
            context
                .build_violation(constraint.charset_message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(string_value.clone()), Format::NONE),
                )
                .set_parameter("{{ charset }}", constraint.charset.as_str())
                .set_invalid_value(value.clone())
                .set_code(Length::INVALID_CHARACTERS_ERROR)
                .add_violation()?;
            return Ok(());
        };
        let length = i64::try_from(length).unwrap_or(i64::MAX);
        let exactly_option_enabled = constraint.min == constraint.max;

        if let Some(max) = constraint.max
            && length > max
        {
            let message = if exactly_option_enabled {
                &constraint.exact_message
            } else {
                &constraint.max_message
            };
            let mut builder = context.build_violation(message.as_str())?;
            if let Some(min) = constraint.min {
                builder = builder.set_parameter("{{ min }}", min);
            }
            builder
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(string_value), Format::NONE),
                )
                .set_parameter("{{ limit }}", max)
                .set_parameter("{{ max }}", max)
                .set_parameter("{{ value_length }}", length)
                .set_invalid_value(value.clone())
                .set_plural(max)
                .set_code(if exactly_option_enabled {
                    Length::NOT_EQUAL_LENGTH_ERROR
                } else {
                    Length::TOO_LONG_ERROR
                })
                .add_violation()?;
            return Ok(());
        }

        if let Some(min) = constraint.min
            && length < min
        {
            let message = if exactly_option_enabled {
                &constraint.exact_message
            } else {
                &constraint.min_message
            };
            let mut builder = context.build_violation(message.as_str())?;
            if let Some(max) = constraint.max {
                builder = builder.set_parameter("{{ max }}", max);
            }
            builder
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(string_value), Format::NONE),
                )
                .set_parameter("{{ limit }}", min)
                .set_parameter("{{ min }}", min)
                .set_parameter("{{ value_length }}", length)
                .set_invalid_value(value.clone())
                .set_plural(min)
                .set_code(if exactly_option_enabled {
                    Length::NOT_EQUAL_LENGTH_ERROR
                } else {
                    Length::TOO_SHORT_ERROR
                })
                .add_violation()?;
        }
        Ok(())
    }
}
