//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\YamlLintCommandTest.php.
//! Each test has its own `yml-lint-test` directory (the tests run at the
//! same time). The application mock of testLintFilesFromBundleDirectory
//! is a `FrameworkBundle` `Application` over a kernel mock whose
//! `locateResource('@AppBundle/Resources')` returns the directory.
//!
//! Upstream: symfony/framework-bundle Tests/Command/YamlLintCommandTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::command::yaml_lint_command::YamlLintCommand;
use php2rs_rustfony_framework_bundle::command::yaml_lint_schema_resolver::YamlLintSchemaResolver;
use rstest::{fixture, rstest};
use symfony_console::application::Application as BaseApplication;
use symfony_console::command::command::Command;
use symfony_console::output::output::VERBOSITY_VERBOSE;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_yaml::schema::FileHeaderSchemaResolver;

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

    /// `createSchema()`.
    fn create_schema(&mut self) -> String {
        self.create_file(VERSION_SCHEMA)
    }

    /// Writes `$projectDir/$relativePath`, where the files' directory is
    /// `$projectDir`, and returns its path.
    fn write(&self, relative_path: &str, content: &str) -> String {
        let filename = format!("{}/{relative_path}", self.dir);
        std::fs::create_dir_all(std::path::Path::new(&filename).parent().unwrap()).unwrap();
        std::fs::write(&filename, content).unwrap();
        filename
    }
}

/// The schema of a document whose `version` is an integer.
const VERSION_SCHEMA: &str = r#"{"type":"object","properties":{"version":{"type":"integer"}}}"#;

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
    tester_of(YamlLintCommand::command(None, None, None).unwrap())
}

/// `createFrameworkCommandTester($projectDir)`.
fn create_framework_command_tester(project_dir: &str) -> CommandTester {
    let resolver = YamlLintSchemaResolver::new(
        Some(&format!("{project_dir}/config")),
        Some(Arc::new(FileHeaderSchemaResolver)),
    );
    tester_of(YamlLintCommand::command(Some(Arc::new(resolver)), None, Some(project_dir)).unwrap())
}

/// The tester of the command in `new BaseApplication()`.
fn tester_of(command: Command) -> CommandTester {
    let mut application = BaseApplication::default();
    application.add_command(command).unwrap();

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
    let command: Command = YamlLintCommand::command(None, None, None).unwrap();
    let expected =
        "Or find all files in a bundle:\n\n  <info>%command.invocation% @AcmeDemoBundle</info>";

    assert!(command.get_help().contains(expected));
}

