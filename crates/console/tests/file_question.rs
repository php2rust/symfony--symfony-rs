//! Port of Symfony\Component\Console\Tests\Question\FileQuestionTest.php.
//!
//! testSupportsConstraints: a constraint is symfony-validator's `File`,
//! as a question's opaque constraint; `assertSame()` is `Arc::ptr_eq`.
//!
//! Upstream: symfony/console Tests/Question/FileQuestionTest.php

use php2rs_rustfony_console::exception::ConsoleError;
use php2rs_rustfony_console::question::question::Question;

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

#[test]
fn testSupportsConstraints() {
    use std::sync::Arc;

    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use symfony_validator::console_question::constraint;
    use symfony_validator::constraints::file::{File, FileOptions};

    let mut question = Question::file("Provide a file:", true, true).expect("FileQuestion");
    let constraint = constraint(Arc::new(
        File::new(FileOptions {
            max_size: Some(Value::from("5M")),
            mime_types: Some(Value::Array(PhpArray::list([Value::from("image/png")]))),
            ..FileOptions::default()
        })
        .expect("File"),
    ));

    question.set_constraints(vec![constraint.clone()]);

    let constraints = question.get_constraints();
    assert_eq!(1, constraints.len());
    assert!(Arc::ptr_eq(&constraint, &constraints[0]));
}
