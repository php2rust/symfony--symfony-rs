//! `Application::doRunCommand()` gives the input to the helpers of the
//! command's helper set that implement `InputAwareInterface`
//! (`InputAwareHelper`). Upstream has no test for it.
//!
//! Upstream: none

#![expect(clippy::expect_used, reason = "test code; a panic is a test failure")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_console::ConsoleError;
use php2rs_rustfony_console::application::Application;
use php2rs_rustfony_console::command::command::Code;
use php2rs_rustfony_console::helper::helper_set::{HelperInterface, HelperSet};
use php2rs_rustfony_console::helper::input_aware_helper::InputAwareHelper;
use php2rs_rustfony_console::input::SuggestedValues;
use php2rs_rustfony_console::input::input_aware_interface::InputAwareInterface;
use php2rs_rustfony_console::tester::application_tester::{ApplicationTester, RunOptions};

/// A helper that extends `InputAwareHelper`.
#[derive(Default)]
struct AwareHelper {
    parent: InputAwareHelper,
}

impl HelperInterface for AwareHelper {
    fn get_name(&self) -> &'static str {
        "aware"
    }

    fn as_input_aware(&self) -> Option<&dyn InputAwareInterface> {
        Some(&self.parent)
    }
}

fn run(helper: &Arc<AwareHelper>) -> Result<(), ConsoleError> {
    let mut application = Application::default();
    application.set_auto_exit(false);
    let command = application.register("foo")?.expect("registered");
    {
        let mut command = command.lock();
        command
            .add_argument("name", None, "", Value::Null, SuggestedValues::None)?
            .set_code(Code::closure(|_, _| Ok(0)));
        let shared: Arc<dyn HelperInterface> = Arc::<AwareHelper>::clone(helper);
        command.set_helper_set(Arc::new(HelperSet::new(vec![(None, shared)])));
    }
    let mut input = PhpArray::new();
    input.insert("command", Value::from("foo"));
    input.insert("name", Value::from("Fabien"));
    ApplicationTester::new(application).run(input, RunOptions::default())?;
    Ok(())
}

#[test]
fn the_helper_has_no_input_before_the_command_runs() {
    assert!(AwareHelper::default().parent.input().is_none());
}

#[test]
fn the_helper_gets_the_input_of_the_command() -> Result<(), ConsoleError> {
    let helper = Arc::new(AwareHelper::default());
    run(&helper)?;
    let input = helper.parent.input().expect("setInput() was called");
    assert_eq!(Value::from("Fabien"), input.get_argument("name")?);
    Ok(())
}
