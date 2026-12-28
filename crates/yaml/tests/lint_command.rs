//! `LintCommandTest`, with upstream's names, assertions and provider rows.
//! The test's `Foo::TEST` constant is defined in the parser's
//! environment, as PHP finds it among the loaded classes.
//! testLintThrowsWhenSchemaOptionUsedWithoutLibrary is upstream's test for
//! an installation without opis/json-schema, which skips it otherwise; a
//! validator that is not supported stands for that installation here.
//!
//! Upstream: symfony/yaml Tests/Command/LintCommandTest.php

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers; a panic is a test failure"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_yaml::command::lint_command::LintCommand;
use php2rs_rustfony_yaml::schema::{SchemaResolverInterface, SchemaValidatorInterface, Violation};
use php2rs_rustfony_yaml::{Environment, SchemaError};
use regex::Regex;
use serde_json::{Value as Json, json};
use symfony_console::ConsoleError;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::command::command::Command;
use symfony_console::completion::completion_input::CompletionInput;
use symfony_console::completion::suggestion::{CompletionSuggestions, PathSuggestion};
use symfony_console::env::{getenv, putenv};
use symfony_console::output::output::VERBOSITY_VERBOSE;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

type R = Result<(), ConsoleError>;

/// `setUp()` / `tearDown()`: files in a directory of this test in
/// `sys_get_temp_dir()`.
///
/// Each test has its own directory: the tests of this program run at the
/// same time, and some need a `schema.json` that others must not find.
struct Files(PathBuf);

/// A new number each time, for `tempnam()`.
fn next() -> usize {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

impl Files {
    fn new() -> Self {
        let directory =
            std::env::temp_dir().join(format!("sf_yaml_{}_{}", std::process::id(), next()));
        std::fs::create_dir_all(&directory).expect("temporary directory");
        Self(directory)
    }

    /// The directory, with slashes.
    fn dir(&self) -> String {
        slashes(&self.0)
    }

    /// `createFile($content)`: `tempnam()`, a new name each time.
    fn create_file(&self, content: &str) -> String {
        self.create_named_file(&format!("sf-{}", next()), content)
    }

    fn create_named_file(&self, name: &str, content: &str) -> String {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().expect("directory")).expect("temporary directory");
        std::fs::write(&path, content).expect("temporary file");
        slashes(&path)
    }

    /// `createPackageFile($content)`.
    fn create_package_file(&self, content: &str) -> String {
        self.create_named_file(&format!("packages/sf-{}", next()), content)
    }

    /// `createSchemaFile()`.
    fn create_schema_file(&self) -> String {
        self.create_file(&schema())
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn schema() -> String {
    json!({
        "type": "object",
        "properties": {
            "name": {"type": "string"},
            "version": {"type": "integer"},
        },
    })
    .to_string()
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A stub of `SchemaResolverInterface`: the schema of every file.
struct StubResolver(String);

impl SchemaResolverInterface for StubResolver {
    fn resolve(&self, _content: &[u8], _file: Option<&PhpString>) -> Option<PhpString> {
        Some(self.0.as_str().into())
    }
}

/// `createValidator($supported)`: a content with "invalid" has a violation.
struct StubValidator {
    supported: bool,
}

impl SchemaValidatorInterface for StubValidator {
    fn is_supported(&self) -> bool {
        self.supported
    }

    fn validate(
        &self,
        _data: &Value,
        _schema: &PhpString,
        content: Option<&[u8]>,
    ) -> Result<Vec<Violation>, SchemaError> {
        assert!(self.supported, "validate() must not be called");
        let content = String::from_utf8_lossy(content.unwrap_or_default());
        Ok(if content.contains("invalid") {
            vec![Violation {
                message: "Invalid".to_owned(),
                line: 1,
            }]
        } else {
            Vec::new()
        })
    }
}

fn lint_command() -> LintCommand {
    LintCommand::new(Arc::new(Environment::new()), None, None)
}

/// `new CommandTester($application->find('lint:yaml'))` with the command.
fn tester_of(command: LintCommand) -> Result<CommandTester, ConsoleError> {
    let mut application = Application::default();
    application.add_command(Command::with_handler(command, None)?)?;
    Ok(CommandTester::new(application.find("lint:yaml")?))
}

/// `execute(['filename' => $filename] + $options, $execute)`.
fn lint(
    tester: &mut CommandTester,
    filename: &str,
    options: &[(&str, Value)],
    execute: ExecuteOptions,
) -> Result<i64, ConsoleError> {
    let mut entries = vec![("filename", Value::string(filename))];
    entries.extend(options.iter().cloned());
    tester.execute(input(entries), execute)
}

/// The default command on a file with the content, `['decorated' => false]`.
fn lint_content(content: &str, options: &[(&str, Value)]) -> Result<(i64, String), ConsoleError> {
    let files = Files::new();
    let mut tester = create_command_tester()?;
    let filename = files.create_file(content);
    let status = lint(&mut tester, &filename, options, undecorated())?;
    Ok((status, tester.get_display(false)?))
}

/// `preg_replace('~\s*\n\s*(// )?~', ' ', $display)`: the comment style wraps
/// at 80 columns and prefixes every line with "//".
fn unwrapped(display: &str) -> String {
    Regex::new(r"\s*\n\s*(// )?")
        .expect("pattern")
        .replace_all(display, " ")
        .into_owned()
}

/// Without the wrap prefix and every whitespace.
fn compact(display: &str) -> String {
    Regex::new(r"\n\s*// ")
        .expect("pattern")
        .replace_all(display, "")
        .split_whitespace()
        .collect()
}

/// `createCommand()`.
fn create_command() -> Result<SharedCommand, ConsoleError> {
    let mut environment = Environment::new();
    environment.constants.define(
        r"Symfony\Component\Yaml\Tests\Command\Foo::TEST",
        Value::string("foo"),
    );
    let mut application = Application::default();
    application.add_command(LintCommand::command(
        None,
        Arc::new(environment),
        None,
        None,
    )?)?;
    application.find("lint:yaml")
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

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::string(*v))))
}

