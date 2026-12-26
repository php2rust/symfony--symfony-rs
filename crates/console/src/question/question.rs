//! Port of Symfony\Component\Console\Question\Question.php.
//!
//! PHP's subclasses (`ChoiceQuestion`, `ConfirmationQuestion`) are the
//! question's [`Kind`]; each has its own module. Answers and defaults are
//! PHP values ([`Value`]); validators, normalizers and autocompleter
//! callbacks are shared closures ([`Callback`]), as PHP's `\Closure`s are
//! objects compared by identity. A choice question's own validator is
//! [`Validator::Choice`], which reads the question when it runs, as
//! upstream's closure reads `$this->isTrimmable()`.
//!
//! The constraints of `setConstraints()` are symfony/validator's, which
//! this crate cannot depend on (a cargo cycle): each is an opaque
//! [`Constraint`] that symfony-validator's `console` feature makes and
//! validates (see [`crate::helper::question_helper`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Question/Question.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::choice_question::Choice;
use crate::exception::{ConsoleError, Result};

/// A symfony/validator `Constraint` object, opaque to the console;
/// compared by identity (`Arc::ptr_eq`), as PHP compares objects with
/// `===`.
pub type Constraint = Arc<dyn std::any::Any + Send + Sync>;

/// A validator or normalizer (`callable(mixed): mixed`).
pub type Callback = Arc<dyn Fn(Value) -> Result<Value> + Send + Sync>;

/// An autocompleter callback (`callable(string): iterable`): the
/// suggestions for what was typed so far, by key.
pub type AutocompleterCallback = Arc<dyn Fn(&[u8]) -> Result<PhpArray> + Send + Sync>;

/// `$validator`.
#[derive(Clone)]
pub enum Validator {
    /// A callable given to `setValidator()`.
    Callback(Callback),
    /// `ChoiceQuestion::getDefaultValidator()`, with what it captured.
    Choice(super::choice_question::DefaultValidator),
}

impl std::fmt::Debug for Validator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Callback(_) => f.write_str("Validator::Callback"),
            Self::Choice(v) => f.debug_tuple("Validator::Choice").field(v).finish(),
        }
    }
}

/// Which class the question is.
#[derive(Debug, Clone)]
pub enum Kind {
    /// `Question`.
    Plain,
    /// `ChoiceQuestion`.
    Choice(Choice),
    /// `ConfirmationQuestion`.
    Confirmation,
    /// `FileQuestion`: whether a pasted file and a typed path are
    /// accepted.
    File {
        allow_paste: bool,
        allow_path: bool,
        multiple: bool,
    },
}

/// `Question`.
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    clippy::struct_field_names,
    reason = "upstream's properties"
)]
pub struct Question {
    question: String,
    default: Value,
    attempts: Option<i64>,
    hidden: bool,
    hidden_fallback: bool,
    autocompleter_callback: Option<AutocompleterCallback>,
    pub(super) validator: Option<Validator>,
    normalizer: Option<Callback>,
    trimmable: bool,
    multiline: bool,
    timeout: Option<i64>,
    constraints: Vec<Constraint>,
    pub(super) kind: Kind,
}

