//! Port of Symfony\Component\Validator\Violation\ConstraintViolationBuilder.php:
//! builds a violation step by step, then translates its message and adds
//! it to the list.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Violation/ConstraintViolationBuilder.php Violation/ConstraintViolationBuilderInterface.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_translation_contracts::{TranslatorInterface, strtr};

use crate::constraint::ConstraintRef;
use crate::constraint_violation::{ConstraintViolation, Message};
use crate::constraint_violation_list::ConstraintViolationList;
use crate::exception::Error;
use crate::util::property_path;

/// The translation domain of messages (`string|false|null`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TranslationDomain {
    /// `null`: the translator's default domain.
    #[default]
    Default,
    /// A domain name.
    Domain(String),
    /// `false`: messages are not translated, only their parameters
    /// replaced.
    Disabled,
}

impl TranslationDomain {
    /// `strtr($message, $parameters)` without a domain, else
    /// `$translator->trans($message, $parameters, $domain)`.
    pub fn translate(
        &self,
        translator: &dyn TranslatorInterface,
        message: &Message,
        parameters: &PhpArray,
    ) -> Result<Message, Error> {
        let template = message.to_php_string();
        let translated = match self {
            Self::Disabled => strtr(template.as_bytes(), parameters)?,
            Self::Default => translator.trans(Some(template.as_bytes()), parameters, None, None)?,
            Self::Domain(domain) => {
                translator.trans(Some(template.as_bytes()), parameters, Some(domain), None)?
            }
        };
        Ok(Message::String(translated))
    }
}

/// `ConstraintViolationBuilder`.
pub struct ConstraintViolationBuilder<'a> {
    violations: &'a mut ConstraintViolationList,
    constraint: Option<ConstraintRef>,
    message: Message,
    parameters: PhpArray,
    root: Value,
    property_path: String,
    invalid_value: Value,
    translator: &'a dyn TranslatorInterface,
    translation_domain: TranslationDomain,
    plural: Option<i64>,
    code: Option<String>,
    cause: Value,
}

impl<'a> ConstraintViolationBuilder<'a> {
    /// `new ConstraintViolationBuilder($violations, $constraint, $message,
    /// $parameters, $root, $propertyPath, $invalidValue, $translator,
    /// $translationDomain)`.
    #[expect(
        clippy::too_many_arguments,
        reason = "upstream's constructor takes these arguments"
    )]
    pub fn new(
        violations: &'a mut ConstraintViolationList,
        constraint: Option<ConstraintRef>,
        message: impl Into<Message>,
        parameters: PhpArray,
        root: Value,
        property_path: Option<&str>,
        invalid_value: Value,
        translator: &'a dyn TranslatorInterface,
        translation_domain: TranslationDomain,
    ) -> Self {
        Self {
            violations,
            constraint,
            message: message.into(),
            parameters,
            root,
            property_path: property_path.unwrap_or_default().to_owned(),
            invalid_value,
            translator,
            translation_domain,
            plural: None,
            code: None,
            cause: Value::Null,
        }
    }

    /// `atPath($path)`.
    #[must_use]
    pub fn at_path(mut self, path: &str) -> Self {
        self.property_path = property_path::append(&self.property_path, path);
        self
    }

    /// `setParameter($key, $value)`: a string, a number, a `\Stringable`
    /// or a date, kept as it is given.
    #[must_use]
    pub fn set_parameter(mut self, key: &str, value: impl Into<Value>) -> Self {
        // `string|int|float|...`: PHP's coercive mode turns a boolean into
        // an int.
        let value = match value.into() {
            Value::Bool(value) => Value::Int(i64::from(value)),
            other => other,
        };
        self.parameters.insert(key, value);
        self
    }

    /// `setParameters($parameters)`.
    #[must_use]
    pub fn set_parameters(mut self, parameters: PhpArray) -> Self {
        self.parameters = parameters;
        self
    }

    /// `setTranslationDomain($translationDomain)`.
    #[must_use]
    pub fn set_translation_domain(mut self, translation_domain: &str) -> Self {
        self.translation_domain = TranslationDomain::Domain(translation_domain.to_owned());
        self
    }

    /// `disableTranslation()`.
    #[must_use]
    pub fn disable_translation(mut self) -> Self {
        self.translation_domain = TranslationDomain::Disabled;
        self
    }

    /// `setInvalidValue($invalidValue)`.
    #[must_use]
    pub fn set_invalid_value(mut self, invalid_value: Value) -> Self {
        self.invalid_value = invalid_value;
        self
    }

    /// `setPlural($number)`.
    #[must_use]
    pub const fn set_plural(mut self, number: i64) -> Self {
        self.plural = Some(number);
        self
    }

    /// `setCode($code)`.
    #[must_use]
    pub fn set_code(mut self, code: &str) -> Self {
        self.code = Some(code.to_owned());
        self
    }

    /// `setCause($cause)`.
    #[must_use]
    pub fn set_cause(mut self, cause: Value) -> Self {
        self.cause = cause;
        self
    }

    /// `addViolation()`.
    pub fn add_violation(mut self) -> Result<(), Error> {
        self.add_and_keep()?;
        Ok(())
    }

    /// `addViolation()`, keeping the builder for another call (upstream's
    /// builder can add the same violation twice).
    pub fn add_and_keep(&mut self) -> Result<(), Error> {
        let parameters = match self.plural {
            None => self.parameters.clone(),
            Some(plural) => {
                let mut parameters = PhpArray::new();
                parameters.insert("%count%", Value::Int(plural));
                for (key, value) in self.parameters.iter() {
                    if !parameters.contains_key(key) {
                        parameters.insert(Key::clone(key), value.clone());
                    }
                }
                parameters
            }
        };
        let translated =
            self.translation_domain
                .translate(self.translator, &self.message, &parameters)?;
        self.violations.push(
            ConstraintViolation::new(
                translated,
                Some(self.message.to_php_string()),
                self.parameters.clone(),
                self.root.clone(),
                Some(self.property_path.clone()),
                self.invalid_value.clone(),
            )
            .with_plural(self.plural)
            .with_code(self.code.clone())
            .with_constraint(self.constraint.clone())
            .with_cause(self.cause.clone()),
        );
        Ok(())
    }
}