fn verbose() -> ExecuteOptions {
    ExecuteOptions {
        verbosity: Some(VERBOSITY_VERBOSE),
        decorated: Some(false),
        interactive: None,
    }
}

fn undecorated() -> ExecuteOptions {
    ExecuteOptions {
        decorated: Some(false),
        ..ExecuteOptions::default()
    }
}

/// `assertStringMatchesFormat()` with `%A` and `%s`.
fn matches_format(format: &str, text: &str) -> bool {
    let mut pattern = String::from("(?s)^");
    let mut rest = format;
    while let Some(at) = rest.find('%') {
        pattern.push_str(&regex::escape(&rest[..at]));
        match rest.as_bytes().get(at + 1) {
            Some(b'A') => pattern.push_str(".*"),
            Some(b's') => pattern.push_str("[^\\r\\n]+"),
            _ => pattern.push_str(&regex::escape(&rest[at..at + 2])),
        }
        rest = &rest[at + 2..];
    }
    pattern.push_str(&regex::escape(rest));
    pattern.push('$');
    Regex::new(&pattern).is_ok_and(|r| r.is_match(text))
}

#[test]
fn testLintCorrectFile() -> R {
    let files = Files::new();
    let mut tester = create_command_tester()?;
    let filename = files.create_file("foo: bar");

    let ret = tester.execute(
        input(vec![("filename", Value::string(filename))]),
        verbose(),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.trim().starts_with("// OK in "));
    Ok(())
}

#[test]
fn testLintCorrectFiles() -> R {
    let files = Files::new();
    let mut tester = create_command_tester()?;
    let filename1 = files.create_file("foo: bar");
    let filename2 = files.create_file("bar: baz");

    let ret = tester.execute(
        input(vec![("filename", list(&[&filename1, &filename2]))]),
        verbose(),
    )?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert!(tester.get_display(false)?.trim().starts_with("// OK in "));
    Ok(())
}

#[test]
fn testLintIncorrectFile() -> R {
    let files = Files::new();
    let incorrect_content = "\nfoo:\nbar";
    let mut tester = create_command_tester()?;
    let filename = files.create_file(incorrect_content);

    let ret = tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    )?;

    assert_eq!(1, ret, "Returns 1 in case of error");
    assert!(
        tester
            .get_display(false)?
            .trim()
            .contains("Unable to parse at line 3 (near \"bar\").")
    );
    Ok(())
}

#[test]
fn testLintIncorrectFileWithMarkup() -> R {
    let files = Files::new();
    let mut tester = create_command_tester()?;
    let filename = files.create_file("foo: bar\n</info>baz");

    let ret = tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    )?;

    assert_eq!(1, ret);
    assert!(
        tester
            .get_display(false)?
            .contains(">> Unable to parse at line 2 (near \"</info>baz\").")
    );
    Ok(())
}

/// Upstream changes to the directory of the files; the tests of this
/// program share one working directory, so the names are relative to it.
#[test]
fn testLintFilesWithMarkupInTheirName() -> R {
    let directory = "../../target/yaml-lint-markup";
    std::fs::create_dir_all(directory).expect("temporary directory");
    let valid = format!("{directory}/a<comment>.yaml");
    let invalid = format!("{directory}/b<comment>.yaml");
    if std::fs::write(&valid, "foo: bar").is_err() || std::fs::write(&invalid, "foo:\nbar").is_err()
    {
        eprintln!("skipped: The filesystem does not support \"<\" and \">\" in file names.");
        return Ok(());
    }

    let mut tester = create_command_tester()?;
    tester.execute(
        input(vec![("filename", list(&[&valid, &invalid]))]),
        verbose(),
    )?;

    let display = tester.get_display(false)?;
    assert!(display.contains(&format!("// OK in {valid}")), "{display}");
    assert!(
        display.contains(&format!("ERROR  in {invalid}")),
        "{display}"
    );
    let _ = std::fs::remove_dir_all(directory);
    Ok(())
}

