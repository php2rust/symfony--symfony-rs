//! Port of Tests/Command/LintCommandTest.php. The environment is the
//! `twig` service on a `FilesystemLoader` of `tests/fixtures/templates`
//! (a copy of upstream's `Tests/Fixtures/templates`), and the
//! `deprecated_filter` filter comes from an extension (twig-rs has no
//! `addFilter()` after construction): it is only compiled, never run.
//!
//! Upstream: symfony/twig-bridge Tests/Command/LintCommandTest.php

#![expect(
    clippy::disallowed_types,
    reason = "twig's extensions are Rc, as PHP shares them"
)]

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{PhpArray, Value};
use regex::Regex;
use rstest::{fixture, rstest};
use symfony_console::ConsoleError;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::env::{getenv, putenv};
use symfony_console::output::output::VERBOSITY_VERBOSE;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_twig_bridge::command::LintCommand;
use symfony_twig_bridge::service::{EnvironmentObject, ExtensionObject, FilesystemLoaderObject};
use twig::TwigCallable;
use twig::callable::DeprecatedCallableInfo;
use twig::extension::Extension;
use twig::util::callable_arguments::Parameter;

type R = Result<(), ConsoleError>;

/// `setUp()` / `tearDown()`: the files `createFile()` made, removed at
/// the end.
struct Files(Vec<PathBuf>);

impl Files {
    /// `createFile($content)`: a new file in the temporary directory
    /// (`tempnam(sys_get_temp_dir(), 'sf-')`).
    fn create_file(&mut self, content: &str) -> String {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("sf-twig-lint-{}-{n}", std::process::id()));
        std::fs::write(&path, content).expect("temporary file");
        self.0.push(path.clone());
        path.to_string_lossy().into_owned()
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        for file in &self.0 {
            let _ = std::fs::remove_file(file);
        }
    }
}

#[fixture]
fn files() -> Files {
    Files(Vec::new())
}

/// The extension with `deprecated_filter`
/// (`['deprecation_info' => new DeprecatedCallableInfo('foo/bar',
/// '1.1')]`).
struct DeprecatedFilterExtension;

impl Extension for DeprecatedFilterExtension {
    fn name(&self) -> &'static str {
        "DeprecatedFilterExtension"
    }

    fn filters(&self) -> Vec<TwigCallable> {
        vec![
            TwigCallable::filter("deprecated_filter", Some("static fn ($v) => $v"))
                .rust("::identity", vec![Parameter::required("v")])
                .deprecated(DeprecatedCallableInfo::new("foo/bar", "1.1")),
        ]
    }
}

/// `createCommand()`.
fn create_command() -> Result<SharedCommand, ConsoleError> {
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/templates/");
    let loader = FilesystemLoaderObject::new(vec![fixtures.to_owned()], None).unwrap();
    let environment = EnvironmentObject::new(Value::Object(Arc::new(loader)), PhpArray::new());
    environment
        .add_extension(Arc::new(ExtensionObject::new(
            "DeprecatedFilterExtension",
            || Ok(Rc::new(DeprecatedFilterExtension)),
        )))
        .unwrap();

    let command = LintCommand::command(None, environment, None)?;

    let mut application = Application::default();
    application.add_command(command)?;

    application.find("lint:twig")
}

/// `createCommandTester()`.
fn create_command_tester() -> Result<CommandTester, ConsoleError> {
    Ok(CommandTester::new(create_command()?))
}

fn input(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// `['filename' => [$filename]]`.
fn filename_argument(filename: &str) -> (&'static str, Value) {
    (
        "filename",
        Value::Array(PhpArray::list([Value::string(filename)])),
    )
}

/// `['verbosity' => OutputInterface::VERBOSITY_VERBOSE, 'decorated' =>
/// false]`.
fn verbose() -> ExecuteOptions {
    ExecuteOptions {
        verbosity: Some(VERBOSITY_VERBOSE),
        decorated: Some(false),
        interactive: None,
    }
}

/// `['decorated' => false]`.
fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

fn assert_matches(pattern: &str, display: &str) {
    assert!(
        Regex::new(pattern).unwrap().is_match(display),
        "/{pattern}/ in:\n{display}"
    );
}

/// `assertStringMatchesFormat('%A::error file=%s,line=1,col=0::Unexpected
/// token "end of template" ("end of print statement" expected).%A')`.
fn assert_github_error(display: &str) {
    assert_matches(
        r#"(?s)^.*::error file=[^\r\n]+,line=1,col=0::Unexpected token "end of template" \("end of print statement" expected\)\..*$"#,
        display,
    );
}

#[rstest]
fn testLintCorrectFile(mut files: Files) -> R {
    let mut tester = create_command_tester()?;
    let filename = files.create_file("{{ foo }}");

    let ret = tester.execute(input(vec![filename_argument(&filename)]), verbose())?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.trim().contains("OK in"));
    Ok(())
}

