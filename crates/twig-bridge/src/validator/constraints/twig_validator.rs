//! Port of Symfony\Bridge\Twig\Validator\Constraints\TwigValidator.php:
//! a value is valid when the environment tokenizes and parses it.
//!
//! The environment is the `twig` service ([`EnvironmentObject`]). Upstream
//! swaps the environment's loader for an `ArrayLoader` of the value while
//! it parses; parsing loads no other template, so the loader is kept.
//! With `skipDeprecations: false`, upstream's error handler throws a Twig
//! `Error` at the first deprecation; here the deprecations of the parse
//! are collected and the first one makes that error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Validator/Constraints/TwigValidator.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};
use regex::bytes::Regex;
use symfony_validator::constraint::Constraint;
use symfony_validator::constraint_validator::ConstraintValidatorInterface;
use symfony_validator::constraints::expect_constraint;
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::exception::Error;
use twig::Source;
use twig::error::ErrorKind;

use super::Twig;
use crate::service::EnvironmentObject;

/// ` at line (\d+)[ .]` in a deprecation message.
static AT_LINE: LazyLock<Regex> = LazyLock::new(|| {
    #[expect(clippy::unwrap_used, reason = "a constant pattern")]
    Regex::new(r" at line (\d+)[ .]").unwrap()
});

/// `class TwigValidator extends ConstraintValidator`.
#[derive(Debug)]
pub struct TwigValidator {
    twig: Arc<EnvironmentObject>,
}

impl TwigValidator {
    /// `TwigValidator::class`.
    pub const CLASS: &'static str = "Symfony\\Bridge\\Twig\\Validator\\Constraints\\TwigValidator";

    /// `new TwigValidator($twig)`.
    #[must_use]
    pub fn new(twig: Arc<EnvironmentObject>) -> Self {
        Self { twig }
    }

    /// `$this->twig->parse($this->twig->tokenize(new Source($value, '')))`,
    /// with the deprecations it triggers when `collect_deprecations`.
    fn parse(
        &self,
        value: &[u8],
        collect_deprecations: bool,
    ) -> Result<Result<(), twig::Error>, Error> {
        let parse = || {
            self.twig.with_environment(|environment| {
                Ok(environment
                    .tokenize(Source::new(value.to_vec(), ""))
                    .and_then(|stream| environment.parse(stream))
                    .map(|_| ()))
            })
        };
        let (result, deprecations) = if collect_deprecations {
            symfony_deprecation_contracts::collect(parse)
        } else {
            (parse(), Vec::new())
        };
        let result = result.map_err(|e| {
            Error::php(Thrown::new(
                e.class(),
                PhpString::from(e.message().to_vec()),
                0,
            ))
        })?;
        if result.is_ok()
            && let Some(deprecation) = deprecations.into_iter().next()
        {
            // throw new Error($message, $templateLine)
            let message = deprecation.message;
            let template_line = AT_LINE
                .captures(&message)
                .and_then(|captures| std::str::from_utf8(&captures[1]).ok()?.parse().ok())
                .unwrap_or(0);
            return Ok(Err(twig::Error::new(
                ErrorKind::Error,
                message,
                template_line,
                None,
            )));
        }
        Ok(result)
    }
}

impl ConstraintValidatorInterface for TwigValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<Twig>(constraint)?;

        let value: PhpString = match value {
            Value::Null => return Ok(()),
            Value::String(string) if string.is_empty() => return Ok(()),
            Value::Object(object) => object
                .to_php_string()
                .ok_or_else(|| Error::unexpected_value(value, "string"))?,
            Value::Array(_) | Value::Resource(_) => {
                return Err(Error::unexpected_value(value, "string"));
            }
            scalar => scalar.to_php_string().unwrap_or_default(),
        };
        if let Err(e) = self.parse(value.as_bytes(), !constraint.skip_deprecations)? {
            context
                .build_violation(constraint.message.as_str())?
                .set_parameter(
                    "{{ error }}",
                    Value::String(PhpString::from(e.message().to_vec())),
                )
                .set_parameter("{{ line }}", Value::Int(e.template_line()))
                .set_code(Twig::INVALID_TWIG_ERROR)
                .add_violation()?;
        }
        Ok(())
    }
}