#[test]
fn testLintIncorrectFileWithJsonFormat() -> R {
    let files = Files::new();
    let mut tester = create_command_tester()?;
    let filename = files.create_file("foo: bar\n<comment>baz");

    let ret = tester.execute(
        input(vec![
            ("filename", Value::string(filename.as_str())),
            ("--format", Value::string("json")),
        ]),
        ExecuteOptions {
            decorated: Some(true),
            ..ExecuteOptions::default()
        },
    )?;

    assert_eq!(1, ret);
    let display: Json = serde_json::from_str(&tester.get_display(false)?).expect("JSON");
    assert_eq!(
        json!([{
            "file": filename,
            "line": 2,
            "valid": false,
            "message": "Unable to parse at line 2 (near \"<comment>baz\").",
        }]),
        display
    );
    Ok(())
}

#[test]
fn testLintFileWithInvalidUtf8NameWithJsonFormat() -> R {
    let files = Files::new();
    let directory = files.dir();
    let filename = [directory.as_bytes(), b"/\xFF.yaml"].concat();
    let written = php2rs_compatibility_tools::value::path::to_path(&filename)
        .filter(|path| std::fs::write(path, "foo: bar").is_ok());
    let Some(path) = written else {
        eprintln!("skipped: The filesystem does not support non-UTF-8 file names.");
        return Ok(());
    };

    let mut tester = create_command_tester()?;
    let ret = tester.execute(
        input(vec![
            ("filename", Value::String(filename.as_slice().into())),
            ("--format", Value::string("json")),
        ]),
        undecorated(),
    );
    let _ = std::fs::remove_file(path);

    assert_eq!(0, ret?);
    let display: Json = serde_json::from_str(&tester.get_display(false)?).expect("JSON");
    assert_eq!(
        display[0]["file"],
        format!("{directory}/\u{FFFD}.yaml").as_str()
    );
    Ok(())
}

#[test]
fn testLintIncorrectFileWithGithubFormat() -> R {
    let files = Files::new();
    let incorrect_content = "foo:\nbar";
    let mut tester = create_command_tester()?;
    let filename = files.create_file(incorrect_content);

    tester.execute(
        input(vec![
            ("filename", Value::string(filename)),
            ("--format", Value::string("github")),
        ]),
        undecorated(),
    )?;

    assert_eq!(1, tester.get_status_code()?, "Returns 1 in case of error");
    assert!(matches_format(
        "%A::error file=%s,line=2,col=0::Unable to parse at line 2 (near \"bar\")%A",
        tester.get_display(false)?.trim()
    ));
    Ok(())
}

#[test]
fn testLintIncorrectFileWithGitlabFormat() -> R {
    let files = Files::new();
    let mut tester = create_command_tester()?;
    let filename = files.create_file("foo:\nbar");

    let ret = lint(
        &mut tester,
        &filename,
        &[("--format", Value::string("gitlab"))],
        undecorated(),
    )?;

    assert_eq!(1, ret, "Returns 1 in case of error");
    let report: Json = serde_json::from_str(&tester.get_display(false)?).expect("JSON");
    assert_eq!(Some(1), report.as_array().map(Vec::len));
    let issue = &report[0];
    assert_eq!("yaml-lint", issue["check_name"]);
    assert_eq!("major", issue["severity"]);
    assert!(
        issue["description"]
            .as_str()
            .is_some_and(|d| d.contains("Unable to parse at line 2 (near \"bar\")"))
    );
    assert_eq!(filename.as_str(), issue["location"]["path"]);
    assert_eq!(2, issue["location"]["lines"]["begin"]);
    assert!(issue["fingerprint"].as_str().is_some_and(|f| !f.is_empty()));
    Ok(())
}

#[test]
fn testLintCorrectFileWithGitlabFormat() -> R {
    let (ret, display) = lint_content("foo: bar", &[("--format", Value::string("gitlab"))])?;

    assert_eq!(0, ret, "Returns 0 in case of success");
    assert_eq!(
        json!([]),
        serde_json::from_str::<Json>(&display).expect("JSON")
    );
    Ok(())
}

#[test]
fn testLintAutodetectsGithubActionEnvironment() -> R {
    let files = Files::new();
    let prev = getenv("GITHUB_ACTIONS");
    putenv("GITHUB_ACTIONS", None);

    putenv("GITHUB_ACTIONS", Some("1"));
    let incorrect_content = "foo:\nbar";
    let mut tester = create_command_tester()?;
    let filename = files.create_file(incorrect_content);

    let result = tester.execute(
        input(vec![("filename", Value::string(filename))]),
        undecorated(),
    );
    let display = tester.get_display(false);
    putenv("GITHUB_ACTIONS", prev.as_deref().filter(|p| !p.is_empty()));

    result?;
    assert!(matches_format(
        "%A::error file=%s,line=2,col=0::Unable to parse at line 2 (near \"bar\")%A",
        display?.trim()
    ));
    Ok(())
}

