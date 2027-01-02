//! Port of Symfony\Component\Console\Question\ChoiceQuestion.php.
//!
//! `new ChoiceQuestion(...)` is [`Question::choice`]; its own state is
//! [`Choice`]. The default validator keeps what upstream's closure
//! captures (the choices, the error message, multiselect, whether the
//! choices are associative) and reads `isTrimmable()` when it runs.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Question/ChoiceQuestion.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, ops, string};

use super::question::{Kind, Question, Validator, is_assoc};
use crate::exception::{ConsoleError, Result};
use crate::php::sprintf_s;

/// `ChoiceQuestion`'s own properties.
#[derive(Debug, Clone)]
pub struct Choice {
    choices: PhpArray,
    multiselect: bool,
    prompt: String,
    error_message: String,
}

/// The closure `getDefaultValidator()` returns.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "what upstream's closure captures"
)]
pub struct DefaultValidator {
    choices: PhpArray,
    error_message: String,
    multiselect: bool,
    is_assoc: bool,
}

/// `(string) $value`, a thrown error as the console's.
pub(crate) fn to_string(value: &Value) -> Result<PhpString> {
    ops::to_string(value).map_err(|e| ConsoleError::Other {
        class: e.class.clone(),
        message: String::from_utf8_lossy(e.message.as_bytes()).into_owned(),
    })
}

fn key_value(key: &Key) -> Value {
    match key {
        Key::Int(i) => Value::Int(*i),
        Key::Str(s) => Value::String(s.clone()),
    }
}

/// `isset($choices[$value])`: the key exists and its value is not null.
fn isset(choices: &PhpArray, value: &Value) -> Option<Key> {
    let key = Key::from_value(value)?;
    choices
        .get(&key)
        .is_some_and(|v| !v.is_null())
        .then_some(key)
}

fn key_text(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    }
}

impl DefaultValidator {
    /// The key of the first choice that is shown as `text`; arrays and
    /// objects without a text are passed over.
    fn key_of_text(&self, text: &PhpString) -> Option<Key> {
        self.choices
            .iter()
            .filter(|(_, choice)| choice.as_array().is_none())
            .find(|(_, choice)| to_string(choice).is_ok_and(|choice| choice == *text))
            .map(|(key, _)| key.clone())
    }

    /// `$validator($selected)`.
    pub fn call(&self, question: &Question, selected: Value) -> Result<Value> {
        let error = |value: &Value| -> Result<ConsoleError> {
            let value = to_string(value)?;
            Ok(ConsoleError::InvalidArgument(sprintf_s(
                &self.error_message,
                &[&String::from_utf8_lossy(value.as_bytes())],
            )?))
        };
        let mut selected_choices: Vec<Value> = if self.multiselect {
            // Check for a separated comma values
            let text = to_string(&selected)?;
            let bytes = text.as_bytes();
            // preg_match('/^[^,]+(?:,[^,]+)*$/', ...): no empty part
            let parts: Vec<&[u8]> = bytes.split(|&b| b == b',').collect();
            if bytes.is_empty() || parts.iter().any(|p| p.is_empty()) {
                return Err(error(&selected)?);
            }
            parts.into_iter().map(Value::string).collect()
        } else {
            vec![selected]
        };

        if question.is_trimmable() {
            for value in &mut selected_choices {
                let text = to_string(value)?;
                *value = Value::string(string::trim(text.as_bytes()));
            }
        }

        let mut multiselect_choices = Vec::with_capacity(selected_choices.len());
        for value in &selected_choices {
            let results: Vec<&Key> = self
                .choices
                .iter()
                .filter(|(_, choice)| choice.identical(value))
                .map(|(key, _)| key)
                .collect();
            if results.len() > 1 {
                let results: Vec<String> = results.into_iter().map(key_text).collect();
                return Err(ConsoleError::InvalidArgument(format!(
                    "The provided answer is ambiguous. Value should be one of \"{}\".",
                    results.join("\" or \"")
                )));
            }

            let found = match results.first() {
                Some(key) => Some((*key).clone()),
                None => self.key_of_text(&to_string(value)?),
            };

            // None is PHP's false
            let result = match found {
                Some(key) => Some((key_value(&key), Some(key))),
                None => isset(&self.choices, value).map(|key| (value.clone(), Some(key))),
            };

            let Some((result, key)) = result else {
                return Err(error(value)?);
            };

            // For associative choices, consistently return the key as string:
            multiselect_choices.push(if self.is_assoc {
                Value::String(to_string(&result)?)
            } else {
                key.and_then(|key| self.choices.get(&key).cloned())
                    .unwrap_or(Value::Null)
            });
        }

        if self.multiselect {
            return Ok(Value::Array(PhpArray::list(multiselect_choices)));
        }
        Ok(multiselect_choices
            .into_iter()
            .next()
            .unwrap_or(Value::Bool(false)))
    }
}

