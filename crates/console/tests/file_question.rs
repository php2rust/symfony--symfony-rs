//! Port of Symfony\Component\Console\Tests\Question\FileQuestionTest.php.
//!
//! testSupportsConstraints stays pending: question constraints are not
//! ported.
//!
//! Upstream: symfony/console Tests/Question/FileQuestionTest.php

use symfony_console::exception::ConsoleError;
use symfony_console::question::question::Question;

#[test]
fn testGetQuestion() {
    let question = Question::file("Provide a file:", true, true).expect("FileQuestion");

    assert_eq!("Provide a file:", question.get_question());
}

#[test]
fn testDefaultOptions() {
    let question = Question::file("Provide a file:", true, true).expect("FileQuestion");

    assert!(question.is_paste_allowed());
    assert!(question.is_path_allowed());
    assert!(!question.is_trimmable());
}

#[test]
fn testWithAllowPasteFalse() {
    let question = Question::file("Provide a file:", false, true).expect("FileQuestion");

    assert!(!question.is_paste_allowed());
}

#[test]
fn testWithAllowPathFalse() {
    let question = Question::file("Provide a file:", true, false).expect("FileQuestion");

    assert!(!question.is_path_allowed());
}

#[test]
fn testBothPasteAndPathFalseThrowsException() {
    let error = Question::file("Provide a file:", false, false).expect_err("an exception");

    assert_eq!(
        ConsoleError::InvalidArgument(
            "At least one of allowPaste or allowPath must be true.".to_owned()
        ),
        error
    );
}

#[test]
fn testIsNotTrimmableByDefault() {
    let question = Question::file("Provide a file:", true, true).expect("FileQuestion");

    assert!(!question.is_trimmable());
}