#[test]
fn testConstantAsKey() -> R {
    let files = Files::new();
    let yaml = "!php/const 'Symfony\\Component\\Yaml\\Tests\\Command\\Foo::TEST': bar";
    let filename = files.create_file(yaml);
    let ret = create_command_tester()?.execute(
        input(vec![("filename", Value::string(filename))]),
        verbose(),
    )?;
    assert_eq!(0, ret, "lint:yaml exits with code 0 in case of success");
    Ok(())
}

#[test]
fn testCustomTags() -> R {
    let files = Files::new();
    let filename = files.create_file("foo: !my_tag {foo: bar}");
    let ret = create_command_tester()?.execute(
        input(vec![
            ("filename", Value::string(filename)),
            ("--parse-tags", Value::Bool(true)),
        ]),
        verbose(),
    )?;
    assert_eq!(0, ret, "lint:yaml exits with code 0 in case of success");
    Ok(())
}

#[test]
fn testCustomTagsError() -> R {
    let files = Files::new();
    let filename = files.create_file("foo: !my_tag {foo: bar}");
    let ret = create_command_tester()?.execute(
        input(vec![("filename", Value::string(filename))]),
        verbose(),
    )?;
    assert_eq!(1, ret, "lint:yaml exits with code 1 in case of error");
    Ok(())
}

const VALID: &str = "All 1 YAML files contain valid syntax.";

#[test]
fn testLintValidatesAgainstSchemaOption() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let (ret, display) = lint_content(
        "name: Symfony\nversion: 8",
        &[("--schema", Value::string(schema))],
    )?;

    assert_eq!(0, ret, "exits with code 0 when the content matches");
    assert!(display.contains("contain valid syntax and conform to the schema"));
    Ok(())
}

#[test]
fn testLintReportsSchemaViolationWithOption() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let (ret, display) = lint_content(
        "version: not-an-integer",
        &[("--schema", Value::string(schema))],
    )?;

    assert_eq!(1, ret, "exits with code 1 when the content violates it");
    assert!(display.contains("ERROR"));
    Ok(())
}

fn map_and_list_schema(files: &Files) -> Value {
    Value::string(
        files.create_file(
            &json!({
                "type": "object",
                "properties": {
                    "map": {"type": "object"},
                    "list": {"type": "array"},
                },
            })
            .to_string(),
        ),
    )
}

#[test]
fn testLintValidatesMappingsAsObjectsAndSequencesAsArrays() -> R {
    let files = Files::new();
    let options = [("--schema", map_and_list_schema(&files))];

    for (expected, content, message) in [
        (
            0,
            "map: {}\nlist: []",
            "An empty mapping is an object and an empty sequence is an array",
        ),
        (
            0,
            "map: {0: a, 1: b}\nlist: [a, b]",
            "A mapping with integer keys is an object",
        ),
        (1, "list: {}", "An empty mapping is not an array"),
        (1, "map: []", "An empty sequence is not an object"),
    ] {
        assert_eq!(expected, lint_content(content, &options)?.0, "{message}");
    }
    Ok(())
}

#[test]
fn testLintValidatesUnquotedDatesAsStrings() -> R {
    let files = Files::new();
    let schema = files.create_file(
        &json!({
            "type": "object",
            "properties": {
                "date": {"type": "string"},
                "datetime": {"type": "string"},
                "dates": {
                    "type": "object",
                    "properties": {"2026-06-15": {"type": "string"}},
                    "additionalProperties": false,
                },
            },
        })
        .to_string(),
    );
    let options = [("--schema", Value::string(schema))];

    for (content, message) in [
        ("date: 2026-06-15", "An unquoted date is a string"),
        (
            "datetime: 2026-06-15T10:00:00Z",
            "An unquoted date-time is a string",
        ),
        (
            "dates:\n    2026-06-15: release",
            "An unquoted date key is a string",
        ),
    ] {
        assert_eq!(0, lint_content(content, &options)?.0, "{message}");
    }
    Ok(())
}

#[test]
fn testLintReportsInvalidDateWhenValidatingAgainstSchema() -> R {
    let files = Files::new();
    let schema = files.create_file(
        &json!({"type": "object", "properties": {"date": {"type": "string"}}}).to_string(),
    );

    for options in [vec![], vec![("--schema", Value::string(schema))]] {
        let (ret, display) = lint_content("date: 2024-50-50", &options)?;
        assert_eq!(1, ret, "An invalid date is a syntax error");
        assert!(display.contains("invalid date"), "{display}");
    }
    Ok(())
}

#[test]
fn testLintReportsDateKeysThatDuplicateStringKeysWhenValidatingAgainstSchema() -> R {
    let files = Files::new();
    let schema = files.create_file("{}");

    let (ret, display) = lint_content(
        "2026-06-15: a\n\"2026-06-15\": b",
        &[
            ("--schema", Value::string(schema)),
            ("--format", Value::string("json")),
        ],
    )?;

    assert_eq!(1, ret);
    let result: Json = serde_json::from_str(&display).expect("JSON");
    assert_eq!(false, result[0]["valid"]);
    assert_eq!(2, result[0]["line"]);
    assert!(
        result[0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("Duplicate key \"2026-06-15\""))
    );
    Ok(())
}

