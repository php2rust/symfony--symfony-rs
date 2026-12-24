//! Port of Symfony\Component\Console\Question\ConfirmationQuestion.php.
//!
//! `new ConfirmationQuestion(...)` is [`Question::confirmation`]. The
//! answer regex is a PHP pattern, matched with php-pcre; a pattern PHP
//! cannot compile matches nothing (`preg_match()` warns and gives
//! `false`), one php-pcre does not translate is an error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Question/ConfirmationQuestion.php

use std::sync::Arc;

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::Value;

use super::choice_question::to_string;
use super::question::{Kind, Question};
use crate::exception::ConsoleError;

impl Question {
    /// `new ConfirmationQuestion($question, $default, $trueAnswerRegex)`;
    /// `true_answer_regex` `None` is upstream's default `'/^y/i'`.
    pub fn confirmation(
        question: impl Into<String>,
        default: bool,
        true_answer_regex: Option<&str>,
    ) -> Self {
        let mut this = Self::new(question, default);
        this.kind = Kind::Confirmation;
        let regex = true_answer_regex.unwrap_or("/^y/i").to_owned();
        // getDefaultNormalizer()
        let pattern = Pcre::new(regex.as_bytes());
        this.set_normalizer(Arc::new(move |answer: Value| {
            if let Value::Bool(_) = answer {
                return Ok(answer);
            }
            let text = to_string(&answer)?;
            let answer_is_true = match &pattern {
                Ok(pattern) => pattern.is_match(text.as_bytes()).unwrap_or(false),
                Err(PcreError::Compile(_)) => false,
                Err(PcreError::Unsupported(m)) => {
                    return Err(ConsoleError::Runtime(format!(
                        "The pattern \"{regex}\" is not supported: {m}"
                    )));
                }
            };
            if !default {
                return Ok(Value::Bool(answer.is_truthy() && answer_is_true));
            }
            Ok(Value::Bool(
                (text.as_bytes().is_empty() && matches!(answer, Value::String(_)))
                    || answer_is_true,
            ))
        }));
        this
    }
}
