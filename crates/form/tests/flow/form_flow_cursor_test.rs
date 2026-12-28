//! Port of Flow/FormFlowCursorTest.php.
//!
//! Upstream: symfony/form Tests/Flow/FormFlowCursorTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::flow::form_flow_cursor::FormFlowCursor;
use php2rs_rustfony_form::flow::step_flow_builder::StepRef;

use super::steps::{add, builder, config};
use crate::common::assert_exception;

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// The ordered configs of some steps.
type Steps = Vec<(String, StepRef)>;

/// `self::STEPS`.
const STEPS: [&str; 3] = ["personal", "professional", "account"];

/// `createSteps($names)`.
fn create_steps(names: &[&str]) -> Result<Steps> {
    config(&names.iter().map(|name| builder(name)).collect::<Vec<_>>())
}

/// `createNestedSteps()`.
fn create_nested_steps() -> Result<Steps> {
    let personal = builder("personal");
    add(&personal, &["name", "contact"])?;
    config(&[builder("intro"), personal, builder("summary")])
}

/// `createGroupSteps()`: a(group) -> [a1, a2], b, c(group) -> [c1].
fn create_group_steps() -> Result<Steps> {
    let a = builder("a");
    a.set_group(true)?;
    add(&a, &["a1", "a2"])?;
    let c = builder("c");
    c.set_group(true)?;
    add(&c, &["c1"])?;
    config(&[a, builder("b"), c])
}

fn cursor(step: &str) -> Result<FormFlowCursor> {
    cursor_of(&create_steps(&STEPS)?, step)
}

/// `new FormFlowCursor($steps, $step)`.
fn cursor_of(steps: &Steps, step: &str) -> Result<FormFlowCursor> {
    FormFlowCursor::from_config(steps, step, Value::Null)
}

fn nested(step: &str) -> Result<FormFlowCursor> {
    cursor_of(&create_nested_steps()?, step)
}

fn group(step: &str) -> Result<FormFlowCursor> {
    cursor_of(&create_group_steps()?, step)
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

    assert_eq!("personal", cursor.get_first_step()?);
    Ok(())
}

#[test]
fn testGetPrevStep() -> Result {
    // First step has no previous step
    assert_eq!(None, cursor("personal")?.get_previous_step());

    // Middle step has previous step
    assert_eq!(
        Some("personal"),
        cursor("professional")?.get_previous_step().as_deref()
    );

    // Last step has previous step
    assert_eq!(
        Some("professional"),
        cursor("account")?.get_previous_step().as_deref()
    );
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
    assert_eq!(
        Some("professional"),
        cursor("personal")?.get_next_step().as_deref()
    );

    // Middle step has next step
    assert_eq!(
        Some("account"),
        cursor("professional")?.get_next_step().as_deref()
    );

    // Last step has no next step
    assert_eq!(None, cursor("account")?.get_next_step());
    Ok(())
}

#[test]
fn testGetLastStep() -> Result {
    let cursor = cursor("personal")?;

    assert_eq!("account", cursor.get_last_step()?);
    Ok(())
}

#[test]
fn testIsFirstStep() -> Result {
    // First step
    assert!(cursor("personal")?.is_first_step()?);

    // Not first step
    assert!(!cursor("professional")?.is_first_step()?);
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
    assert!(!cursor("personal")?.can_move_back()?);

    // Middle position can move a previous step
    assert!(cursor("professional")?.can_move_back()?);

    // Last step can move a previous step
    assert!(cursor("account")?.can_move_back()?);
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
    let cursor = cursor_of(&create_steps(&["single"])?, "single")?;

    assert_eq!("single", cursor.get_current_step());
    assert!(cursor.is_first_step()?);
    assert!(cursor.is_last_step());
    assert_eq!("single", cursor.get_first_step()?);
    assert_eq!(None, cursor.get_previous_step());
    assert_eq!(None, cursor.get_next_step());
    assert_eq!("single", cursor.get_last_step()?);
    assert_eq!(["single"].as_slice(), cursor.get_steps());
    assert_eq!(0, cursor.get_step_index());
    assert_eq!(1, cursor.get_total_steps());
    assert!(!cursor.can_move_back()?);
    assert!(!cursor.can_move_next());
    Ok(())
}

/// Upstream's deprecated form of the constructor.
#[test]
fn testConstructorWithDeprecatedStringList() -> Result {
    let cursor = FormFlowCursor::new(&STEPS.map(str::to_owned), "personal")?;

    assert_eq!(STEPS.as_slice(), cursor.get_steps());
    Ok(())
}