#[test]
fn testLintValidatesTheValueUnderACustomTag() -> R {
    let files = Files::new();
    let options = [
        ("--schema", map_and_list_schema(&files)),
        ("--parse-tags", Value::Bool(true)),
    ];

    for (expected, content, message) in [
        (
            0,
            "list: !my_tag [a, b]",
            "A sequence under a custom tag is an array",
        ),
        (
            1,
            "list: !my_tag a",
            "A string under a custom tag is not an array",
        ),
        (
            1,
            "map: !my_tag a",
            "A string under a custom tag is not an object",
        ),
    ] {
        assert_eq!(expected, lint_content(content, &options)?.0, "{message}");
    }
    Ok(())
}

#[test]
fn testLintReportsAllSchemaViolations() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();

    let (ret, display) = lint_content(
        "name: 8\nversion: not-an-integer",
        &[("--schema", Value::string(schema))],
    )?;

    assert_eq!(1, ret);
    assert!(display.contains("name:"));
    assert!(display.contains("version:"));
    Ok(())
}

#[test]
fn testLintReportsUnresolvableSchemaAsError() -> R {
    let (ret, display) = lint_content(
        "name: Symfony\nversion: 8",
        &[("--schema", Value::string("/nonexistent/schema.json"))],
    )?;

    // An unresolvable schema is reported as a file error, it does not abort the command.
    assert_eq!(1, ret, "exits with code 1 when the schema cannot be loaded");
    assert!(display.contains("ERROR"));
    Ok(())
}

/// The status and the display of a file whose content names the schema
/// file next to it.
fn lint_with_header(
    header: &str,
    content: &str,
    options: &[(&str, Value)],
) -> Result<(i64, String), ConsoleError> {
    let files = Files::new();
    let schema = files.create_schema_file();
    let filename = files.create_file(&format!("{header}{}\n{content}", basename(&schema)));
    let mut tester = create_command_tester()?;
    let ret = lint(&mut tester, &filename, options, undecorated())?;
    Ok((ret, tester.get_display(false)?))
}

#[test]
fn testLintValidatesAgainstSchemaHeader() -> R {
    let (ret, _) = lint_with_header(
        "# yaml-language-server: $schema=",
        "version: not-an-integer",
        &[("--check-schema", Value::Null)],
    )?;

    assert_eq!(1, ret, "uses the schema declared in the file header");
    Ok(())
}

#[test]
fn testLintValidatesAgainstShortSchemaHeader() -> R {
    let (ret, _) = lint_with_header(
        "# $schema: ",
        "version: not-an-integer",
        &[("--check-schema", Value::Null)],
    )?;

    assert_eq!(1, ret, "uses the short schema header");
    Ok(())
}

#[test]
fn testLintDoesNotValidateFileWithNoneSchemaHeader() -> R {
    for (name, options) in [
        ("by default", vec![]),
        ("with --check-schema", vec![("--check-schema", Value::Null)]),
    ] {
        let files = Files::new();
        let filename = files.create_file("# $schema: none\nversion: not-an-integer");
        let mut tester = create_command_tester()?;
        let ret = lint(&mut tester, &filename, &options, verbose())?;

        assert_eq!(0, ret, "{name}");
        assert!(
            unwrapped(&tester.get_display(false)?).contains("(no schema)"),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn testLintValidatesFileWithNoneSchemaHeaderAgainstSchemaOption() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let (ret, _) = lint_content(
        "# $schema: none\nversion: not-an-integer",
        &[("--schema", Value::string(schema))],
    )?;

    assert_eq!(1, ret, "The --schema option applies to all files");
    Ok(())
}

#[test]
fn testLintReadsNoneSchemaOptionAsAPath() -> R {
    let (ret, display) = lint_content("version: 8", &[("--schema", Value::string("none"))])?;

    assert_eq!(1, ret);
    assert!(display.contains("Unable to validate against schema \"none\""));
    Ok(())
}

#[test]
fn testLintDisplaysSchemaPerFileInVerboseMode() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let filename = files.create_file("name: Symfony\nversion: 8");

    let mut tester = create_command_tester()?;
    lint(
        &mut tester,
        &filename,
        &[("--schema", Value::string(schema))],
        verbose(),
    )?;

    assert!(unwrapped(&tester.get_display(false)?).contains("validated against"));
    Ok(())
}

#[test]
fn testLintUsesTheInjectedSchemaResolver() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let filename = files.create_file("version: not-an-integer");

    let mut tester = tester_of(lint_command().with_schema_resolver(StubResolver(schema)))?;
    let ret = lint(
        &mut tester,
        &filename,
        &[("--check-schema", Value::Null)],
        undecorated(),
    )?;

    assert_eq!(1, ret, "validates against the schema of the resolver");
    Ok(())
}

#[test]
fn testLintDisplaysSchemaRelativeToTheBaseDir() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let filename = files.create_file("name: Symfony\nversion: 8");

    let mut tester = tester_of(lint_command().with_base_dir(files.dir()))?;
    lint(
        &mut tester,
        &filename,
        &[("--schema", Value::string(schema.as_str()))],
        verbose(),
    )?;

    let display = unwrapped(&tester.get_display(false)?);
    let expected = format!("validated against {}", basename(&schema));
    assert!(display.contains(&expected), "{display}");
    Ok(())
}

