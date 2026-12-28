//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\RunCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `RunCommand`
//! test case (`functional_app`; its services in `functional_console_commands`).
//! Each run is also compared with PHP's (`data/functional/RunCommand.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/RunCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::test::console_command_assertions::assert_command_is_successful;
use serde_json::Value as Json;
use symfony_console::tester::command_tester::RunOptions;
use symfony_console::tester::execution_result::ExecutionResult;

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\RunCommandTest";

/// `setUp()`, then the test.
fn test(name: &str, body: impl FnOnce(&Case)) {
    with_test_case(CLASS, name, |case| {
        case.boot_kernel(&php_array!["test_case" => "RunCommand", "root_config" => "config.yml"])
            .expect("bootKernel");
        body(case);
    });
}

/// A recorded output with the application's version as this port gives
/// it: PHP's recorder has Composer's `InstalledVersions` (the pretty
/// version of symfony/http-kernel, `8.1.11.0` there); this port has no
/// Composer and gives `Kernel::MAJOR_VERSION.'.'.Kernel::MINOR_VERSION`.
fn without_version(recorded: &Json) -> String {
    let recorded = recorded.as_str().expect("a recorded output");
    let version =
        data("RunCommand").expect("recorded")["versions"]["symfony/http-kernel"]["version"]
            .as_str()
            .expect("http-kernel's version");
    recorded.replacen(
        &format!("Symfony {version} ("),
        &format!(
            "Symfony {}.{} (",
            symfony_http_kernel::kernel::MAJOR_VERSION,
            symfony_http_kernel::kernel::MINOR_VERSION
        ),
        1,
    )
}

/// `static::runCommand($name, $input)` with the input `pairs`, checked
/// against PHP's run of it.
fn run_command(case: &Case, name: &str, pairs: &[(&str, &str)]) -> ExecutionResult {
    let mut input = PhpArray::new();
    let mut recorded_input = serde_json::Map::new();
    for (key, value) in pairs {
        input.insert(*key, Value::from(*value));
        recorded_input.insert((*key).to_owned(), Json::from(*value));
    }
    // PHP's JSON of an empty array is `[]`.
    let recorded_input = if recorded_input.is_empty() {
        Json::Array(Vec::new())
    } else {
        Json::Object(recorded_input)
    };
    let result = case
        .run_command(name, input, RunOptions::default())
        .expect("runCommand");
    let runs = data("RunCommand").expect("recorded")["kernels"]["config.yml"]["run_commands"]
        .as_array()
        .expect("run_commands");
    let run = runs
        .iter()
        .find(|run| run["name"] == name && run["input"] == recorded_input)
        .expect("a recorded run");
    assert_eq!(run["status"], result.status_code, "statusCode");
    assert_eq!(
        without_version(&run["output"]),
        result.get_output(false),
        "output"
    );
    assert_eq!(
        run["error_output"],
        result.get_error_output(false),
        "errorOutput"
    );
    assert_eq!(
        without_version(&run["display"]),
        result.get_display(false),
        "display"
    );
    result
}

#[test]
fn testRunCommandReturnsExecutionResult() {
    test("testRunCommandReturnsExecutionResult", |case| {
        let result = run_command(case, "list", &[]);

        assert_eq!(0, result.status_code);
        assert!(result.get_output(false).contains("Available commands:"));
    });
}

#[test]
fn testRunCommandIsSuccessful() {
    test("testRunCommandIsSuccessful", |case| {
        let result = run_command(case, "list", &[]);

        assert_command_is_successful(&result, "").expect("assertCommandIsSuccessful");
    });
}

#[test]
fn testRunCommandWithArguments() {
    test("testRunCommandWithArguments", |case| {
        let result = run_command(case, "list", &[("namespace", "debug")]);

        assert_command_is_successful(&result, "").expect("assertCommandIsSuccessful");
        assert!(result.get_output(false).contains("debug"));
    });
}

#[test]
fn testRunCommandResolvesArgumentsFromTheContainer() {
    test("testRunCommandResolvesArgumentsFromTheContainer", |case| {
        let result = run_command(case, "app:advanced", &[("name", "test-advanced")]);

        assert_command_is_successful(&result, "").expect("assertCommandIsSuccessful");
        let output = result.get_output(false);
        assert!(output.contains("Autowired: Service injected!"));
        assert!(output.contains("Targeted: Service injected!"));
        assert!(output.contains("Regular: Service injected!"));
        assert!(output.contains("Name: test-advanced"));
    });
}
