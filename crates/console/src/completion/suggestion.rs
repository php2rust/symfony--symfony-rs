//! Port of Symfony\Component\Console\Completion\Suggestion.php and
//! CompletionSuggestions.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Completion/Suggestion.php Completion/CompletionSuggestions.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use crate::input::input_option::InputOption;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    value: String,
    description: String,
}

impl Suggestion {
    pub const CLASS: &'static str = "Symfony\\Component\\Console\\Completion\\Suggestion";

    pub fn new(value: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            description: description.into(),
        }
    }

    pub fn get_value(&self) -> &str {
        &self.value
    }

    pub fn get_description(&self) -> &str {
        &self.description
    }
}

impl std::fmt::Display for Suggestion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.value)
    }
}

impl PhpObject for Suggestion {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `CompletionSuggestions`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompletionSuggestions {
    value_suggestions: Vec<Suggestion>,
    option_suggestions: Vec<InputOption>,
    path_suggestion: Option<PathSuggestion>,
}

/// The kind of paths the shell should complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathSuggestion {
    /// `paths`
    Paths,
    /// `directories`
    Directories,
}

impl PathSuggestion {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Paths => "paths",
            Self::Directories => "directories",
        }
    }
}

impl CompletionSuggestions {
    /// `suggestValue(string|Suggestion $value)`; a scalar is coerced to a
    /// string, as PHP does for a `string` parameter without strict types.
    pub fn suggest_value(&mut self, value: &Value) -> &mut Self {
        let suggestion = match value {
            Value::Object(o) => o
                .downcast_ref::<Suggestion>()
                .cloned()
                .unwrap_or_else(|| Suggestion::new(o.class(), "")),
            other => Suggestion::new(
                other
                    .to_php_string()
                    .map_or_default(|s| s.to_string_lossy().into_owned()),
                "",
            ),
        };
        self.value_suggestions.push(suggestion);
        self
    }

    pub fn suggest_values(&mut self, values: &[Value]) -> &mut Self {
        for value in values {
            self.suggest_value(value);
        }
        self
    }

    /// `suggestOption($option)`: a hidden option is not suggested.
    pub fn suggest_option(&mut self, option: InputOption) -> &mut Self {
        if !option.is_hidden() {
            self.option_suggestions.push(option);
        }
        self
    }

    pub fn suggest_options(&mut self, options: Vec<InputOption>) -> &mut Self {
        for option in options {
            self.suggest_option(option);
        }
        self
    }

    /// `suggestPaths()`: lets the shell complete file system paths, in
    /// addition to the suggested values. Completion scripts installed by
    /// older versions of Symfony ignore it.
    pub fn suggest_paths(&mut self) -> &mut Self {
        self.path_suggestion = Some(PathSuggestion::Paths);
        self
    }

    /// `suggestDirectories()`: lets the shell complete directory paths, in
    /// addition to the suggested values.
    pub fn suggest_directories(&mut self) -> &mut Self {
        self.path_suggestion
            .get_or_insert(PathSuggestion::Directories);
        self
    }

    /// `getPathSuggestion()`: the kind of paths the shell should complete,
    /// if any.
    pub fn get_path_suggestion(&self) -> Option<PathSuggestion> {
        self.path_suggestion
    }

    pub fn get_option_suggestions(&self) -> &[InputOption] {
        &self.option_suggestions
    }

    pub fn get_value_suggestions(&self) -> &[Suggestion] {
        &self.value_suggestions
    }
}

/// `CompletionSuggestions::class`.
pub const COMPLETION_SUGGESTIONS_CLASS: &str =
    "Symfony\\Component\\Console\\Completion\\CompletionSuggestions";

/// The suggestions as a PHP object, for a PHP callable that takes them
/// next to the completion input: it answers the methods that add a
/// suggestion.
#[derive(Debug, Default)]
struct CompletionSuggestionsObject(Mutex<CompletionSuggestions>);

impl CompletionSuggestionsObject {
    fn lock(&self) -> MutexGuard<'_, CompletionSuggestions> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PhpObject for CompletionSuggestionsObject {
    fn class(&self) -> &str {
        COMPLETION_SUGGESTIONS_CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        [
            "suggestValue",
            "suggestValues",
            "suggestPaths",
            "suggestDirectories",
            "getPathSuggestion",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    /// The methods that return `$this` in PHP return null here.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let argument = arguments.first();
        let mut suggestions = self.lock();
        match name.to_ascii_lowercase().as_str() {
            "suggestvalue" => {
                suggestions.suggest_value(argument?);
            }
            "suggestvalues" => {
                for value in argument?.as_array()?.values() {
                    suggestions.suggest_value(value);
                }
            }
            "suggestpaths" => {
                suggestions.suggest_paths();
            }
            "suggestdirectories" => {
                suggestions.suggest_directories();
            }
            "getpathsuggestion" => {
                let path = suggestions.get_path_suggestion();
                return Some(Ok(
                    path.map_or(Value::Null, |path| Value::from(path.as_str()))
                ));
            }
            _ => return None,
        }
        Some(Ok(Value::Null))
    }
}

/// Calls `f` with `suggestions` as a PHP value, which what `f` calls adds
/// to.
pub fn with_suggestions_value<R>(
    suggestions: &mut CompletionSuggestions,
    f: impl FnOnce(Value) -> R,
) -> R {
    let object = Arc::new(CompletionSuggestionsObject(Mutex::new(std::mem::take(
        suggestions,
    ))));
    let result = f(Value::Object(object.clone()));
    *suggestions = std::mem::take(&mut *object.lock());
    result
}