impl Choice {
    /// `getChoices()`.
    pub fn get_choices(&self) -> &PhpArray {
        &self.choices
    }

    /// `isMultiselect()`.
    pub fn is_multiselect(&self) -> bool {
        self.multiselect
    }

    /// `getPrompt()`.
    pub fn get_prompt(&self) -> &str {
        &self.prompt
    }

    /// `getDefaultValidator()`.
    fn default_validator(&self) -> Validator {
        Validator::Choice(DefaultValidator {
            choices: self.choices.clone(),
            error_message: self.error_message.clone(),
            multiselect: self.multiselect,
            is_assoc: is_assoc(&self.choices),
        })
    }
}

impl Question {
    /// `new ChoiceQuestion($question, $choices, $default)`.
    pub fn choice(
        question: impl Into<String>,
        choices: PhpArray,
        default: impl Into<Value>,
    ) -> Result<Self> {
        if choices.is_empty() {
            return Err(ConsoleError::Other {
                class: "LogicException".to_owned(),
                message: "Choice question must have at least 1 choice available.".to_owned(),
            });
        }
        let mut this = Self::new(question, default);
        let choice = Choice {
            choices: choices.clone(),
            multiselect: false,
            prompt: " > ".to_owned(),
            error_message: "Value \"%s\" is invalid".to_owned(),
        };
        this.validator = Some(choice.default_validator());
        this.kind = Kind::Choice(choice);
        this.set_autocompleter_values(&Value::Array(choices))?;
        Ok(this)
    }

    /// The `ChoiceQuestion` part, for a choice question.
    pub fn as_choice(&self) -> Option<&Choice> {
        match &self.kind {
            Kind::Choice(choice) => Some(choice),
            _ => None,
        }
    }

    fn choice_mut(&mut self) -> Option<&mut Choice> {
        match &mut self.kind {
            Kind::Choice(choice) => Some(choice),
            _ => None,
        }
    }

    /// `setMultiselect($multiselect)` (a `ChoiceQuestion` method; nothing
    /// for another question).
    pub fn set_multiselect(&mut self, multiselect: bool) -> &mut Self {
        if let Some(choice) = self.choice_mut() {
            choice.multiselect = multiselect;
            let validator = choice.default_validator();
            self.validator = Some(validator);
        }
        self
    }

    /// `setPrompt($prompt)` (a `ChoiceQuestion` method).
    pub fn set_prompt(&mut self, prompt: impl Into<String>) -> &mut Self {
        if let Some(choice) = self.choice_mut() {
            choice.prompt = prompt.into();
        }
        self
    }

    /// `setErrorMessage($errorMessage)` (a `ChoiceQuestion` method).
    pub fn set_error_message(&mut self, error_message: impl Into<String>) -> &mut Self {
        if let Some(choice) = self.choice_mut() {
            choice.error_message = error_message.into();
            let validator = choice.default_validator();
            self.validator = Some(validator);
        }
        self
    }
}
