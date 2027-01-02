//! Port of Symfony\Component\Validator\Constraints\Regex.php and
//! RegexValidator.php: the value matches (or, with `match: false`, does
//! not match) a `preg_match()` pattern.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/Regex.php Constraints/RegexValidator.php

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, Normalizer, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};

/// The named arguments of `new Regex(...)`.
#[derive(Debug, Clone, Default)]
pub struct RegexOptions {
    pub pattern: Option<String>,
    pub message: Option<String>,
    pub html_pattern: Option<String>,
    pub r#match: Option<bool>,
    pub normalizer: Option<Normalizer>,
    pub common: Common,
}

/// `Regex`.
#[derive(Debug, Clone, PartialEq)]
pub struct Regex {
    pub base: ConstraintBase,
    pub message: String,
    pub pattern: String,
    pub html_pattern: Option<String>,
    pub r#match: bool,
    pub normalizer: Option<Normalizer>,
}

impl Regex {
    pub const CLASS: &'static str = "Symfony\\Component\\Validator\\Constraints\\Regex";
    pub const REGEX_FAILED_ERROR: &'static str = "de1e3db3-5ed4-4941-aae4-59f3667cc3a3";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] =
        &[(Self::REGEX_FAILED_ERROR, "REGEX_FAILED_ERROR")];

    /// `new Regex(...)`. A normalizer is a callable by its type here, so
    /// upstream's "must be a valid callable" check cannot fail.
    pub fn new(options: RegexOptions) -> Result<Self, Error> {
        let Some(pattern) = options.pattern else {
            return Err(Error::new(
                Class::MissingOptions(vec!["pattern".to_owned()]),
                format!(
                    "The options \"pattern\" must be set for constraint \"{}\".",
                    Self::CLASS
                ),
            ));
        };
        Ok(Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            message: options
                .message
                .unwrap_or_else(|| "This value is not valid.".to_owned()),
            pattern,
            html_pattern: options.html_pattern,
            r#match: options.r#match.unwrap_or(true),
            normalizer: options.normalizer,
        })
    }

    /// `getHtmlPattern()`: the pattern as an HTML5 `pattern` attribute,
    /// when it can be converted.
    pub fn get_html_pattern(&self) -> Option<String> {
        // If htmlPattern is specified, use it
        if let Some(html_pattern) = &self.html_pattern {
            return (!html_pattern.is_empty() && html_pattern != "0").then(|| html_pattern.clone());
        }

        let pattern = self.pattern.as_bytes();
        // Quit if delimiters not at very beginning/end (e.g. when options
        // are passed)
        let (&delimiter, &last) = (pattern.first()?, pattern.last()?);
        if delimiter != last || pattern.len() < 2 {
            return None;
        }

        // Unescape the delimiter
        let inner = &pattern[1..pattern.len() - 1];
        let mut unescaped = Vec::with_capacity(inner.len());
        let mut i = 0;
        while i < inner.len() {
            if inner[i] == b'\\' && inner.get(i + 1) == Some(&delimiter) {
                unescaped.push(delimiter);
                i += 2;
            } else {
                unescaped.push(inner[i]);
                i += 1;
            }
        }
        let pattern = String::from_utf8_lossy(&unescaped).into_owned();

        // If the pattern is inverted, we can wrap it in ((?!pattern).)*
        if !self.r#match {
            return Some(format!("((?!{pattern}).)*"));
        }

        // If the pattern contains an or statement, wrap the pattern in
        // .*(pattern).* and quit. Otherwise we'd need to parse the pattern
        if pattern.contains('|') {
            return Some(format!(".*({pattern}).*"));
        }

        // Trim leading ^, otherwise prepend .*
        let pattern = match pattern.strip_prefix('^') {
            Some(rest) => rest.to_owned(),
            None => format!(".*{pattern}"),
        };

        // Trim trailing $ unless it is escaped, otherwise append .*
        let anchored = pattern.strip_suffix('$').filter(|rest| {
            let backslashes = rest.bytes().rev().take_while(|&byte| byte == b'\\').count();
            backslashes.is_multiple_of(2)
        });
        Some(match anchored {
            Some(rest) => rest.to_owned(),
            None => format!("{pattern}.*"),
        })
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert("message", Value::from(self.message.as_str()));
        properties.insert("pattern", Value::from(self.pattern.as_str()));
        properties.insert(
            "htmlPattern",
            self.html_pattern
                .as_deref()
                .map_or(Value::Null, Value::from),
        );
        properties.insert("match", Value::Bool(self.r#match));
        properties.insert("normalizer", Normalizer::to_value(self.normalizer.as_ref()));
        properties
    }
}

impl ClassName for Regex {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(Regex {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// `preg_match($pattern, $subject)`: `Some(true)` for 1, `Some(false)`
/// for 0, `None` for `false` (PHP warns of a pattern it cannot compile,
/// and fails at the backtracking limit).
pub(crate) fn preg_match(pattern: &str, subject: &[u8]) -> Result<Option<bool>, Error> {
    match Pcre::new(pattern.as_bytes()) {
        Ok(pcre) => Ok(pcre.is_match(subject).ok()),
        Err(PcreError::Compile(_)) => Ok(None),
        Err(error @ PcreError::Unsupported(_)) => {
            Err(Error::php(Thrown::new("Unsupported", error.to_string(), 0)))
        }
    }
}

/// `RegexValidator`.
#[derive(Debug, Clone, Copy, Default)]
pub struct RegexValidator;

impl ConstraintValidatorInterface for RegexValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Regex>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let mut string = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));

        if let Some(normalizer) = &constraint.normalizer {
            string = normalizer
                .call(&string)?
                .to_php_string()
                .unwrap_or_default();
        }

        let expected_result = constraint.r#match;

        if preg_match(&constraint.pattern, string.as_bytes())? != Some(expected_result) {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ value }}",
                    format_value(&Value::String(string), Format::NONE),
                )
                .set_parameter("{{ pattern }}", constraint.pattern.as_str())
                .set_code(Regex::REGEX_FAILED_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