#[rstest]
fn testLintIncorrectFile(mut files: Files) -> R {
    let mut tester = create_command_tester()?;
    let filename = files.create_file("{{ foo");

    let ret = tester.execute(input(vec![filename_argument(&filename)]), undecorated())?;

    assert_eq!(1, ret, "Returns 1 in case of error");
    assert_matches(r"ERROR  in \S+ \(line ", tester.get_display(false)?.trim());
    Ok(())
}

#[rstest]
fn testLintFileNotReadable(mut files: Files) -> R {
    let mut tester = create_command_tester()?;
    let filename = files.create_file("");
    std::fs::remove_file(&filename).unwrap();

    let error = tester
        .execute(input(vec![filename_argument(&filename)]), undecorated())
        .expect_err("RuntimeException");

    assert!(error.is_runtime(), "{}", error.class());
    Ok(())
}

#[rstest]
fn testLintFileCompileTimeException(mut files: Files) -> R {
    let mut tester = create_command_tester()?;
    let filename = files.create_file("{{ 2|number_format(2, decimal_point='.', ',') }}");

    let ret = tester.execute(input(vec![filename_argument(&filename)]), undecorated())?;

    assert_eq!(1, ret, "Returns 1 in case of error");
    assert_matches(r"ERROR  in \S+ \(line ", tester.get_display(false)?.trim());
    Ok(())
}

/// When deprecations are not reported by the command, the testsuite
/// reporter would catch them (`#[IgnoreDeprecations]`).
#[rstest]
fn testLintFileWithNotReportedDeprecation(mut files: Files) -> R {
    let mut tester = create_command_tester()?;
    let filename = files.create_file("{{ foo|deprecated_filter }}");

    let ret = tester.execute(input(vec![filename_argument(&filename)]), verbose())?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.trim().contains("OK in"));
    Ok(())
}

#[rstest]
fn testLintFileWithReportedDeprecation(mut files: Files) -> R {
    let mut tester = create_command_tester()?;
    let filename = files.create_file("{{ foo|deprecated_filter }}");

    let ret = tester.execute(
        input(vec![
            filename_argument(&filename),
            ("--show-deprecations", Value::Bool(true)),
        ]),
        verbose(),
    )?;

    assert_eq!(1, ret, "Returns 1 in case of error");
    let display = tester.get_display(false)?;
    assert_matches(r"DEPRECATION  in \S+ \(line 1\)", display.trim());
    assert!(
        display
            .trim()
            .contains("Filter \"deprecated_filter\" is deprecated")
    );
    Ok(())
}

#[rstest]
fn testLintFileWithMultipleReportedDeprecation(mut files: Files) -> R {
    let mut tester = create_command_tester()?;
    let filename = files.create_file("{{ foo|deprecated_filter }}\n{{ bar|deprecated_filter }}");

    let ret = tester.execute(
        input(vec![
            filename_argument(&filename),
            ("--show-deprecations", Value::Bool(true)),
        ]),
        verbose(),
    )?;

    assert_eq!(1, ret, "Returns 1 in case of error");
    let display = tester.get_display(false)?;
    assert_matches(r"DEPRECATION  in \S+ \(line 1\)", display.trim());
    assert_matches(r"DEPRECATION  in \S+ \(line 2\)", display.trim());
    assert!(
        display
            .trim()
            .contains("Filter \"deprecated_filter\" is deprecated")
    );
    Ok(())
}

#[test]
fn testLintDefaultPaths() -> R {
    let mut tester = create_command_tester()?;
    let ret = tester.execute(PhpArray::new(), verbose())?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.trim().contains("OK in"));
    Ok(())
}

#[rstest]
fn testLintIncorrectFileWithGithubFormat(mut files: Files) -> R {
    let filename = files.create_file("{{ foo");
    let mut tester = create_command_tester()?;
    tester.execute(
        input(vec![
            filename_argument(&filename),
            ("--format", Value::string("github")),
        ]),
        undecorated(),
    )?;
    assert_eq!(1, tester.get_status_code()?, "Returns 1 in case of error");
    assert_github_error(tester.get_display(false)?.trim());
    Ok(())
}

#[rstest]
fn testLintAutodetectsGithubActionEnvironment(mut files: Files) -> R {
    let prev = getenv("GITHUB_ACTIONS");
    putenv("GITHUB_ACTIONS", None);

    putenv("GITHUB_ACTIONS", Some("1"));

    let filename = files.create_file("{{ foo");
    let result = create_command_tester().and_then(|mut tester| {
        tester.execute(input(vec![filename_argument(&filename)]), undecorated())?;
        tester.get_display(false)
    });

    putenv("GITHUB_ACTIONS", prev.as_deref().filter(|p| !p.is_empty()));

    assert_github_error(result?.trim());
    Ok(())
}

/// `provideCompletionSuggestions()`.
#[rstest]
#[case::option(&["--format", ""], &["txt", "json", "github"])]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) -> R {
    let tester = CommandCompletionTester::new(create_command()?);

    assert_eq!(expected_suggestions, tester.complete(input)?);
    Ok(())
}