#[test]
fn testLintDisplaysSchemaWithMarkupInItsPath() -> R {
    let files = Files::new();
    let valid = files.create_file("foo: valid");
    let invalid = files.create_file("foo: invalid");
    let unavailable = files.create_file("# $schema: sf-<info>missing.json\nfoo: bar");

    let mut tester = tester_of(
        lint_command()
            .with_schema_validator(StubValidator { supported: true })
            .with_base_dir(files.dir()),
    )?;

    let ret = tester.execute(
        input(vec![
            ("filename", list(&[&valid, &invalid])),
            ("--schema", Value::string("sf-<info>schema.json")),
        ]),
        verbose(),
    )?;
    let display = unwrapped(&tester.get_display(false)?);

    assert_eq!(1, ret);
    let label = "(validated against sf-<info>schema.json)";
    assert_eq!(2, display.matches(label).count(), "{display}");
    assert!(display.contains(&format!("ERROR  in {invalid} {label}")));

    let ret = tester.execute(input(vec![("filename", list(&[&unavailable]))]), verbose())?;
    let display = unwrapped(&tester.get_display(false)?);

    assert_eq!(0, ret);
    assert!(display.contains("(schema sf-<info>missing.json not available)"));
    Ok(())
}

#[test]
fn testLintReportsSchemaViolationLineWithGithubFormat() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let (ret, display) = lint_content(
        "name: Symfony\nversion: not-an-integer",
        &[
            ("--schema", Value::string(schema)),
            ("--format", Value::string("github")),
        ],
    )?;

    assert_eq!(1, ret);
    assert!(display.contains("line=2"));
    Ok(())
}

#[test]
fn testLintValidatesAgainstSchemaHeaderByDefault() -> R {
    let (ret, _) = lint_with_header("# $schema: ", "version: not-an-integer", &[])?;

    assert_eq!(1, ret, "validates without --check-schema");
    Ok(())
}

#[test]
fn testLintReportsSchemaConformanceByDefault() -> R {
    let (ret, display) = lint_with_header("# $schema: ", "version: 8", &[])?;

    assert_eq!(0, ret);
    assert!(display.contains("All 1 YAML files contain valid syntax and conform to the schema."));
    Ok(())
}

#[test]
fn testLintDoesNotValidateSchemaWithNoCheckSchemaOption() -> R {
    let (ret, display) = lint_with_header(
        "# $schema: ",
        "version: not-an-integer",
        &[("--no-check-schema", Value::Bool(true))],
    )?;

    assert_eq!(0, ret, "only checks syntax with --no-check-schema");
    assert!(display.contains(VALID));
    Ok(())
}

#[test]
fn testLintThrowsWhenSchemaAndNoCheckSchemaAreCombined() {
    let files = Files::new();
    let error = lint_content(
        "foo: bar",
        &[
            ("--schema", Value::string(files.create_schema_file())),
            ("--no-check-schema", Value::Bool(true)),
        ],
    )
    .expect_err("InvalidArgumentException");

    assert!(matches!(error, ConsoleError::InvalidArgument(_)));
    assert_eq!(
        "The \"--schema\" option cannot be used with \"--no-check-schema\".",
        error.message()
    );
}

#[test]
fn testCheckSchemaDefaultsToWhetherTheValidatorIsSupported() -> R {
    for supported in [true, false] {
        let command = Command::with_handler(
            lint_command().with_schema_validator(StubValidator { supported }),
            None,
        )?;
        let option = command.get_definition().get_option("check-schema")?;
        assert_eq!(&Value::Bool(supported), option.get_default());
    }
    Ok(())
}

#[test]
fn testHelpDescribesTheSchemaValidationAsConfigured() -> R {
    let help = |supported| -> Result<String, ConsoleError> {
        let command = Command::with_handler(
            lint_command().with_schema_validator(StubValidator { supported }),
            None,
        )?;
        Ok(command.get_help().to_owned())
    };

    let text = help(true)?;
    assert!(text.contains("The content of each file is also validated against its JSON Schema"));
    assert!(!text.contains("opis/json-schema"));

    let text = help(false)?;
    assert!(
        text.contains(
            "Install the \"opis/json-schema\" package to also validate the content of each"
        )
    );
    assert!(!text.contains("The content of each file is also validated"));
    Ok(())
}

/// The error of the command, with a validator that is not supported.
fn error_without_validator(options: &[(&str, Value)]) -> ConsoleError {
    let files = Files::new();
    tester_of(lint_command().with_schema_validator(StubValidator { supported: false }))
        .and_then(|mut tester| {
            lint(
                &mut tester,
                &files.create_file("foo: bar"),
                options,
                undecorated(),
            )
        })
        .expect_err("LogicException")
}

