//! `CompletionSuggestionsTest`, with upstream's names and assertions.
//!
//! Upstream: symfony/console Tests/Completion/CompletionSuggestionsTest.php

use php2rs_rustfony_console::completion::suggestion::{CompletionSuggestions, PathSuggestion};

/// `getPathSuggestion()` as PHP returns it.
fn path_suggestion(suggestions: &CompletionSuggestions) -> Option<&'static str> {
    suggestions
        .get_path_suggestion()
        .map(PathSuggestion::as_str)
}

#[test]
fn testNoPathSuggestionByDefault() {
    assert_eq!(None, path_suggestion(&CompletionSuggestions::default()));
}

#[test]
fn testSuggestPaths() {
    let mut suggestions = CompletionSuggestions::default();

    let returned: *const CompletionSuggestions = suggestions.suggest_paths();
    assert!(std::ptr::eq(returned, &raw const suggestions));
    assert_eq!(Some("paths"), path_suggestion(&suggestions));
}

#[test]
fn testSuggestDirectories() {
    let mut suggestions = CompletionSuggestions::default();

    let returned: *const CompletionSuggestions = suggestions.suggest_directories();
    assert!(std::ptr::eq(returned, &raw const suggestions));
    assert_eq!(Some("directories"), path_suggestion(&suggestions));
}

#[test]
fn testPathsIncludeDirectories() {
    assert_eq!(
        Some("paths"),
        path_suggestion(
            CompletionSuggestions::default()
                .suggest_directories()
                .suggest_paths()
        )
    );
    assert_eq!(
        Some("paths"),
        path_suggestion(
            CompletionSuggestions::default()
                .suggest_paths()
                .suggest_directories()
        )
    );
}
