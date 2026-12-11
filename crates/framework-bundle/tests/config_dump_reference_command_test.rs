//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ConfigDumpReferenceCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `ConfigDump`
//! test case (`functional_app`, bundles in `functional_config_bundles`).
//! Each `#[TestWith]` case runs in its own var directory. The runs that
//! render no title, table or block are also compared with PHP's
//! (`data/functional/ConfigDump.json`; the recorder's PHP has no intl,
//! which those need), and so are the completions.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ConfigDumpReferenceCommandTest.php

use php_value::{PhpArray, php_array};
use symfony_console::application::SharedCommand;
use symfony_console::input::input::Input;
use symfony_console::output::null_output::NullOutput;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_framework_bundle::command::config_dump_reference_command::ConfigDumpReferenceCommand;
use symfony_framework_bundle::console::Application;
use symfony_framework_bundle::test::{KernelTestCaseHooks as _, TestKernel};

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConfigDumpReferenceCommandTest";

/// `createApplication($debug)`: the application of a new kernel, after a
/// first `doRun()`.
fn create_application(case: &Case, debug: bool) -> (TestKernel, Application) {
    let kernel = case
        .hooks()
        .create_kernel(
            case,
            &php_array![
                "debug" => debug,
                "test_case" => "ConfigDump",
                "root_config" => "config.yml",
            ],
        )
        .expect("createKernel");
    let mut application = Application::new(kernel.clone()).expect("new Application");
    let mut input = Input::array(PhpArray::new(), None).expect("ArrayInput");
    application
        .do_run(&mut input, &mut NullOutput::new())
        .expect("doRun");

    (kernel, application)
}

/// `createCommandTester($debug)`.
fn create_command_tester(case: &Case, debug: bool) -> CommandTester {
    let (_, mut application) = create_application(case, debug);
    let command = application
        .find("config:dump-reference")
        .expect("config:dump-reference");

    CommandTester::new(command)
}

/// The test `name` with `debug` (`#[TestWith([true])]`,
/// `#[TestWith([false])]`).
fn test(name: &str, body: impl Fn(&Case, bool)) {
    for debug in [true, false] {
        with_test_case(CLASS, &format!("{name}-{debug}"), |case| {
            body(case, debug);
        });
    }
}

fn execute(tester: &mut CommandTester, input: PhpArray) -> i64 {
    tester
        .execute(input, ExecuteOptions::default())
        .expect("execute")
}

fn display(tester: &mut CommandTester) -> String {
    tester.get_display(false).expect("display")
}

#[test]
fn testShowList() {
    test("testShowList", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, PhpArray::new());
        let display = display(&mut tester);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(
            display
                .contains("Available registered bundles with their extension alias if available"),
            "{display}"
        );
        assert!(
            display.contains("  DefaultConfigTestBundle            default_config_test"),
            "{display}"
        );
        assert!(
            display.contains("  ExtensionWithoutConfigTestBundle   extension_without_config_test"),
            "{display}"
        );
        assert!(
            display.contains("  FrameworkBundle                    framework"),
            "{display}"
        );
        assert!(
            display.contains("  TestBundle                         test"),
            "{display}"
        );
        assert!(
            display.contains("Available registered non-bundle extension aliases"),
            "{display}"
        );
        assert!(display.contains("  foo"), "{display}");
        assert!(display.contains("  test_dump"), "{display}");
    });
}

#[test]
fn testDumpKernelExtension() {
    test("testDumpKernelExtension", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "foo"]);
        let display = display(&mut tester);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("foo:"), "{display}");
        assert!(display.contains("    bar"), "{display}");
    });
}

#[test]
fn testDumpBundleName() {
    test("testDumpBundleName", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "TestBundle"]);
        let display = display(&mut tester);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("test:"), "{display}");
        assert!(display.contains("    custom:"), "{display}");
    });
}

#[test]
fn testDumpExtensionConfigWithoutBundle() {
    test("testDumpExtensionConfigWithoutBundle", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "test_dump"]);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display(&mut tester).contains("enabled:              true"));
    });
}

#[test]
fn testDumpAtPath() {
    test("testDumpAtPath", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(&mut tester, php_array!["name" => "test", "path" => "array"]);

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert_eq!(
            concat!(
                "# Default configuration for extension with alias: \"test\" at path \"array\"\n",
                "array:\n",
                "    child1:               ~\n",
                "    child2:               ~\n",
                "\n",
            ),
            tester.get_display(true).expect("display")
        );
    });
}

#[test]
fn testDumpAtPathXml() {
    test("testDumpAtPathXml", |case, debug| {
        let mut tester = create_command_tester(case, debug);
        let ret = execute(
            &mut tester,
            php_array!["name" => "test", "path" => "array", "--format" => "xml"],
        );

        assert_eq!(1, ret);
        assert!(
            display(&mut tester)
                .contains("[ERROR] The \"path\" option is only available for the \"yaml\" format.")
        );
    });
}