#[test]
fn testLintThrowsWhenAnOptionRequiresAValidatorThatIsNotSupported() {
    for option in [
        ("--check-schema", Value::Bool(true)),
        ("--schema", Value::string("schema.json")),
    ] {
        let error = error_without_validator(&[option]);
        assert!(matches!(error, ConsoleError::Logic(_)));
        assert!(error.message().contains("opis/json-schema"));
    }
}

#[test]
fn testLintThrowsWhenSchemaOptionUsedWithoutLibrary() {
    let error = error_without_validator(&[("--schema", Value::string("schema.json"))]);
    assert!(matches!(error, ConsoleError::Logic(_)));
    assert!(error.message().contains("opis/json-schema"));
}

#[test]
fn testLintResolvesRelativeSchemaHeaderAgainstTheFile() -> R {
    let files = Files::new();
    files.create_named_file("schema.json", &schema());
    let filename = files.create_package_file(
        "# yaml-language-server: $schema=../schema.json\nversion: not-an-integer",
    );

    let ret = lint(&mut create_command_tester()?, &filename, &[], undecorated())?;

    assert_eq!(
        1, ret,
        "resolves a schema against the directory of the file"
    );
    Ok(())
}

#[test]
fn testLintSkipsMissingSchemaByDefault() -> R {
    let files = Files::new();
    let filename = files.create_package_file(
        "# yaml-language-server: $schema=../schema.json\nversion: not-an-integer",
    );

    let mut tester = create_command_tester()?;
    let ret = lint(&mut tester, &filename, &[], verbose())?;

    let display = tester.get_display(false)?;
    assert_eq!(0, ret, "skips a schema that does not exist");
    assert!(display.contains(VALID));
    assert!(compact(&display).contains("/packages/../schema.jsonnotavailable)"));
    Ok(())
}

#[test]
fn testLintReportsMissingSchemaWithOption() -> R {
    let files = Files::new();
    let filename =
        files.create_package_file("# yaml-language-server: $schema=../schema.json\nversion: 8");

    let mut tester = create_command_tester()?;
    let ret = lint(
        &mut tester,
        &filename,
        &[("--check-schema", Value::Null)],
        undecorated(),
    )?;

    assert_eq!(1, ret, "reports a schema that does not exist");
    assert!(tester.get_display(false)?.contains("../schema.json"));
    Ok(())
}

#[test]
fn testLintDoesNotValidateEmptyDocumentAgainstSchema() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let (ret, _) = lint_content("# version: 8\n", &[("--schema", Value::string(schema))])?;

    assert_eq!(0, ret, "does not validate a document without content");
    Ok(())
}

#[test]
fn testLintSkipsRemoteSchemaByDefault() -> R {
    let (ret, _) = lint_content(
        "# yaml-language-server: $schema=https://example.com/schema.json\nversion: 8",
        &[],
    )?;

    assert_eq!(0, ret, "skips a remote schema without --check-schema");
    Ok(())
}

#[test]
fn testLintSkipsSchemaWithAnUnknownSchemeByDefault() -> R {
    let files = Files::new();
    let filename = files.create_file("version: 8");

    // A location that another resolver returns is not resolved against a directory.
    let resolver = StubResolver("foo://bar.json".to_owned());
    let mut tester = tester_of(lint_command().with_schema_resolver(resolver))?;
    let ret = lint(&mut tester, &filename, &[], verbose())?;

    assert_eq!(0, ret);
    assert!(compact(&tester.get_display(false)?).contains("foo://bar.jsonnotavailable)"));
    Ok(())
}

#[test]
fn testLintValidatesAgainstFileUriSchemaHeaderByDefault() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let (ret, _) = lint_content(
        &format!(
            "# $schema: file:///{}\nversion: not-an-integer",
            schema.trim_start_matches('/')
        ),
        &[],
    )?;

    assert_eq!(1, ret);
    Ok(())
}

fn schema_with_definition() -> String {
    json!({
        "type": "string",
        "definitions": {
            "config": {
                "type": "object",
                "properties": {"version": {"type": "integer"}},
            },
        },
    })
    .to_string()
}

const VERSION_VIOLATION: &str = "version: The data (string) must match the type: integer";

#[test]
fn testLintValidatesAgainstTheFragmentOfAFileUriSchemaHeaderByDefault() -> R {
    let files = Files::new();
    let schema = files.create_file(&schema_with_definition());
    let (ret, display) = lint_content(
        &format!(
            "# $schema: file:///{}#/definitions/config\nversion: not-an-integer",
            schema.trim_start_matches('/')
        ),
        &[],
    )?;

    assert_eq!(1, ret);
    assert!(display.contains(VERSION_VIOLATION), "{display}");
    Ok(())
}

#[test]
fn testLintValidatesAgainstTheFragmentOfARelativeSchemaHeaderByDefault() -> R {
    let files = Files::new();
    let schema = files.create_file(&schema_with_definition());
    let filename = files.create_file(&format!(
        "# $schema: {}#/definitions/config\nversion: not-an-integer",
        basename(&schema)
    ));

    let mut tester = create_command_tester()?;
    let ret = lint(&mut tester, &filename, &[], undecorated())?;

    assert_eq!(1, ret);
    let display = tester.get_display(false)?;
    assert!(display.contains(VERSION_VIOLATION), "{display}");
    Ok(())
}

