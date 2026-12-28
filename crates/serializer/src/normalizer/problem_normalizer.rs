//! Port of Symfony\Component\Serializer\Normalizer\ProblemNormalizer.php:
//! a `FlattenException` as an RFC 7807 problem (`type`, `title`,
//! `status`, `detail`), with the violations of a failed request payload.
//!
//! The classes of other components are read as PHP objects: a
//! `FlattenException` through its getters, the `exception` of the context
//! through `instanceof` and `getPrevious()` / `getViolations()`, the
//! translator through `trans()`. A serializer exception in a kernel
//! exception is an [`ErrorObject`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/ProblemNormalizer.php

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use super::{NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::{Class, Error, ErrorObject};
use crate::{Context, Link, LinkSlot, Result, SerializerAwareInterface, SerializerComponent, php};

/// `ProblemNormalizer::TITLE`.
pub const TITLE: &str = "title";
/// `ProblemNormalizer::TYPE`.
pub const TYPE: &str = "type";
/// `ProblemNormalizer::STATUS`.
pub const STATUS: &str = "status";

/// `FlattenException::class`.
const FLATTEN_EXCEPTION: &str = "Symfony\\Component\\ErrorHandler\\Exception\\FlattenException";
/// `HttpExceptionInterface::class`.
const HTTP_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\Exception\\HttpExceptionInterface";
/// `ValidationFailedException::class` (validator).
const VALIDATION_FAILED: &str =
    "Symfony\\Component\\Validator\\Exception\\ValidationFailedException";
/// `ValidationFailedException::class` (messenger).
const MESSAGE_VALIDATION_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\ValidationFailedException";

/// `ProblemNormalizer`.
#[derive(Debug)]
pub struct ProblemNormalizer {
    debug: bool,
    default_context: PhpArray,
    translator: Option<Object>,
    serializer: LinkSlot,
}

impl Default for ProblemNormalizer {
    fn default() -> Self {
        Self::new(false, PhpArray::new(), None)
    }
}

impl ProblemNormalizer {
    /// `new ProblemNormalizer($debug, $defaultContext, $translator)`: the
    /// translator is an object with a `trans()` method.
    pub fn new(debug: bool, default_context: PhpArray, translator: Option<Object>) -> Self {
        Self {
            debug,
            default_context,
            translator,
            serializer: LinkSlot::new(),
        }
    }

    /// `$trans($message, $parameters, 'validators')`: the translator's
    /// `trans()`, or `strtr()`.
    fn trans(&self, message: &str, parameters: &PhpArray) -> Result<Value> {
        if let Some(translator) = &self.translator {
            return translator
                .call_method(
                    "trans",
                    &[
                        Value::from(message),
                        Value::Array(parameters.clone()),
                        Value::from("validators"),
                    ],
                )
                .unwrap_or_else(|| Ok(Value::from(message)))
                .map_err(Error::php);
        }
        let pairs: Vec<(String, String)> = parameters
            .iter()
            .map(|(key, value)| {
                (
                    String::from_utf8_lossy(&key.bytes()).into_owned(),
                    php2rs_compatibility_tools::value::ops::to_string(value)
                        .map_or_else(|_| String::new(), |s| s.to_string_lossy().into_owned()),
                )
            })
            .collect();
        Ok(Value::from(strtr(message, &pairs)))
    }

    /// The `violations` and `detail` of a `PartialDenormalizationException`.
    fn partial_denormalization_error(&self, error: &Error, debug: bool) -> Result<PhpArray> {
        let Some(partial) = error.partial() else {
            return Ok(PhpArray::new());
        };
        let template = "This value should be of type {{ type }}.";
        let mut violations = Vec::new();
        for e in &partial.not_normalizable_errors {
            let (expected_types, use_message) = match &e.class {
                Class::NotNormalizableValue(details) => {
                    (details.expected_types.clone(), details.use_message_for_user)
                }
                _ => (None, false),
            };
            let types = expected_types
                .unwrap_or_else(|| vec!["?".to_owned()])
                .join("|");
            let parameters =
                php2rs_compatibility_tools::value::php_array!["{{ type }}" => types.as_str()];
            let mut violation = php2rs_compatibility_tools::value::php_array![
                "propertyPath" => e.get_path().map_or(Value::Null, Value::from),
                "title" => self.trans(template, &parameters)?,
                "template" => template,
                "parameters" => parameters,
            ];
            if debug || use_message {
                violation.insert("hint", Value::from(e.message.as_str()));
            }
            violations.push(violation);
        }
        if let Some(extra_attributes_error) = &partial.extra_attributes_error {
            let extra_template = "This attribute was not expected.";
            for extra_attribute in extra_attributes_error.get_extra_attributes().unwrap_or(&[]) {
                violations.push(php2rs_compatibility_tools::value::php_array![
                    "propertyPath" => extra_attribute.as_str(),
                    "title" => self.trans(extra_template, &PhpArray::new())?,
                    "template" => extra_template,
                    "parameters" => PhpArray::new(),
                ]);
            }
        }
        let detail: Vec<String> = violations
            .iter()
            .map(|v| {
                let text = |key: &str| {
                    v.get(&key.into())
                        .and_then(|value| {
                            php2rs_compatibility_tools::value::ops::to_string(value).ok()
                        })
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
                };
                format!("{}: {}", text("propertyPath"), text("title"))
            })
            .collect();
        let mut error = PhpArray::new();
        error.insert(TYPE, Value::from("https://symfony.com/errors/validation"));
        error.insert(TITLE, Value::from("Validation Failed"));
        error.insert(
            "violations",
            Value::Array(PhpArray::list(violations.into_iter().map(Value::Array))),
        );
        error.insert("detail", Value::from(detail.join("\n")));
        Ok(error)
    }
}

/// `strtr($message, $pairs)`: at each position the longest key that
/// matches is replaced; replaced text is not searched again.
fn strtr(message: &str, pairs: &[(String, String)]) -> String {
    let mut result = String::new();
    let mut rest = message;
    'outer: while !rest.is_empty() {
        let mut best: Option<&(String, String)> = None;
        for pair in pairs {
            if !pair.0.is_empty()
                && rest.starts_with(pair.0.as_str())
                && best.is_none_or(|b| pair.0.len() > b.0.len())
            {
                best = Some(pair);
            }
        }
        if let Some((key, value)) = best {
            result.push_str(value);
            rest = &rest[key.len()..];
            continue 'outer;
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            result.push(c);
        }
        rest = chars.as_str();
    }
    result
}