#[test]
fn testDumpFrameworkBundle() {
    for format in ["yaml", "xml"] {
        with_test_case(
            CLASS,
            &format!("testDumpFrameworkBundle-{format}"),
            |case| {
                let mut tester = create_command_tester(case, true);
                let ret = execute(
                    &mut tester,
                    php_array!["name" => "framework", "--format" => format],
                );

                assert_eq!(0, ret, "Returns 0 in case of success");
                assert!(display(&mut tester).contains("%env(default::SYMFONY_TRUSTED_PROXIES)%"));
            },
        );
    }
}

/// `provideCompletionSuggestions()`.
fn completion_suggestions() -> Vec<(&'static str, bool, Vec<&'static str>, Vec<&'static str>)> {
    let name = vec![
        "foo",
        "default_config_test",
        "extension_without_config_test",
        "services",
        "console",
        "framework",
        "test",
        "test_dump",
        "DefaultConfigTestBundle",
        "ExtensionWithoutConfigTestBundle",
        "ServicesBundle",
        "ConsoleBundle",
        "FrameworkBundle",
        "ServicesInBuildTestBundle",
        "TestBundle",
    ];
    let option_format = vec!["yaml", "xml"];
    vec![
        ("name, no debug", false, vec![""], name.clone()),
        ("name, debug", true, vec![""], name),
        (
            "option --format, no debug",
            false,
            vec!["--format", ""],
            option_format.clone(),
        ),
        (
            "option --format, debug",
            true,
            vec!["--format", ""],
            option_format,
        ),
    ]
}

#[test]
fn testComplete() {
    for (name, debug, input, expected_suggestions) in completion_suggestions() {
        with_test_case(CLASS, &format!("testComplete-{name}"), |case| {
            let (_, mut application) = create_application(case, debug);

            application
                .add_command(SharedCommand::new(
                    ConfigDumpReferenceCommand::command().expect("new ConfigDumpReferenceCommand"),
                ))
                .expect("addCommand");
            let tester = CommandCompletionTester::new(
                application
                    .get("config:dump-reference")
                    .expect("config:dump-reference"),
            );
            let suggestions = tester.complete(&input).expect("complete");
            assert_eq!(expected_suggestions, suggestions, "{name}");
        });
    }
}

/// The recorder's runs, in its order.
fn recorded_runs() -> Vec<PhpArray> {
    vec![
        php_array!["name" => "foo"],
        php_array!["name" => "TestBundle"],
        php_array!["name" => "test_dump"],
        php_array!["name" => "test", "path" => "array"],
        php_array!["name" => "framework", "--format" => "yaml"],
        php_array!["name" => "framework", "--format" => "xml"],
        php_array!["name" => "DefaultConfigTestBundle", "--format" => "xml"],
        php_array!["name" => "test", "--format" => "json"],
        php_array!["name" => "test", "path" => "unknown"],
        php_array!["name" => "ExtensionWithoutConfigTestBundle"],
    ]
}

/// Each run gives PHP's status code and display, or PHP's exception,
/// with and without debug.
#[test]
fn the_runs_are_php_s() {
    for (key, debug) in [("config.yml", false), ("config.yml debug", true)] {
        let recorded = &data("ConfigDump").expect("recorded")["kernels"][key];
        let runs = recorded["commands"]["reference"]
            .as_array()
            .expect("runs")
            .clone();
        with_test_case(CLASS, &format!("recorded-{debug}"), |case| {
            assert_eq!(runs.len(), recorded_runs().len());
            for (input, expected) in recorded_runs().into_iter().zip(runs) {
                let mut tester = create_command_tester(case, debug);
                let actual = match tester.execute(
                    input,
                    ExecuteOptions {
                        decorated: Some(false),
                        ..ExecuteOptions::default()
                    },
                ) {
                    Ok(status) => serde_json::json!({
                        "status": status,
                        "display": display(&mut tester),
                    }),
                    Err(e) => serde_json::json!({"exception": [e.class(), e.message()]}),
                };
                assert_eq!(expected, actual, "{key}");
            }
        });
    }
}

/// The completions are PHP's.
#[test]
fn the_completions_are_php_s() {
    for (key, debug) in [("config.yml", false), ("config.yml debug", true)] {
        let recorded = &data("ConfigDump").expect("recorded")["kernels"][key];
        let expected = recorded["completions"]["config:dump-reference"].clone();
        with_test_case(CLASS, &format!("recorded-completions-{debug}"), |case| {
            let (_, mut application) = create_application(case, debug);
            let tester = CommandCompletionTester::new(
                application.get("config:dump-reference").expect("command"),
            );
            let actual: Vec<Vec<String>> = [vec![""], vec!["--format", ""]]
                .iter()
                .map(|input| tester.complete(input).expect("complete"))
                .collect();
            assert_eq!(expected, serde_json::json!(actual), "{key}");
        });
    }
}
