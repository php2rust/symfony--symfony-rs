//! Port of Symfony\Component\Console\Tests\ArgumentResolver\ValueResolver\InputFileValueResolverTest.php.
//!
//! The anonymous commands' `__invoke()` parameters are declared
//! ([`Parameter`]). `__FILE__` is this port's own test file.
//!
//! Upstream: symfony/console Tests/ArgumentResolver/ValueResolver/InputFileValueResolverTest.php

#![expect(clippy::expect_used, reason = "a failed setup step is a test failure")]

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_console::argument_resolver::argument_resolver::{
    ArgumentResolver, ArgumentResolverInterface as _,
};
use php2rs_rustfony_console::argument_resolver::value_resolver::input_file_value_resolver::InputFileValueResolver;
use php2rs_rustfony_console::argument_resolver::value_resolver::value_resolver_interface::ValueResolverInterface;
use php2rs_rustfony_console::attribute::argument::Argument;
use php2rs_rustfony_console::attribute::option::Option as OptionAttribute;
use php2rs_rustfony_console::attribute::reflection::reflection_member::{
    FunctionSource, Parameter, ReflectionMember,
};
use php2rs_rustfony_console::command::command::Code;
use php2rs_rustfony_console::command::invokable_command::Function;
use php2rs_rustfony_console::exception::Result;
use php2rs_rustfony_console::input::file::input_file::{
    INPUT_FILE_CLASS, INVALID_FILE_EXCEPTION_CLASS, InputFile,
};
use php2rs_rustfony_console::input::input::Input;
use php2rs_rustfony_console::input::input_argument::{IS_ARRAY, InputArgument, OPTIONAL};
use php2rs_rustfony_console::input::input_definition::Item;
use php2rs_rustfony_console::input::input_option::{InputOption, VALUE_REQUIRED};
use php2rs_rustfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::input_file::TempDir;
use super::invokable_fixtures;
use super::resolver_support::{closure, input, invoke};

/// `$resolver->resolve($name, $input, new ReflectionMember($parameter))`.
fn resolve(
    name: &str,
    input: &Input,
    parameter: &Parameter,
    function: &FunctionSource,
) -> Result<Vec<Value>> {
    InputFileValueResolver.resolve(name, input, &ReflectionMember::new(parameter, function))
}

/// `new InputArgument('file')`.
fn file_argument(mode: Option<i64>) -> Item {
    InputArgument::simple("file", mode, "")
        .expect("argument")
        .into()
}

/// The contents of a resolved `InputFile`.
fn contents(value: &Value) -> Vec<u8> {
    InputFile::of(value)
        .expect("an InputFile")
        .get_contents()
        .expect("contents")
}

#[test]
fn testUnsupportedArgumentType() {
    let input = input(
        php_array!["file" => "/some/path"],
        vec![file_argument(None)],
    );
    let parameter = Parameter::new("file")
        .typed("string")
        .with(Argument::default());

    assert_eq!(
        Vec::<Value>::new(),
        resolve("file", &input, &parameter, &invoke()).expect("resolve")
    );
}

#[test]
fn testRequiresExplicitAttribute() {
    let input = input(
        php_array!["file" => "/some/path"],
        vec![file_argument(None)],
    );
    let parameter = Parameter::new("file").typed(INPUT_FILE_CLASS);

    assert_eq!(
        Vec::<Value>::new(),
        resolve("file", &input, &parameter, &closure()).expect("resolve")
    );
}

