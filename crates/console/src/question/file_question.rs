//! Port of Symfony\Component\Console\Question\FileQuestion.php: a
//! question answered with a file, pasted or given as a path.
//!
//! `new FileQuestion(...)` is [`Question::file`]. Its answer is an
//! `InputFile` (`QuestionHelper` reads it with `FileInputHelper`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Question/FileQuestion.php

use php2rs_compatibility_tools::value as php_value;

use super::question::{Kind, Question};
use crate::exception::{ConsoleError, Result};

impl Question {
    /// `new FileQuestion($question, $allowPaste, $allowPath)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "upstream's constructor parameters"
    )]
    pub fn file(question: impl Into<String>, allow_paste: bool, allow_path: bool) -> Result<Self> {
        let mut this = Self::new(question, php_value::Value::Null);

        if !allow_paste && !allow_path {
            return Err(ConsoleError::InvalidArgument(
                "At least one of allowPaste or allowPath must be true.".to_owned(),
            ));
        }

        this.kind = Kind::File {
            allow_paste,
            allow_path,
            multiple: false,
        };
        this.set_trimmable(false);
        Ok(this)
    }

    /// The `FileQuestion` with the constructor's `$multiple`.
    #[must_use]
    pub fn with_multiple(mut self, several: bool) -> Self {
        if let Kind::File { multiple, .. } = &mut self.kind {
            *multiple = several;
        }
        self
    }

    /// `isMultiple()`: whether a single answer may provide several files
    /// at once, e.g. by dragging and dropping multiple files or by pasting
    /// space-separated paths; `false` for a question that is not a
    /// `FileQuestion`.
    pub fn is_multiple(&self) -> bool {
        matches!(self.kind, Kind::File { multiple: true, .. })
    }

    /// `$question instanceof FileQuestion`.
    pub fn is_file_question(&self) -> bool {
        matches!(self.kind, Kind::File { .. })
    }

    /// `isPasteAllowed()`; `false` for a question that is not a
    /// `FileQuestion`.
    pub fn is_paste_allowed(&self) -> bool {
        matches!(
            self.kind,
            Kind::File {
                allow_paste: true,
                ..
            }
        )
    }

    /// `isPathAllowed()`; `false` for a question that is not a
    /// `FileQuestion`.
    pub fn is_path_allowed(&self) -> bool {
        matches!(
            self.kind,
            Kind::File {
                allow_path: true,
                ..
            }
        )
    }
}