#[test]
fn testNestedStepsAreFlattened() -> Result {
    let cursor = nested("intro")?;

    assert_eq!(
        ["intro", "personal", "name", "contact", "summary"].as_slice(),
        cursor.get_steps()
    );
    assert_eq!(5, cursor.get_total_steps());
    Ok(())
}

#[test]
fn testNavigationWithNestedSteps() -> Result {
    let cursor = nested("intro")?;
    assert!(cursor.is_first_step()?);
    assert_eq!(None, cursor.get_previous_step());
    assert_eq!(Some("personal"), cursor.get_next_step().as_deref());

    let cursor = nested("personal")?;
    assert_eq!(Some("intro"), cursor.get_previous_step().as_deref());
    assert_eq!(Some("name"), cursor.get_next_step().as_deref());
    assert_eq!(1, cursor.get_step_index());

    let cursor = nested("name")?;
    assert_eq!(Some("personal"), cursor.get_previous_step().as_deref());
    assert_eq!(Some("contact"), cursor.get_next_step().as_deref());
    assert_eq!(2, cursor.get_step_index());

    let cursor = nested("contact")?;
    assert_eq!(Some("name"), cursor.get_previous_step().as_deref());
    assert_eq!(Some("summary"), cursor.get_next_step().as_deref());
    assert_eq!(3, cursor.get_step_index());

    let cursor = nested("summary")?;
    assert!(cursor.is_last_step());
    assert_eq!(Some("contact"), cursor.get_previous_step().as_deref());
    assert_eq!(None, cursor.get_next_step());
    assert_eq!(4, cursor.get_step_index());
    Ok(())
}

#[test]
fn testNestedStepsWithMultipleForests() -> Result {
    let personal = builder("personal");
    add(&personal, &["name", "email"])?;
    let work = builder("work");
    add(&work, &["company", "role"])?;
    let steps = config(&[
        builder("intro"),
        personal,
        builder("middle"),
        work,
        builder("summary"),
    ])?;

    let cursor = cursor_of(&steps, "intro")?;

    assert_eq!(
        [
            "intro", "personal", "name", "email", "middle", "work", "company", "role", "summary"
        ]
        .as_slice(),
        cursor.get_steps()
    );
    assert_eq!(9, cursor.get_total_steps());
    assert_eq!("intro", cursor.get_first_step()?);
    assert_eq!("summary", cursor.get_last_step()?);
    Ok(())
}

#[test]
fn testInvalidStepInNestedStructure() {
    let result = nested("invalid");
    assert_eq!(
        Some(
            "Step \"invalid\" does not exist. Available steps are: \"intro\", \"personal\", \"name\", \"contact\", \"summary\"."
        ),
        result.as_ref().err().map(|e| e.message.as_str())
    );
    assert_exception("InvalidArgumentException", result);
}

#[test]
fn testStringKeyNestedStepsWithDepth() -> Result {
    let position = builder("position");
    add(&position, &["title", "department"])?;
    let work = builder("work");
    add(&work, &["company"])?;
    work.add_step_builder(position)?;
    let personal = builder("personal");
    add(&personal, &["name", "contact"])?;
    let steps = config(&[builder("intro"), personal, work, builder("summary")])?;

    let cursor = cursor_of(&steps, "intro")?;

    assert_eq!(
        [
            "intro",
            "personal",
            "name",
            "contact",
            "work",
            "company",
            "position",
            "title",
            "department",
            "summary",
        ]
        .as_slice(),
        cursor.get_steps()
    );
    Ok(())
}

#[test]
fn testGetCurrentNode() -> Result {
    assert_eq!("name", nested("name")?.get_current_step_node().get_name());
    Ok(())
}

#[test]
fn testGetNode() -> Result {
    let cursor = nested("intro")?;

    assert_eq!("contact", cursor.get_step_node("contact")?.get_name());
    Ok(())
}

#[test]
fn testGetNodeThrowsForInvalidName() -> Result {
    let cursor = nested("intro")?;

    assert_exception("InvalidArgumentException", cursor.get_step_node("invalid"));
    Ok(())
}

#[test]
fn testGetRoots() -> Result {
    let cursor = nested("intro")?;

    assert_eq!(3, cursor.get_root_step_nodes().len());
    assert_eq!("intro", cursor.get_root_step_nodes()[0].get_name());
    Ok(())
}

