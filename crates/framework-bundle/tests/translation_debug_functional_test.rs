//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\TranslationDebugCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `TransDebug`
//! test case (`functional_app`); the PHP extractor reads `TestBundle`'s
//! files, copied from `upstream/` as installed. The run is also compared
//! with PHP's (`data/functional/TransDebug.json`: its status code and
//! display).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/TranslationDebugCommandTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::KernelTestCaseHooks as _;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_translation::command::translation_debug_command::{
    EXIT_CODE_MISSING, EXIT_CODE_UNUSED,
};

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\TranslationDebugCommandTest";

/// `setUp()`: the application of `static::createKernel(['test_case' =>
/// 'TransDebug', 'root_config' => 'config.yml'])`.
fn set_up(case: &Case) -> Application {
    let kernel = case
        .hooks()
        .create_kernel(
            case,
            &php_array!["test_case" => "TransDebug", "root_config" => "config.yml"],
        )
        .expect("createKernel");
    Application::new(kernel).expect("new Application")
}

/// `createCommandTester()`.
fn create_command_tester(application: &mut Application) -> CommandTester {
    let command = application
        .find("debug:translation")
        .expect("debug:translation");

    CommandTester::new(command)
}

fn test(name: &str, body: impl FnOnce(&mut Application)) {
    with_test_case(CLASS, name, |case| {
        let mut application = set_up(case);
        body(&mut application);
    });
}

#[test]
fn testDumpAllTrans() {
    test("testDumpAllTrans", |application| {
        let mut tester = create_command_tester(application);
        let ret = tester
            .execute(php_array!["locale" => "en"], ExecuteOptions::default())
            .expect("execute");
        let display = tester.get_display(false).expect("display");

        assert_eq!(
            EXIT_CODE_MISSING | EXIT_CODE_UNUSED,
            ret,
            "Returns appropriate exit code in the event of error"
        );
        for line in [
            "missing    messages     hello_from_construct_arg_service",
            "missing    messages     hello_from_subscriber_service",
            "missing    messages     hello_from_property_service",
            "missing    messages     hello_from_method_calls_service",
            "missing    messages     hello_from_controller",
            "unused     validators   This value should be blank.",
            "unused     security     Invalid CSRF token.",
        ] {
            assert!(display.contains(line), "{line:?} in {display}");
        }
    });
}

/// The run gives PHP's status code and display.
#[test]
fn the_run_is_php_s() {
    let recorded = &data("TransDebug").expect("recorded")["kernels"]["config.yml"];
    let expected = recorded["commands"]["translation"][0].clone();
    test("recorded", |application| {
        let mut tester = create_command_tester(application);
        let status = tester
            .execute(
                php_array!["locale" => "en"],
                ExecuteOptions {
                    decorated: Some(false),
                    ..ExecuteOptions::default()
                },
            )
            .expect("execute");
        let actual = serde_json::json!({
            "status": status,
            "display": tester.get_display(false).expect("display"),
        });
        assert_eq!(expected, actual);
    });
}
