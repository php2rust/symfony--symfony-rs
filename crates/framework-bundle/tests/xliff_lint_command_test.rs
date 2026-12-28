//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\XliffLintCommandTest.php.
//! The application mock of testLintFilesFromBundleDirectory is a
//! `FrameworkBundle` `Application` over a kernel mock whose
//! `locateResource('@AppBundle/Resources')` returns the directory, its own
//! `xliff-lint-test` directory (the tests run at the same time).
//!
//! Upstream: symfony/framework-bundle Tests/Command/XliffLintCommandTest.php

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_framework_bundle::command::xliff_lint_command::XliffLintCommand;
use symfony_console::command::command::Command;
use symfony_console::output::output::VERBOSITY_VERBOSE;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use crate::command_mocks::MockKernel;

/// `setUp()` / `tearDown()`: `sys_get_temp_dir().'/xliff-lint-test'`.
struct Dir(String);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn testGetHelp() {
    let command: Command = XliffLintCommand::command().unwrap();
    let expected =
        "Or find all files in a bundle:\n\n  <info>%command.invocation% @AcmeDemoBundle</info>";

    assert!(command.get_help().contains(expected));
}

#[test]
fn testLintFilesFromBundleDirectory() {
    let dir = Dir(std::env::temp_dir()
        .join(format!("xliff-lint-test-{}", std::process::id()))
        .to_string_lossy()
        .into_owned());
    std::fs::create_dir_all(&dir.0).unwrap();
    let kernel = MockKernel::with_resource("@AppBundle/Resources", &dir.0);
    let mut application = kernel.application();
    application
        .add_command(XliffLintCommand::command().unwrap())
        .unwrap();
    let mut tester = CommandTester::new(application.find("lint:xliff").unwrap());

    let status = tester
        .execute(
            php_array!["filename" => "@AppBundle/Resources"],
            ExecuteOptions {
                verbosity: Some(VERBOSITY_VERBOSE),
                decorated: Some(false),
                interactive: None,
            },
        )
        .unwrap();

    assert_eq!(0, status, "Returns 0 in case of success");
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .trim()
            .contains("[OK] All 0 XLIFF files contain valid syntax")
    );
    assert_eq!(
        vec!["@AppBundle/Resources".to_owned()],
        kernel.locate_resource_calls()
    );
}