#[test]
fn testGetParentStep() -> Result {
    assert_eq!(None, nested("intro")?.get_parent_step());
    assert_eq!(None, nested("personal")?.get_parent_step());
    assert_eq!(
        Some("personal"),
        nested("name")?.get_parent_step().as_deref()
    );
    assert_eq!(
        Some("personal"),
        nested("contact")?.get_parent_step().as_deref()
    );
    Ok(())
}

#[test]
fn testGetChildSteps() -> Result {
    assert_eq!(0, nested("intro")?.get_child_steps().len());
    assert_eq!(
        ["name", "contact"].as_slice(),
        nested("personal")?.get_child_steps()
    );
    assert_eq!(0, nested("name")?.get_child_steps().len());
    Ok(())
}

#[test]
fn testWithCurrentStepSharesForest() -> Result {
    let cursor = nested("intro")?;
    let new_cursor = cursor.with_current_step("summary")?;

    assert_eq!(
        cursor.get_root_step_nodes(),
        new_cursor.get_root_step_nodes()
    );
    assert_eq!(
        cursor.get_step_node("intro")?,
        new_cursor.get_step_node("intro")?
    );
    Ok(())
}

#[test]
fn testIsFirstStepWithGroupParent() -> Result {
    assert!(group("a1")?.is_first_step()?);
    assert!(!group("a2")?.is_first_step()?);
    assert!(!group("b")?.is_first_step()?);
    assert!(!group("c1")?.is_first_step()?);
    Ok(())
}

#[test]
fn testIsLastStepWithGroupParent() -> Result {
    assert!(group("c1")?.is_last_step());
    assert!(!group("b")?.is_last_step());
    assert!(!group("a2")?.is_last_step());
    assert!(!group("a1")?.is_last_step());
    Ok(())
}

#[test]
fn testCanMoveBackWithGroupParent() -> Result {
    assert!(!group("a1")?.can_move_back()?);
    assert!(group("a2")?.can_move_back()?);
    assert!(group("b")?.can_move_back()?);
    assert!(group("c1")?.can_move_back()?);
    Ok(())
}

#[test]
fn testCanMoveNextWithGroupParent() -> Result {
    assert!(!group("c1")?.can_move_next());
    assert!(group("b")?.can_move_next());
    assert!(group("a2")?.can_move_next());
    assert!(group("a1")?.can_move_next());
    Ok(())
}

#[test]
fn testGetFirstStepWithGroupRoot() -> Result {
    assert_eq!("a1", group("b")?.get_first_step()?);
    Ok(())
}

#[test]
fn testGetLastStepWithGroupTail() -> Result {
    assert_eq!("c1", group("b")?.get_last_step()?);
    Ok(())
}

#[test]
fn testBackwardNavigationIsSkipAwareWhenDataIsGiven() -> Result {
    let personal = builder("personal");
    personal.set_skip(Some(Callable::new(|arguments| {
        Ok(match arguments.first() {
            Some(Value::Array(data)) => data
                .get(&php2rs_compatibility_tools::value::Key::from(
                    "skipPersonal",
                ))
                .cloned()
                .unwrap_or_default(),
            _ => Value::Null,
        })
    })))?;
    let steps = config(&[personal, builder("professional"), builder("account")])?;
    let data = |skip: bool| -> Value {
        let mut data = PhpArray::new();
        data.insert("skipPersonal", Value::Bool(skip));
        Value::Array(data)
    };

    let cursor = FormFlowCursor::from_config(&steps, "professional", data(true))?;

    assert!(!cursor.can_move_back()?);
    assert!(cursor.is_first_step()?);
    assert_eq!("professional", cursor.get_first_step()?);
    assert_eq!(
        Some("personal"),
        cursor.get_previous_step().as_deref(),
        "getPreviousStep() stays structural"
    );
    assert!(cursor.with_current_step("account")?.can_move_back()?);

    let cursor = FormFlowCursor::from_config(&steps, "professional", data(false))?;

    assert!(cursor.can_move_back()?);
    assert!(!cursor.is_first_step()?);
    assert_eq!("personal", cursor.get_first_step()?);

    // without data, only groups are taken into account
    let cursor = cursor_of(&steps, "professional")?;

    assert!(cursor.can_move_back()?);
    assert!(!cursor.is_first_step()?);
    assert_eq!("personal", cursor.get_first_step()?);
    Ok(())
}
