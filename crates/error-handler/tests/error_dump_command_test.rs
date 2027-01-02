//! Port of Symfony\Component\ErrorHandler\Tests\Command\ErrorDumpCommandTest.php.
//!
//! Upstream adds the command to `FrameworkBundle`'s `Application` over a
//! kernel stub, which the command never reads; here it is added to
//! Console's `Application`. The temporary directory is one per test (the
//! tests run in parallel), and the stub renderer is a struct.
//!
//! Upstream: symfony/error-handler Tests/Command/ErrorDumpCommandTest.php

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::php_array;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_error_handler::command::error_dump_command::{
    EntrypointLookupInterface, ErrorDumpCommand, ServicesResetterInterface,
};
use php2rs_rustfony_error_handler::exception::flatten_exception::FlattenException;
use php2rs_rustfony_error_handler::throwable::Throwable;
use php2rs_rustfony_error_handler::{Error, ErrorRendererInterface};
use rstest::{fixture, rstest};
use symfony_console::ConsoleError;
use symfony_console::application::Application;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, PathSuggestion};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_filesystem::Filesystem;

/// The stub renderer: `<html><body>Error <code></body></html>`.
struct StubRenderer;

impl ErrorRendererInterface for StubRenderer {
    fn render(&self, exception: &dyn Throwable) -> Result<FlattenException, Error> {
        let status_code = exception.http_status().map_or(500, |(code, _)| code);
        let mut flattened =
            FlattenException::create_from_throwable(exception, None, PhpArray::new());
        flattened.set_as_string(Some(PhpString::from(format!(
            "<html><body>Error {status_code}</body></html>"
        ))));
        Ok(flattened)
    }
}

/// The stub `EntrypointLookupInterface`.
struct StubEntrypointLookup;

impl EntrypointLookupInterface for StubEntrypointLookup {
    fn reset(&self) {}
}

/// `setUp()`: `sys_get_temp_dir().'/error_pages'`, removed.
#[fixture]
fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "error_pages_{}_{}",
        std::process::id(),
        format!("{:?}", std::thread::current().id()).replace(['(', ')'], "")
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn command_tester() -> CommandTester {
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application
        .add_command(
            ErrorDumpCommand::command(
                Filesystem::new(),
                Arc::new(StubRenderer),
                Some(Arc::new(StubEntrypointLookup)),
                None,
            )
            .unwrap(),
        )
        .unwrap();
    CommandTester::new(application.find("error:dump").unwrap())
}

fn input(path: &Path, extra: &[(&str, Value)]) -> PhpArray {
    let mut input = PhpArray::new();
    input.insert("path", Value::from(path.to_str().unwrap()));
    for (key, value) in extra {
        input.insert(*key, value.clone());
    }
    input
}

fn page(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

#[rstest]
fn testDumpPages(tmp_dir: PathBuf) {
    let mut tester = command_tester();
    tester
        .execute(input(&tmp_dir, &[]), ExecuteOptions::default())
        .unwrap();

    assert!(page(&tmp_dir, "404.html").exists());
    assert!(
        std::fs::read_to_string(page(&tmp_dir, "404.html"))
            .unwrap()
            .contains("Error 404")
    );
    std::fs::remove_dir_all(&tmp_dir).unwrap();
}

#[rstest]
fn testDumpPagesOnlyForGivenStatusCodes(tmp_dir: PathBuf) {
    std::fs::create_dir_all(&tmp_dir).unwrap();
    std::fs::write(page(&tmp_dir, "test.html"), b"").unwrap();

    let mut codes = PhpArray::new();
    codes.push(Value::from("400")).unwrap();
    codes.push(Value::from("500")).unwrap();
    let mut tester = command_tester();
    tester
        .execute(
            input(&tmp_dir, &[("status-codes", Value::Array(codes))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(page(&tmp_dir, "test.html").exists());
    assert!(!page(&tmp_dir, "404.html").exists());

    assert!(page(&tmp_dir, "400.html").exists());
    assert!(
        std::fs::read_to_string(page(&tmp_dir, "400.html"))
            .unwrap()
            .contains("Error 400")
    );
    std::fs::remove_dir_all(&tmp_dir).unwrap();
}

#[rstest]
fn testForceRemovalPages(tmp_dir: PathBuf) {
    std::fs::create_dir_all(&tmp_dir).unwrap();
    std::fs::write(page(&tmp_dir, "test.html"), b"").unwrap();

    let mut tester = command_tester();
    tester
        .execute(
            input(&tmp_dir, &[("--force", Value::Bool(true))]),
            ExecuteOptions::default(),
        )
        .unwrap();

    assert!(!page(&tmp_dir, "test.html").exists());
    assert!(page(&tmp_dir, "404.html").exists());
    std::fs::remove_dir_all(&tmp_dir).unwrap();
}

#[test]
fn testCompletePath() {
    let mut command =
        ErrorDumpCommand::command(Filesystem::new(), Arc::new(StubRenderer), None, None).unwrap();
    let mut input = CompletionInput::from_tokens(vec!["error:dump".to_owned()], 1);
    input.bind(command.get_definition().clone()).unwrap();
    let mut suggestions = CompletionSuggestions::default();
    command.complete(&input, &mut suggestions).unwrap();

    assert_eq!(
        Some(PathSuggestion::Directories),
        suggestions.get_path_suggestion()
    );
}

/// The mock `ServicesResetterInterface` and the renderer that reads the
/// number of its resets.
#[derive(Default)]
struct CountedResets(AtomicUsize);

impl ServicesResetterInterface for CountedResets {
    fn reset(&self) -> Result<(), ConsoleError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

impl ErrorRendererInterface for CountedResets {
    fn render(&self, exception: &dyn Throwable) -> Result<FlattenException, Error> {
        let status_code = exception.http_status().map_or(500, |(code, _)| code);
        let resets = self.0.load(Ordering::Relaxed);
        let mut flattened =
            FlattenException::create_from_throwable(exception, None, PhpArray::new());
        flattened.set_as_string(Some(PhpString::from(format!(
            "<html><body>Error {status_code} after {resets} resets</body></html>"
        ))));
        Ok(flattened)
    }
}

#[rstest]
fn testServicesAreResetBeforeEachPage(tmp_dir: PathBuf) {
    let resets = Arc::new(CountedResets::default());
    let command = ErrorDumpCommand::command(
        Filesystem::new(),
        Arc::clone(&resets) as Arc<dyn ErrorRendererInterface + Send + Sync>,
        None,
        Some(Arc::clone(&resets) as Arc<dyn ServicesResetterInterface>),
    )
    .unwrap();
    let mut application = Application::new("UNKNOWN", "UNKNOWN");
    application.add_command(command).unwrap();
    let mut tester = CommandTester::new(application.find("error:dump").unwrap());
    tester
        .execute(
            input(
                &tmp_dir,
                &[("status-codes", Value::Array(php_array!["400", "500"]))],
            ),
            ExecuteOptions::default(),
        )
        .unwrap();

    let pages =
        ["400.html", "500.html"].map(|name| std::fs::read_to_string(page(&tmp_dir, name)).unwrap());
    assert!(pages[0].contains("Error 400 after 1 resets"));
    assert!(pages[1].contains("Error 500 after 2 resets"));
    assert_eq!(2, resets.0.load(Ordering::Relaxed));
    std::fs::remove_dir_all(&tmp_dir).unwrap();
}
