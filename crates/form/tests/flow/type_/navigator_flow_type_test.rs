//! Port of Flow/Type/NavigatorFlowTypeTest.php.
//!
//! Upstream: symfony/form Tests/Flow/Type/NavigatorFlowTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::flow::types::navigator_flow_type;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::forms;

type Result<T = (), E = Error> = std::result::Result<T, E>;

/// `setUp()`.
fn factory() -> FormFactoryRef {
    forms::create_form_factory_builder().get_form_factory()
}

#[test]
fn testDefaultOptionsDoNotIncludeReset() -> Result {
    let form = factory().create(navigator_flow_type::CLASS, Value::Null, PhpArray::new())?;

    assert!(form.has("previous"));
    assert!(form.has("next"));
    assert!(form.has("finish"));
    assert!(!form.has("reset"));
    Ok(())
}

#[test]
fn testWithResetOptionAddsResetButton() -> Result {
    let form = factory().create(
        navigator_flow_type::CLASS,
        Value::Null,
        arr!["with_reset" => true],
    )?;

    assert!(form.has("previous"));
    assert!(form.has("next"));
    assert!(form.has("finish"));
    assert!(form.has("reset"));
    Ok(())
}