#[test]
fn testResolvesInputFileFromPath() {
    let dir = TempDir::new();
    let path = dir.put("test.txt", b"test content");

    let input = input(php_array!["file" => path], vec![file_argument(None)]);
    let parameter = Parameter::new("file")
        .typed(INPUT_FILE_CLASS)
        .with(Argument::default());

    let results = resolve("file", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(1, results.len());
    assert_eq!(b"test content".to_vec(), contents(&results[0]));
}

#[test]
fn testNullableWithEmptyArgument() {
    let input = input(php_array!["file" => ""], vec![file_argument(None)]);
    let parameter = Parameter::new("file")
        .typed(&format!("?{INPUT_FILE_CLASS}"))
        .with(Argument::default());

    let results = resolve("file", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(vec![Value::Null], results);
}

#[test]
fn testNullableWithNullArgument() {
    let input = input(PhpArray::new(), vec![file_argument(Some(OPTIONAL))]);
    let parameter = Parameter::new("file")
        .typed(&format!("?{INPUT_FILE_CLASS}"))
        .with(Argument::default());

    let results = resolve("file", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(vec![Value::Null], results);
}

#[test]
fn testWithOption() {
    let dir = TempDir::new();
    let path = dir.put("test.txt", b"test content");

    let input = input(
        php_array!["--file" => path],
        vec![
            InputOption::simple("file", None, Some(VALUE_REQUIRED), "")
                .expect("option")
                .into(),
        ],
    );
    let parameter = Parameter::new("file")
        .typed(&format!("?{INPUT_FILE_CLASS}"))
        .optional(Value::Null)
        .with(OptionAttribute::default());

    let results = resolve("file", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(1, results.len());
    assert_eq!(b"test content".to_vec(), contents(&results[0]));
}

#[test]
fn testAlreadyResolvedInputFile() {
    let dir = TempDir::new();
    let path = dir.put("test.txt", b"test content");
    let input_file = InputFile::from_path(path.as_bytes())
        .expect("fromPath")
        .into_value();

    let input = input(
        php_array!["file" => input_file.clone()],
        vec![file_argument(None)],
    );
    let parameter = Parameter::new("file")
        .typed(INPUT_FILE_CLASS)
        .with(Argument::default());

    let results = resolve("file", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(1, results.len());
    let (Value::Object(expected), Value::Object(actual)) = (&input_file, &results[0]) else {
        panic!("two objects");
    };
    assert!(std::sync::Arc::ptr_eq(expected, actual));
}

#[test]
fn testInvalidFileThrowsException() {
    let input = input(
        php_array!["file" => "/non/existent/file.txt"],
        vec![file_argument(None)],
    );
    let parameter = Parameter::new("file")
        .typed(INPUT_FILE_CLASS)
        .with(Argument::default());

    let error = resolve("file", &input, &parameter, &invoke()).expect_err("an exception");

    assert_eq!(INVALID_FILE_EXCEPTION_CLASS, error.class());
    assert!(error.message().contains("does not exist"));
}

#[test]
fn testArgumentResolverResolvesInputFile() {
    let dir = TempDir::new();
    let path = dir.put("test.txt", b"test content");

    let input = input(php_array!["file" => path], vec![file_argument(None)]);
    let command = Function::method(
        "class@anonymous",
        "__invoke",
        vec![
            Parameter::new("file")
                .typed(INPUT_FILE_CLASS)
                .with(Argument::default()),
        ],
        |invocation| {
            Ok(Value::String(
                InputFile::of(&invocation.value(0))
                    .expect("an InputFile")
                    .get_contents()?
                    .into(),
            ))
        },
    );

    let resolver =
        ArgumentResolver::with_resolvers(ArgumentResolver::get_default_argument_value_resolvers());
    let arguments = resolver.get_arguments(&input, &command).expect("arguments");

    assert_eq!(1, arguments.len());
    assert_eq!(b"test content".to_vec(), contents(&arguments[0]));
}

#[test]
fn testResolvesInputFileInNonInteractiveMode() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/input_file_value_resolver.rs"
    );
    let mut tester = CommandTester::from_code(Code::from(invokable_fixtures::input_file_command()))
        .expect("CommandTester");
    let status = tester.execute(
        php_array!["file" => file],
        ExecuteOptions {
            interactive: Some(false),
            ..ExecuteOptions::default()
        },
    );

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
    let display = tester.get_display(false).expect("display");
    assert!(
        display.contains("Filename: input_file_value_resolver.rs"),
        "{display}"
    );
    assert!(display.contains("Valid: yes"), "{display}");
}

/// Upstream runs in the directory of a file `0`; the tests here share one
/// working directory, so the name must be looked for, and not be found.
#[test]
fn testResolvesFileNamedZero() {
    let input = input(
        php_array!["file" => "0", "--other" => "0"],
        vec![
            file_argument(None),
            InputOption::simple("other", None, Some(VALUE_REQUIRED), "")
                .expect("option")
                .into(),
        ],
    );
    let class = format!("?{INPUT_FILE_CLASS}");
    let file = Parameter::new("file")
        .typed(&class)
        .with(Argument::default());
    let other = Parameter::new("other")
        .typed(&class)
        .optional(Value::Null)
        .with(OptionAttribute::default());

    for (name, parameter) in [("file", file), ("other", other)] {
        let error = resolve(name, &input, &parameter, &invoke()).expect_err("no file \"0\"");
        assert_eq!(INVALID_FILE_EXCEPTION_CLASS, error.class());
        assert!(error.message().contains("\"0\""), "{}", error.message());
    }
}

/// `new InputArgument('files', InputArgument::IS_ARRAY)` with the paths of
/// two new files.
fn two_files(dir: &TempDir) -> (Input, [String; 2]) {
    let paths = [dir.put("a.txt", b"a"), dir.put("b.txt", b"b")];
    let input = input(
        php_array!["files" => PhpArray::list(paths.iter().map(|p| Value::from(p.as_str())))],
        vec![
            InputArgument::simple("files", Some(IS_ARRAY), "")
                .expect("argument")
                .into(),
        ],
    );
    (input, paths)
}

fn pathnames<'a>(files: impl IntoIterator<Item = &'a Value>) -> Vec<String> {
    files
        .into_iter()
        .map(|file| {
            let file = InputFile::of(file).expect("an InputFile");
            String::from_utf8_lossy(file.get_pathname()).into_owned()
        })
        .collect()
}

#[test]
fn testResolvesVariadicInputFilesFromPaths() {
    let dir = TempDir::new();
    let (input, paths) = two_files(&dir);
    let parameter = Parameter::new("files")
        .typed(INPUT_FILE_CLASS)
        .variadic()
        .with(Argument::default());

    let results = resolve("files", &input, &parameter, &invoke()).expect("resolve");

    assert_eq!(2, results.len());
    assert_eq!(paths.to_vec(), pathnames(&results));
}

#[test]
fn testResolvesArrayOfInputFilesNarrowedByPhpDoc() {
    let dir = TempDir::new();
    let (input, paths) = two_files(&dir);
    let parameter = Parameter::new("files")
        .typed("array")
        .documented("/**\n * @param InputFile[] $files\n */")
        .in_file(&invokable_fixtures::input_file_context())
        .with(Argument::default());

    // A non-variadic array argument receives the whole list as a single value.
    let results = resolve("files", &input, &parameter, &invoke()).expect("resolve");

    let [Value::Array(files)] = results.as_slice() else {
        panic!("one list: {results:?}");
    };
    assert_eq!(paths.to_vec(), pathnames(files.values()));
}

#[test]
fn testDoesNotResolveAPlainArray() {
    let input = input(
        php_array!["tags" => php_array!["a", "b"]],
        vec![
            InputArgument::simple("tags", Some(IS_ARRAY), "")
                .expect("argument")
                .into(),
        ],
    );
    let parameter = Parameter::new("tags")
        .typed("array")
        .with(Argument::default());

    assert_eq!(
        Vec::<Value>::new(),
        resolve("tags", &input, &parameter, &invoke()).expect("resolve")
    );
}

const FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/input_file_value_resolver.rs"
);
const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/invokable_fixtures.rs");

/// The display of the command for these files, which is successful and
/// counts two files.
fn display_of(command: Function, files: [&str; 2]) -> String {
    let mut tester = CommandTester::from_code(Code::from(command)).expect("CommandTester");
    let status = tester.execute(
        php_array!["files" => PhpArray::list(files.map(Value::from))],
        ExecuteOptions {
            interactive: Some(false),
            ..ExecuteOptions::default()
        },
    );

    // assertCommandIsSuccessful()
    assert_eq!(0, status.expect("status"));
    let display = tester.get_display(false).expect("display");
    assert!(display.contains("Count: 2"), "{display}");
    assert!(
        display.contains("Filename: input_file_value_resolver.rs"),
        "{display}"
    );
    display
}

#[test]
fn testResolvesVariadicInputFilesInNonInteractiveMode() {
    let display = display_of(
        invokable_fixtures::input_files_variadic_command(),
        [FILE, FIXTURES],
    );
    assert!(
        display.contains("Filename: invokable_fixtures.rs"),
        "{display}"
    );
}

#[test]
fn testResolvesArrayOfInputFilesInNonInteractiveMode() {
    display_of(
        invokable_fixtures::input_files_array_command(),
        [FILE, FILE],
    );
}

#[test]
fn testResolvesDtoInputFilesInNonInteractiveMode() {
    display_of(invokable_fixtures::input_files_dto_command(), [FILE, FILE]);
}
