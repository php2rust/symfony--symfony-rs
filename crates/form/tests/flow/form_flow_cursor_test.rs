//! Port of Flow/FormFlowCursorTest.php.
//!
//! Upstream: symfony/form Tests/Flow/FormFlowCursorTest.php

use symfony_form::exception::Error;
use symfony_form::flow::form_flow_cursor::FormFlowCursor;

use crate::common::assert_exception;

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// `self::$steps`.
const STEPS: [&str; 3] = ["personal", "professional", "account"];

fn cursor(step: &str) -> Result<FormFlowCursor> {
    FormFlowCursor::new(STEPS.map(str::to_owned).to_vec(), step)
}

#[test]
fn testConstructorWithValidStep() -> Result {
    let cursor = cursor("personal")?;

    assert_eq!(STEPS.as_slice(), cursor.get_steps());
    assert_eq!("personal", cursor.get_current_step());
    Ok(())
}

#[test]
fn testConstructorWithInvalidStep() {
    let result = cursor("invalid");

    assert_eq!(
        Some("Step \"invalid\" does not exist. Available steps are: \"personal\", \"professional\", \"account\".".to_owned()),
        result.as_ref().err().map(|e| e.message.clone())
    );
    assert_exception("InvalidArgumentException", result);
}

#[test]
fn testGetSteps() -> Result {
    let cursor = cursor("personal")?;

    assert_eq!(STEPS.as_slice(), cursor.get_steps());
    Ok(())
}

#[test]
fn testGetTotalSteps() -> Result {
    let cursor = cursor("personal")?;

    assert_eq!(3, cursor.get_total_steps());
    Ok(())
}

#[test]
fn testGetStepIndex() -> Result {
    assert_eq!(0, cursor("personal")?.get_step_index());
    assert_eq!(1, cursor("professional")?.get_step_index());
    assert_eq!(2, cursor("account")?.get_step_index());
    Ok(())
}

#[test]
fn testGetFirstStep() -> Result {
    let cursor = cursor("professional")?;

    assert_eq!("personal", cursor.get_first_step());
    Ok(())
}

#[test]
fn testGetPrevStep() -> Result {
    // First step has no previous step
    assert_eq!(None, cursor("personal")?.get_previous_step());

    // Middle step has previous step
    assert_eq!(
        Some("personal"),
        cursor("professional")?.get_previous_step()
    );

    // Last step has previous step
    assert_eq!(Some("professional"), cursor("account")?.get_previous_step());
    Ok(())
}

#[test]
fn testGetCurrentStep() -> Result {
    let cursor = cursor("professional")?;

    assert_eq!("professional", cursor.get_current_step());
    Ok(())
}

#[test]
fn testWithCurrentStep() -> Result {
    let cursor = cursor("personal")?;

    let new_cursor = cursor.with_current_step("professional")?;

    // Original cursor should remain unchanged
    assert_eq!("personal", cursor.get_current_step());

    // New cursor should have the new current step
    assert_eq!("professional", new_cursor.get_current_step());

    // Both cursors should have the same steps
    assert_eq!(STEPS.as_slice(), cursor.get_steps());
    assert_eq!(STEPS.as_slice(), new_cursor.get_steps());
    Ok(())
}

#[test]
fn testGetNextStep() -> Result {
    // First step has next step
    assert_eq!(Some("professional"), cursor("personal")?.get_next_step());

    // Middle step has next step
    assert_eq!(Some("account"), cursor("professional")?.get_next_step());

    // Last step has no next step
    assert_eq!(None, cursor("account")?.get_next_step());
    Ok(())
}

#[test]
fn testGetLastStep() -> Result {
    let cursor = cursor("personal")?;

    assert_eq!("account", cursor.get_last_step());
    Ok(())
}

#[test]
fn testIsFirstStep() -> Result {
    // First step
    assert!(cursor("personal")?.is_first_step());

    // Not first step
    assert!(!cursor("professional")?.is_first_step());
    Ok(())
}

#[test]
fn testIsLastStep() -> Result {
    // Not last step
    assert!(!cursor("personal")?.is_last_step());

    // Last step
    assert!(cursor("account")?.is_last_step());
    Ok(())
}

#[test]
fn testCanMovePreviousStep() -> Result {
    // First position cannot move a previous step
    assert!(!cursor("personal")?.can_move_back());

    // Middle position can move a previous step
    assert!(cursor("professional")?.can_move_back());

    // Last step can move a previous step
    assert!(cursor("account")?.can_move_back());
    Ok(())
}

#[test]
fn testCanMoveNext() -> Result {
    // First position can move next step
    assert!(cursor("personal")?.can_move_next());

    // Middle position can move next step
    assert!(cursor("professional")?.can_move_next());

    // Last position cannot move the next step
    assert!(!cursor("account")?.can_move_next());
    Ok(())
}

#[test]
fn testCursorWithSingleStep() -> Result {
    let cursor = FormFlowCursor::new(vec!["single".to_owned()], "single")?;

    assert_eq!("single", cursor.get_current_step());
    assert!(cursor.is_first_step());
    assert!(cursor.is_last_step());
    assert_eq!("single", cursor.get_first_step());
    assert_eq!(None, cursor.get_previous_step());
    assert_eq!(None, cursor.get_next_step());
    assert_eq!("single", cursor.get_last_step());
    assert_eq!(["single"].as_slice(), cursor.get_steps());
    assert_eq!(0, cursor.get_step_index());
    assert_eq!(1, cursor.get_total_steps());
    assert!(!cursor.can_move_back());
    assert!(!cursor.can_move_next());
    Ok(())
}
