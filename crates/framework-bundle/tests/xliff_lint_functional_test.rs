//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\XliffLintCommandTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/XliffLintCommandTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::KernelTestCaseHooks as _;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::functional_app::with_test_case;

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\XliffLintCommandTest";

#[test]
fn testLintFilesOfABundle() {
    with_test_case(CLASS, "testLintFilesOfABundle", |case| {
        let kernel = case
            .hooks()
            .create_kernel(
                case,
                &php_array!["test_case" => "TransDebug", "root_config" => "config.yml"],
            )
            .expect("createKernel");
        let mut application = Application::new(kernel).expect("new Application");
        let mut tester = CommandTester::new(application.find("lint:xliff").expect("lint:xliff"));

        let status = tester
            .execute(
                php_array!["filename" => php_array!["@FrameworkBundle/Tests/DependencyInjection/translations"]],
                ExecuteOptions {
                    decorated: Some(false),
                    ..ExecuteOptions::default()
                },
            )
            .expect("execute");

        let display = tester.get_display(false).expect("display");
        assert_eq!(0, status, "{display}");
        assert!(
            display.contains("[OK] All 1 XLIFF files contain valid syntax."),
            "{display}"
        );
    });
}