#[rstest]
fn testLintFilesFromBundleDirectory(files: Files) {
    let kernel = MockKernel::with_resource("@AppBundle/Resources", &files.dir);
    let mut application = kernel.application();
    application
        .add_command(YamlLintCommand::command(None, None, None).unwrap())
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

/// `['filename' => $file] + $options`.
fn arguments(file: impl Into<Value>, options: &PhpArray) -> PhpArray {
    let mut arguments = php_array!["filename" => file.into()];
    arguments.union(options);
    arguments
}

#[rstest]
fn testLintValidatesAgainstSchemaOption(mut files: Files) {
    let schema = files.create_schema();

    let mut tester = create_command_tester();
    let filename = files.create_file("version: not-an-integer");

    tester
        .execute(
            php_array!["filename" => filename, "--schema" => schema],
            options(None),
        )
        .unwrap();

    assert_eq!(
        1,
        tester.get_status_code().unwrap(),
        "lint:yaml validates against the schema given with --check-schema"
    );
}

#[rstest]
fn testLintValidatesAgainstSchemaHeader(mut files: Files) {
    let schema = files.create_schema();
    let schema = schema.rsplit('/').next().unwrap();

    let mut tester = create_command_tester();
    let filename = files.create_file(&format!("# $schema: {schema}\nversion: not-an-integer"));

    tester
        .execute(
            php_array!["filename" => filename, "--check-schema" => Value::Null],
            options(None),
        )
        .unwrap();

    assert_eq!(
        1,
        tester.get_status_code().unwrap(),
        "lint:yaml validates against the in-file schema header"
    );
}

// provideSchemaOptions()
#[rstest]
#[case::without_option(php_array![])]
#[case::with_check_schema(php_array!["--check-schema" => Value::Null])]
fn testLintValidatesPackageConfigAgainstDefaultConfigSchema(
    files: Files,
    #[case] schema_options: PhpArray,
) {
    files.write("config/schema.json", VERSION_SCHEMA);
    let file = files.write("config/packages/framework.yaml", "version: not-an-integer");

    let mut tester = create_framework_command_tester(&files.dir);

    tester
        .execute(arguments(file, &schema_options), options(None))
        .unwrap();

    assert_eq!(
        1,
        tester.get_status_code().unwrap(),
        "config/packages files are validated against config/schema.json by default"
    );
}

#[rstest]
fn testLintDoesNotValidatePackageConfigWithNoCheckSchemaOption(files: Files) {
    files.write("config/schema.json", VERSION_SCHEMA);
    let file = files.write("config/packages/framework.yaml", "version: not-an-integer");

    let mut tester = create_framework_command_tester(&files.dir);

    tester
        .execute(
            php_array!["filename" => file, "--no-check-schema" => true],
            options(None),
        )
        .unwrap();

    assert_eq!(
        0,
        tester.get_status_code().unwrap(),
        "lint:yaml only checks the syntax with --no-check-schema"
    );
}

// provideMissingGeneratedSchemaOptions()
#[rstest]
#[case::skipped_without_option(php_array![], 0)]
#[case::reported_with_check_schema(php_array!["--check-schema" => Value::Null], 1)]
fn testLintHandlesTheGeneratedSchemaDeclaredByAHeaderBeforeItExists(
    files: Files,
    #[case] schema_options: PhpArray,
    #[case] expected_status_code: i64,
) {
    let file = files.write(
        "config/packages/framework.yaml",
        "# yaml-language-server: $schema=../schema.json\nversion: 8",
    );

    let mut tester = create_framework_command_tester(&files.dir);

    tester
        .execute(arguments(file, &schema_options), options(None))
        .unwrap();

    assert_eq!(expected_status_code, tester.get_status_code().unwrap());
}

// provideComponentSchemaFiles()
#[rstest]
#[case::routes("config/routes/app.yaml", "routing.schema.json")]
#[case::services("config/services.yaml", "services.schema.json")]
#[case::serializer("config/serializer/app.yaml", "serialization.schema.json")]
#[case::validator("config/validator/app.yaml", "validation.schema.json")]
fn testLintValidatesWellKnownFilesAgainstComponentSchema(
    files: Files,
    #[case] relative_path: &str,
    #[case] schema_file: &str,
) {
    // A sequence is not an object, which every component schema requires at the root.
    let file = files.write(relative_path, "- invalid");

    let mut tester = create_framework_command_tester(&files.dir);

    tester
        .execute(
            php_array!["filename" => file, "--check-schema" => Value::Null],
            options(Some(VERBOSITY_VERBOSE)),
        )
        .unwrap();

    assert_eq!(
        1,
        tester.get_status_code().unwrap(),
        "{relative_path} is validated against the {schema_file} schema"
    );
    // Strip the wrap prefix and every whitespace so the wrapped absolute schema path stays searchable.
    let display: String = tester
        .get_display(false)
        .unwrap()
        .lines()
        .map(str::trim_start)
        .map(|line| line.strip_prefix("// ").unwrap_or(line))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect();
    assert!(display.contains(schema_file), "{display}");
}

#[rstest]
fn testLintDoesNotValidateWellKnownFilesWithNoneSchemaHeader(files: Files) {
    let file = files.write("config/routes/app.yaml", "# $schema: none\n- invalid");

    let mut tester = create_framework_command_tester(&files.dir);

    tester
        .execute(
            php_array!["filename" => file, "--check-schema" => Value::Null],
            options(None),
        )
        .unwrap();

    assert_eq!(
        0,
        tester.get_status_code().unwrap(),
        "A \"none\" header turns off the routing schema"
    );
}

// provideSchemaOptions()
#[rstest]
#[case::without_option(php_array![])]
#[case::with_check_schema(php_array!["--check-schema" => Value::Null])]
fn testLintDoesNotApplyGeneratedSchemaOutsideConfigPackages(
    mut files: Files,
    #[case] schema_options: PhpArray,
) {
    files.write("config/schema.json", r#"{"type":"object"}"#);
    // Files outside config/packages, which config/schema.json does not describe.
    let file = files.create_file("- invalid");
    let config_file = files.write("config/app.yaml", "- invalid");

    let mut tester = create_framework_command_tester(&files.dir);

    tester
        .execute(
            arguments(php_array![file, config_file], &schema_options),
            options(None),
        )
        .unwrap();

    assert_eq!(
        0,
        tester.get_status_code().unwrap(),
        "config/schema.json is not applied outside config/packages"
    );
}

#[rstest]
fn testLintDisplaysSchemaRelativeToProjectDir(mut files: Files) {
    let schema = files.write("config/schema.json", r#"{"type":"object"}"#);

    let mut tester = create_framework_command_tester(&files.dir);
    let filename = files.create_file("foo: bar");

    tester
        .execute(
            php_array!["filename" => filename, "--schema" => schema],
            options(Some(VERBOSITY_VERBOSE)),
        )
        .unwrap();

    // The comment style wraps at 80 columns and prefixes every line with "//",
    // so collapse line breaks and the prefix before asserting on the label.
    let display = tester
        .get_display(false)
        .unwrap()
        .lines()
        .map(str::trim)
        .map(|line| line.strip_prefix("// ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        display.contains("validated against config/schema.json"),
        "{display}"
    );
}
