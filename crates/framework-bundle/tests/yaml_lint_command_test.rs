//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\YamlLintCommandTest.php.
//! Each test has its own `yml-lint-test` directory (the tests run at the
//! same time). The application mock of testLintFilesFromBundleDirectory
//! is a `FrameworkBundle` `Application` over a kernel mock whose
//! `locateResource('@AppBundle/Resources')` returns the directory.
//!
//! Upstream: symfony/framework-bundle Tests/Command/YamlLintCommandTest.php

use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::php_array;
use rstest::{fixture, rstest};
use symfony_console::application::Application as BaseApplication;
use symfony_console::command::command::Command;
use symfony_console::output::output::VERBOSITY_VERBOSE;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_framework_bundle::command::yaml_lint_command::YamlLintCommand;

use crate::command_mocks::MockKernel;

/// `setUp()` / `tearDown()`: `sys_get_temp_dir().'/yml-lint-test'` and
/// the files made in it.
struct Files {
    dir: String,
    files: Vec<String>,
}

impl Files {
    /// `createFile($content)`: `tempnam($dir, 'sf-')`.
    fn create_file(&mut self, content: &str) -> String {
        let filename = format!("{}/sf-{}", self.dir, self.files.len());
        std::fs::write(&filename, content).unwrap();
        self.files.push(filename.clone());
        filename
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[fixture]
fn files() -> Files {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir()
        .join(format!(
            "yml-lint-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ))
        .to_string_lossy()
        .into_owned();
    std::fs::create_dir_all(&dir).unwrap();
    Files {
        dir,
        files: Vec::new(),
    }
}

/// `createCommandTester()` with `new BaseApplication()`.
fn create_command_tester() -> CommandTester {
    let mut application = BaseApplication::default();
    application
        .add_command(YamlLintCommand::command().unwrap())
        .unwrap();

    CommandTester::new(application.find("lint:yaml").unwrap())
}

fn options(verbosity: Option<i64>) -> ExecuteOptions {
    ExecuteOptions {
        verbosity,
        decorated: Some(false),
        interactive: None,
    }
}

#[rstest]
fn testLintCorrectFile(mut files: Files) {
    let mut tester = create_command_tester();
    let filename = files.create_file("foo: bar");

    let status = tester
        .execute(
            php_array!["filename" => filename],
            options(Some(VERBOSITY_VERBOSE)),
        )
        .unwrap();

    assert_eq!(0, status, "Returns 0 in case of success");
    assert!(tester.get_display(false).unwrap().trim().contains("OK"));
}

#[rstest]
fn testLintIncorrectFile(mut files: Files) {
    let incorrect_content = "\nfoo:\nbar";
    let mut tester = create_command_tester();
    let filename = files.create_file(incorrect_content);

    tester
        .execute(php_array!["filename" => filename], options(None))
        .unwrap();

    assert_eq!(
        1,
        tester.get_status_code().unwrap(),
        "Returns 1 in case of error"
    );
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .trim()
            .contains("Unable to parse at line 3 (near \"bar\").")
    );
}

#[rstest]
fn testLintFileNotReadable(mut files: Files) {
    let mut tester = create_command_tester();
    let filename = files.create_file("");
    std::fs::remove_file(&filename).unwrap();

    let error = tester
        .execute(php_array!["filename" => filename], options(None))
        .unwrap_err();

    assert!(error.is_runtime(), "{error:?}");
}

#[test]
fn testGetHelp() {
    let command: Command = YamlLintCommand::command().unwrap();
    let expected =
        "Or find all files in a bundle:\n\n  <info>php %command.full_name% @AcmeDemoBundle</info>";

    assert!(command.get_help().contains(expected));
}

#[rstest]
fn testLintFilesFromBundleDirectory(files: Files) {
    let kernel = MockKernel::with_resource("@AppBundle/Resources", &files.dir);
    let mut application = kernel.application();
    application
        .add_command(YamlLintCommand::command().unwrap())
        .unwrap();
    let mut tester = CommandTester::new(application.find("lint:yaml").unwrap());

    let status = tester
        .execute(
            php_array!["filename" => "@AppBundle/Resources"],
            options(Some(VERBOSITY_VERBOSE)),
        )
        .unwrap();

    assert_eq!(0, status, "Returns 0 in case of success");
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .trim()
            .contains("[OK] All 0 YAML files contain valid syntax")
    );
    assert_eq!(
        vec!["@AppBundle/Resources".to_owned()],
        kernel.locate_resource_calls()
    );
}
