//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ContainerLintCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ContainerLint` test case (`functional_app`). Each data set of
//! `containerLintProvider()` runs in its own var directory.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ContainerLintCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::KernelTestCaseHooks as _;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::functional_app::{Case, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ContainerLintCommandTest";

/// `containerLintProvider()`.
const CONTAINER_LINT_PROVIDER: [(&str, bool, i64, &str); 4] = [
    (
        "escaped_percent.yml",
        false,
        0,
        "The container was linted successfully",
    ),
    (
        "escaped_percent.yml",
        true,
        0,
        "The container was linted successfully",
    ),
    (
        "missing_env_var.yml",
        false,
        0,
        "The container was linted successfully",
    ),
    (
        "missing_env_var.yml",
        true,
        1,
        "Environment variable not found: \"BAR\"",
    ),
];

/// `static::createKernel([...])`, `new Application($kernel)` and
/// `createCommandTester()`: a tester of the application's
/// `lint:container`.
fn create_command_tester(case: &Case, options: &PhpArray) -> CommandTester {
    let kernel = case
        .hooks()
        .create_kernel(case, options)
        .expect("createKernel");
    let mut application = Application::new(kernel).expect("new Application");

    CommandTester::new(application.get("lint:container").expect("lint:container"))
}

#[test]
fn testLintContainer() {
    for (set, (config_file, resolve_env_vars, expected_exit_code, expected_output)) in
        CONTAINER_LINT_PROVIDER.into_iter().enumerate()
    {
        with_test_case(CLASS, &format!("testLintContainer-{set}"), |case| {
            let mut tester = create_command_tester(
                case,
                &php_array![
                    "test_case" => "ContainerLint",
                    "root_config" => config_file,
                    "debug" => true,
                ],
            );
            let exit_code = tester
                .execute(
                    php_array!["--resolve-env-vars" => resolve_env_vars],
                    ExecuteOptions::default(),
                )
                .expect("execute");

            let display = tester.get_display(false).expect("display");
            assert_eq!(expected_exit_code, exit_code, "data set #{set}: {display}");
            assert!(
                display.contains(expected_output),
                "data set #{set}: {display}"
            );
        });
    }
}

#[test]
fn testLintContainerChecksServicesOnlyReferencedByTaggedIterators() {
    with_test_case(
        CLASS,
        "testLintContainerChecksServicesOnlyReferencedByTaggedIterators",
        |case| {
            let mut tester = create_command_tester(
                case,
                &php_array!["test_case" => "ContainerLint", "debug" => true],
            );
            let exit_code = tester
                .execute(PhpArray::new(), ExecuteOptions::default())
                .expect("execute");

            let display = tester.get_display(false).expect("display");
            assert_eq!(1, exit_code, "{display}");
            assert!(
                display.contains("Invalid definition for service \"tagged_item\""),
                "{display}"
            );
        },
    );
}