#[test]
fn testLintDecodesFileUriSchemaHeaderByDefault() -> R {
    let files = Files::new();
    let schema = files.create_named_file("with space/schema.json", &schema());
    let (ret, _) = lint_content(
        &format!(
            "# $schema: file:///{}\nversion: not-an-integer",
            schema.trim_start_matches('/').replace(' ', "%20")
        ),
        &[],
    )?;

    assert_eq!(1, ret);
    Ok(())
}

#[test]
fn testLintSkipsSchemaWithANullByteByDefault() -> R {
    for schema in ["a\0b.json", "file:///a%00b.json"] {
        let (ret, _) = lint_content(&format!("# $schema: {schema}\nversion: 8"), &[])?;
        assert_eq!(0, ret, "{schema:?}");
    }
    Ok(())
}

#[test]
fn testLintSkipsFileUriSchemaOnAnotherHostByDefault() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let (ret, _) = lint_content(
        &format!(
            "# $schema: file://example.com/{}\nversion: not-an-integer",
            schema.trim_start_matches('/')
        ),
        &[],
    )?;

    assert_eq!(0, ret);
    Ok(())
}

#[test]
fn testLintValidatesAgainstALocalPathWithASchemeSeparatorByDefault() -> R {
    if cfg!(windows) {
        eprintln!("skipped: A colon is not allowed in a file name on Windows.");
        return Ok(());
    }

    let files = Files::new();
    files.create_named_file("foo:/schema.json", &schema());
    let filename = files.create_file("version: not-an-integer");

    // As for editors, only "file:", "http://" and "https://" locations are URLs.
    let resolver = StubResolver(format!("{}/foo://schema.json", files.dir()));
    let mut tester = tester_of(lint_command().with_schema_resolver(resolver))?;
    let ret = lint(&mut tester, &filename, &[], undecorated())?;

    assert_eq!(1, ret);
    Ok(())
}

#[test]
fn testLintOnlyChecksSyntaxByDefaultWhenNoValidatorIsSupported() -> R {
    let files = Files::new();
    let schema = files.create_schema_file();
    let filename = files.create_file(&format!(
        "# $schema: {}\nversion: not-an-integer",
        basename(&schema)
    ));

    let mut tester =
        tester_of(lint_command().with_schema_validator(StubValidator { supported: false }))?;
    let ret = lint(&mut tester, &filename, &[], undecorated())?;

    assert_eq!(0, ret);
    assert!(tester.get_display(false)?.contains(VALID));
    Ok(())
}

#[test]
fn testLintWithoutSchemaOnlyChecksSyntax() -> R {
    let (ret, _) = lint_content("version: not-an-integer", &[])?;

    assert_eq!(0, ret, "only checks syntax when no schema is resolved");
    Ok(())
}

#[test]
fn testLintWithExclude() -> R {
    let files = Files::new();
    let mut tester = create_command_tester()?;
    let filename1 = files.create_file("foo: bar");
    let filename2 = files.create_file("bar: baz");

    let ret = tester.execute(
        input(vec![
            ("filename", list(&[&filename1, &filename2])),
            ("--exclude", list(&[&filename1])),
        ]),
        verbose(),
    )?;
    assert_eq!(0, ret, "lint:yaml exits with code 0 in case of success");
    assert!(
        tester
            .get_display(false)?
            .trim()
            .contains("All 1 YAML files contain valid syntax.")
    );
    Ok(())
}

#[test]
fn testLintFileNotReadable() -> R {
    let files = Files::new();
    let mut tester = create_command_tester()?;
    let filename = files.create_file("");
    std::fs::remove_file(&filename).expect("unlink");

    let error = tester
        .execute(
            input(vec![("filename", Value::string(filename))]),
            undecorated(),
        )
        .expect_err("RuntimeException");
    assert!(error.is_runtime());
    Ok(())
}

#[test]
fn testComplete() -> R {
    let tester = CommandCompletionTester::new(create_command()?);

    assert_eq!(
        vec!["txt", "json", "github", "gitlab"],
        tester.complete(&["--format", ""])?
    );
    Ok(())
}

#[test]
fn testCompletePaths() -> R {
    for (name, tokens) in [
        ("filename", vec![]),
        ("--exclude", vec!["--exclude"]),
        ("--schema", vec!["--schema"]),
    ] {
        let command = create_command()?;
        let mut command = command.lock();
        let current = 1 + tokens.len();
        let tokens = [vec!["lint:yaml"], tokens].concat();
        let mut input =
            CompletionInput::from_tokens(tokens.into_iter().map(str::to_owned).collect(), current);
        input.bind(command.get_definition().clone())?;
        let mut suggestions = CompletionSuggestions::default();
        command.complete(&input, &mut suggestions)?;

        assert_eq!(
            Some(PathSuggestion::Paths),
            suggestions.get_path_suggestion(),
            "{name}"
        );
        assert_eq!("paths", PathSuggestion::Paths.as_str());
    }
    Ok(())
}
