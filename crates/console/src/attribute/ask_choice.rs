//! Port of Symfony\Component\Console\Attribute\AskChoice.php:
//! `#[AskChoice]` on an `#[Argument]` parameter or property asks the user
//! to pick its value from a list (explicit choices or the cases of its
//! backed enum) when the command runs interactively and the value is
//! missing.
//!
//! As for `#[Ask]`, the closure PHP builds in `tryFrom()` is
//! [`AskChoice::interact`], run with the object that owns the member.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Attribute/AskChoice.php

use std::sync::Arc;

use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::attribute::ask::InteractiveMember;
use crate::attribute::reflection::reflection_member::{
    AttributeKind, MemberAttribute, ReflectionMember,
};
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;
use crate::output::output::OutputInterface;
use crate::question::question::{Callback, Question};
use crate::style::symfony_style::SymfonyStyle;

/// What gives the choices: a list, or a callable that returns one.
#[derive(Clone)]
pub enum Choices {
    /// `array<string|int|float>`.
    List(PhpArray),
    /// `callable(): array<string|int|float>`.
    Closure(Arc<dyn Fn() -> Result<PhpArray> + Send + Sync>),
}

impl Default for Choices {
    fn default() -> Self {
        Self::List(PhpArray::new())
    }
}

/// `#[AskChoice]`.
#[derive(Clone)]
pub struct AskChoice {
    /// The question to ask the user.
    pub question: String,
    /// The list of available choices (leave empty to use enum cases).
    pub choices: Choices,
    /// The default answer to return if the user enters nothing.
    pub default: Value,
    /// The error message when the answer is invalid.
    pub error_message: String,
    /// The prompt displayed before the user input.
    pub prompt: String,
    /// The validator for the answer.
    pub validator: Option<Callback>,
    /// The maximum number of attempts allowed to answer the question;
    /// `None` means an unlimited number of attempts.
    pub max_attempts: Option<i64>,
    member: InteractiveMember,
    is_backed_enum: bool,
}

impl std::fmt::Debug for AskChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AskChoice")
            .field("question", &self.question)
            .field("member", &self.member)
            .finish_non_exhaustive()
    }
}

impl AskChoice {
    /// `AskChoice::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Attribute\\AskChoice";

    /// `new AskChoice($question, $choices)`.
    pub fn new(question: &str, choices: impl IntoIterator<Item = impl Into<Value>>) -> Self {
        Self {
            question: question.to_owned(),
            choices: Choices::List(PhpArray::list(choices.into_iter().map(Into::into))),
            default: Value::Null,
            error_message: "Value \"%s\" is invalid".to_owned(),
            prompt: " > ".to_owned(),
            validator: None,
            max_attempts: None,
            member: InteractiveMember::default(),
            is_backed_enum: false,
        }
    }

    /// `default: $default`.
    #[must_use]
    pub fn with_default(mut self, default: impl Into<Value>) -> Self {
        self.default = default.into();
        self
    }

    /// `AskChoice::tryFrom($member, $name)`: the attribute on the member,
    /// ready to ask for the argument `$name`, or `None`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a member without a named type, or without
    /// choices when its type is not a backed enum.
    pub fn try_from(member: &ReflectionMember<'_>, name: &str) -> Result<Option<Self>> {
        let Some(MemberAttribute::AskChoice(mut this)) =
            member.get_attribute(AttributeKind::AskChoice)
        else {
            return Ok(None);
        };

        this.member = InteractiveMember::of(member, name, "choice questions")?;
        this.is_backed_enum = crate::php::is_backed_enum(&this.member.type_name);

        // Validate that choices are provided or can be derived from enum
        let has_choices = match &this.choices {
            Choices::List(choices) => !choices.is_empty(),
            Choices::Closure(_) => true,
        };
        if !has_choices && !this.is_backed_enum {
            return Err(ConsoleError::Logic(format!(
                "The #[AskChoice] attribute for the {} \"${name}\" of \"{}\" requires either explicit choices or a BackedEnum type.",
                this.member.kind, this.member.source_name
            )));
        }

        Ok(Some(this))
    }

    /// The closure `tryFrom()` makes, bound to `this` (the object that owns
    /// a property).
    ///
    /// # Errors
    ///
    /// What asking throws; PHP's `\ValueError` for an answer that is not
    /// a case of the enum.
    pub fn interact(
        &self,
        this: Option<&Value>,
        input: &mut Input,
        output: &mut dyn OutputInterface,
    ) -> Result<()> {
        let member = &self.member;
        if member.is_answered(this, input)? {
            return Ok(());
        }

        let mut choices = match &self.choices {
            Choices::List(choices) => choices.clone(),
            Choices::Closure(choices) => choices()?,
        };

        // Derive choices from enum cases if not provided
        if choices.is_empty() && self.is_backed_enum {
            choices = PhpArray::list(
                crate::php::backed_enum_values(&member.type_name).unwrap_or_default(),
            );
        }

        let is_array = member.type_name == "array";
        let mut question = Question::choice(self.question.clone(), choices, self.default.clone())?;
        question.set_multiselect(is_array);
        question.set_error_message(self.error_message.clone());
        question.set_prompt(self.prompt.clone());
        question.set_max_attempts(self.max_attempts)?;

        let validator = match &self.validator {
            None if member.is_property && !self.is_backed_enum && !is_array => {
                member.property_setter(this)
            }
            validator => validator.clone(),
        };

        if validator.is_some() {
            question.set_validator(validator);
        }

        let mut value = SymfonyStyle::new(input, output)?.ask_question(&question)?;

        if value.is_null() && !member.nullable {
            return Ok(());
        }

        // Convert back to enum if needed
        if self.is_backed_enum {
            value = match value {
                Value::Array(values) if is_array => {
                    let mut cases = PhpArray::new();
                    for (key, v) in &values {
                        cases.insert(key.clone(), enum_from(&member.type_name, v)?);
                    }
                    Value::Array(cases)
                }
                value => enum_from(&member.type_name, &value)?,
            };
        }

        member.store(this, input, value)
    }
}

/// `$enumClass::from($value)`.
fn enum_from(class: &str, value: &Value) -> Result<Value> {
    match crate::php::backed_enum_from(class, value) {
        Some(Ok(case)) => Ok(case),
        Some(Err(e)) => Err(ConsoleError::Thrown(php_value::Thrown::new(
            e.class(),
            e.message().to_string_lossy().into_owned(),
            0,
        ))),
        None => Err(ConsoleError::Thrown(php_value::Thrown::new(
            "Error",
            format!("Class \"{class}\" not found"),
            0,
        ))),
    }
}