/// `$object->$getter()`.
fn get(object: &Object, getter: &str) -> Result<Value> {
    object
        .call_method(getter, &[])
        .unwrap_or(Ok(Value::Null))
        .map_err(Error::php)
}

impl SupportedTypesInterface for ProblemNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(FLATTEN_EXCEPTION.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for ProblemNormalizer {
    fn normalize(&self, data: &Value, format: Option<&str>, context: &Context) -> Result<Value> {
        let Some(object) = data
            .as_object()
            .filter(|object| php::instance_of(object, FLATTEN_EXCEPTION))
        else {
            return Err(Error::invalid_argument(format!(
                "The object must implement \"{FLATTEN_EXCEPTION}\"."
            )));
        };

        let mut error = PhpArray::new();
        // `$context += $this->defaultContext`
        let mut context = context.clone();
        for (key, value) in self.default_context.iter() {
            if context.get(key).is_none() {
                context.insert(key.clone(), value.clone());
            }
        }
        let debug = self.debug && php::non_null(&context, "debug").is_none_or(Value::is_truthy);
        if let Some(exception) = php::non_null(&context, "exception").and_then(Value::as_object)
            && php::instance_of(exception, HTTP_EXCEPTION_INTERFACE)
        {
            let previous = get(exception, "getPrevious")?;
            if let Some(partial) = ErrorObject::error_of(&previous)
                .filter(|e| matches!(e.class, Class::PartialDenormalization(_)))
            {
                error = self.partial_denormalization_error(partial, debug)?;
            } else if let Some(previous) = previous.as_object()
                && (php::instance_of(previous, VALIDATION_FAILED)
                    || php::instance_of(previous, MESSAGE_VALIDATION_FAILED))
                && let Some(serializer) = self.serializer.get()
                && let Some(normalizer) = serializer.as_normalizer()
            {
                let violations = get(previous, "getViolations")?;
                if normalizer.supports_normalization(&violations, format, &context)? {
                    error = match normalizer.normalize(&violations, format, &context)? {
                        Value::Array(array) => array,
                        _ => PhpArray::new(),
                    };
                }
            }
        }

        let take = |error: &PhpArray, key: &str| error.get(&key.into()).cloned();
        let mut problem = PhpArray::new();
        problem.insert(
            TYPE,
            take(&error, TYPE)
                .or_else(|| php::non_null(&context, TYPE).cloned())
                .unwrap_or_else(|| Value::from("https://tools.ietf.org/html/rfc2616#section-10")),
        );
        problem.insert(
            TITLE,
            take(&error, TITLE)
                .or_else(|| php::non_null(&context, TITLE).cloned())
                .unwrap_or_else(|| Value::from("An error occurred")),
        );
        let status = match php::non_null(&context, STATUS) {
            Some(status) => status.clone(),
            None => get(object, "getStatusCode")?,
        };
        problem.insert(STATUS, status);
        let detail = match take(&error, "detail").filter(|v| !matches!(v, Value::Null)) {
            Some(detail) => detail,
            None if debug => get(object, "getMessage")?,
            None => get(object, "getStatusText")?,
        };
        problem.insert("detail", detail);
        // `+ $error`
        for (key, value) in error.iter() {
            if problem.get(key).is_none() {
                problem.insert(key.clone(), value.clone());
            }
        }
        if debug {
            problem.insert("class", get(object, "getClass")?);
            problem.insert("trace", get(object, "getTrace")?);
        }

        Ok(Value::Array(problem))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(php::value_instance_of(data, FLATTEN_EXCEPTION))
    }
}

impl SerializerAwareInterface for ProblemNormalizer {
    fn set_serializer(&self, serializer: Link) {
        self.serializer.set(serializer);
    }
}

impl SerializerComponent for ProblemNormalizer {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\ProblemNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_serializer_aware(&self) -> Option<&dyn SerializerAwareInterface> {
        Some(self)
    }
}