impl std::fmt::Debug for Question {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Question")
            .field("question", &self.question)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl Question {
    /// `new Question($question, $default)`.
    pub fn new(question: impl Into<String>, default: impl Into<Value>) -> Self {
        Self {
            question: question.into(),
            default: default.into(),
            attempts: None,
            hidden: false,
            hidden_fallback: true,
            autocompleter_callback: None,
            validator: None,
            normalizer: None,
            trimmable: true,
            multiline: false,
            timeout: None,
            constraints: Vec::new(),
            kind: Kind::Plain,
        }
    }

    /// The question's class.
    pub fn kind(&self) -> &Kind {
        &self.kind
    }

    /// `getQuestion()`.
    pub fn get_question(&self) -> &str {
        &self.question
    }

    /// `getDefault()`.
    pub fn get_default(&self) -> &Value {
        &self.default
    }

    /// `isMultiline()`.
    pub fn is_multiline(&self) -> bool {
        self.multiline
    }

    /// `setMultiline($multiline)`.
    pub fn set_multiline(&mut self, multiline: bool) -> &mut Self {
        self.multiline = multiline;
        self
    }

    /// `getTimeout()`.
    pub fn get_timeout(&self) -> Option<i64> {
        self.timeout
    }

    /// `setTimeout($seconds)`.
    pub fn set_timeout(&mut self, seconds: Option<i64>) -> &mut Self {
        self.timeout = seconds;
        self
    }

    /// `isHidden()`.
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// `setHidden($hidden)`.
    pub fn set_hidden(&mut self, hidden: bool) -> Result<&mut Self> {
        if self.autocompleter_callback.is_some() {
            return Err(ConsoleError::Logic(
                "A hidden question cannot use the autocompleter.".to_owned(),
            ));
        }
        self.hidden = hidden;
        Ok(self)
    }

    /// `isHiddenFallback()`.
    pub fn is_hidden_fallback(&self) -> bool {
        self.hidden_fallback
    }

    /// `setHiddenFallback($fallback)`.
    pub fn set_hidden_fallback(&mut self, fallback: bool) -> &mut Self {
        self.hidden_fallback = fallback;
        self
    }

    /// `getAutocompleterValues()`.
    pub fn get_autocompleter_values(&self) -> Result<Option<PhpArray>> {
        self.autocompleter_callback
            .as_ref()
            .map(|callback| callback(b""))
            .transpose()
    }

    /// `setAutocompleterValues($values)`: an array, a `\Traversable`
    /// object or null; any other value is PHP's `TypeError`.
    pub fn set_autocompleter_values(&mut self, values: &Value) -> Result<&mut Self> {
        let callback: Option<AutocompleterCallback> = match values {
            Value::Array(values) => {
                let values = if is_assoc(values) {
                    // array_merge(array_keys($values), array_values($values))
                    let keys = values.keys().map(|k| match k {
                        Key::Int(i) => Value::Int(*i),
                        Key::Str(s) => Value::String(s.clone()),
                    });
                    PhpArray::list(keys.chain(values.values().cloned()))
                } else {
                    PhpArray::list(values.values().cloned())
                };
                Some(Arc::new(move |_: &[u8]| Ok(values.clone())))
            }
            Value::Object(object) if object.instance_of("Traversable") => {
                let object = Arc::clone(object);
                // static $valueCache: one per closure
                let cache: OnceLock<PhpArray> = OnceLock::new();
                Some(Arc::new(move |_: &[u8]| {
                    if let Some(values) = cache.get() {
                        return Ok(values.clone());
                    }
                    // iterator_to_array($values, false)
                    let pairs = match object.traverse() {
                        Some(Ok(pairs)) => pairs,
                        Some(Err(thrown)) => {
                            return Err(ConsoleError::Other {
                                class: thrown.class.clone(),
                                message: String::from_utf8_lossy(thrown.message.as_bytes())
                                    .into_owned(),
                            });
                        }
                        None => Vec::new(),
                    };
                    let values = PhpArray::list(pairs.into_iter().map(|(_, v)| v));
                    Ok(cache.get_or_init(|| values).clone())
                }))
            }
            Value::Null => None,
            other => {
                return Err(ConsoleError::Other {
                    class: "TypeError".to_owned(),
                    message: format!(
                        "Symfony\\Component\\Console\\Question\\Question::setAutocompleterValues(): Argument #1 ($values) must be of type ?iterable, {} given",
                        other.value_name()
                    ),
                });
            }
        };
        self.set_autocompleter_callback(callback)
    }

    /// `getAutocompleterCallback()`.
    pub fn get_autocompleter_callback(&self) -> Option<&AutocompleterCallback> {
        self.autocompleter_callback.as_ref()
    }

    /// `setAutocompleterCallback($callback)`.
    pub fn set_autocompleter_callback(
        &mut self,
        callback: Option<AutocompleterCallback>,
    ) -> Result<&mut Self> {
        if self.hidden && callback.is_some() {
            return Err(ConsoleError::Logic(
                "A hidden question cannot use the autocompleter.".to_owned(),
            ));
        }
        self.autocompleter_callback = callback;
        Ok(self)
    }

    /// `setValidator($validator)`.
    pub fn set_validator(&mut self, validator: Option<Callback>) -> &mut Self {
        self.validator = validator.map(Validator::Callback);
        self
    }

    /// `getValidator()`.
    pub fn get_validator(&self) -> Option<&Validator> {
        self.validator.as_ref()
    }

    /// `setConstraints($constraints)`.
    pub fn set_constraints(&mut self, constraints: Vec<Constraint>) -> &mut Self {
        self.constraints = constraints;
        self
    }

    /// `getConstraints()`.
    pub fn get_constraints(&self) -> &[Constraint] {
        &self.constraints
    }

    /// `$validator($value)` for the question's validator, if it has one.
    pub fn validate(&self, value: Value) -> Option<Result<Value>> {
        Some(match self.validator.as_ref()? {
            Validator::Callback(callback) => callback(value),
            Validator::Choice(validator) => validator.call(self, value),
        })
    }

    /// `setMaxAttempts($attempts)`.
    pub fn set_max_attempts(&mut self, attempts: Option<i64>) -> Result<&mut Self> {
        if attempts.is_some_and(|a| a < 1) {
            return Err(ConsoleError::InvalidArgument(
                "Maximum number of attempts must be a positive value.".to_owned(),
            ));
        }
        self.attempts = attempts;
        Ok(self)
    }

    /// `getMaxAttempts()`.
    pub fn get_max_attempts(&self) -> Option<i64> {
        self.attempts
    }

    /// `setNormalizer($normalizer)`.
    pub fn set_normalizer(&mut self, normalizer: Callback) -> &mut Self {
        self.normalizer = Some(normalizer);
        self
    }

    /// `getNormalizer()`.
    pub fn get_normalizer(&self) -> Option<&Callback> {
        self.normalizer.as_ref()
    }

    /// `isTrimmable()`.
    pub fn is_trimmable(&self) -> bool {
        self.trimmable
    }

    /// `setTrimmable($trimmable)`.
    pub fn set_trimmable(&mut self, trimmable: bool) -> &mut Self {
        self.trimmable = trimmable;
        self
    }
}

/// `isAssoc($array)`: whether any key is a string.
pub(super) fn is_assoc(array: &PhpArray) -> bool {
    array.keys().any(|k| matches!(k, Key::Str(_)))
}
