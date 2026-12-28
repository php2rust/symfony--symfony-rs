//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ContainerDebugCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ContainerDebug` test case (`functional_app`). The runs that render no
//! title, table or block are also compared with PHP's
//! (`data/functional/ContainerDebug.json`; the recorder's PHP has no
//! intl, which those need), and so are the completions.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ContainerDebugCommandTest.php

use std::path::Path;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::TestKernel;
use rstest::rstest;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_dependency_injection::InvalidBehavior;
use symfony_var_dumper::test::var_dumper_test_trait::string_matches_format;

use super::functional_app::{Case, data, with_test_case};
use super::functional_client::{SymfonyCli, without_comment_marks};

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ContainerDebugCommandTest";

/// `BackslashClass::class`.
const BACKSLASH_CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\BackslashClass";

/// `ContainerExcluded::class`.
const CONTAINER_EXCLUDED: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\ContainerExcluded";

/// `static::bootKernel(['test_case' => 'ContainerDebug', 'root_config'
/// => $root_config, 'debug' => $debug])`.
fn boot_kernel(case: &Case, root_config: &str, debug: Option<bool>) -> TestKernel {
    let mut options = php_array!["test_case" => "ContainerDebug", "root_config" => root_config];
    if let Some(debug) = debug {
        options.insert("debug", Value::Bool(debug));
    }
    case.boot_kernel(&options).expect("bootKernel")
}

/// `new Application(static::$kernel)`, `setAutoExit(false)`, in an
/// `ApplicationTester`.
fn application_tester(kernel: &TestKernel) -> ApplicationTester {
    let mut application = Application::new(kernel.clone()).expect("new Application");
    application.set_auto_exit(false);
    ApplicationTester::new(application.into_base())
}

/// `$tester->run($input, $options)`.
fn run(tester: &mut ApplicationTester, input: PhpArray, decorated: Option<bool>) -> i64 {
    tester
        .run(
            input,
            RunOptions {
                decorated,
                ..RunOptions::default()
            },
        )
        .expect("run")
}

fn display(tester: &ApplicationTester) -> String {
    tester.get_display(false).expect("display")
}

/// A container parameter, as a string.
fn parameter(kernel: &TestKernel, name: &str) -> String {
    kernel
        .get_container()
        .and_then(|container| container.get_parameter(name))
        .expect("parameter")
        .to_php_string()
        .expect("a string")
        .to_string_lossy()
        .into_owned()
}

/// `@unlink($file)`.
fn unlink(file: &str) {
    let _ = std::fs::remove_file(file);
}

/// `preg_replace('/\s+/', ' ', $text)`.
fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn testDumpContainerIfNotExists() {
    with_test_case(CLASS, "testDumpContainerIfNotExists", |case| {
        let kernel = boot_kernel(case, "config.yml", Some(true));
        let mut tester = application_tester(&kernel);

        let dump = parameter(&kernel, "debug.container.dump");
        unlink(&dump);

        run(
            &mut tester,
            php_array!["command" => "debug:container"],
            None,
        );

        assert!(Path::new(&dump).exists(), "{dump}");
    });
}

#[test]
fn testNoDebug() {
    with_test_case(CLASS, "testNoDebug", |case| {
        let _cli = SymfonyCli::start();
        let kernel = boot_kernel(case, "config.yml", Some(false));
        let mut tester = application_tester(&kernel);

        run(
            &mut tester,
            php_array!["command" => "debug:container"],
            None,
        );

        let display = tester.get_display(true).expect("display");
        assert!(display.contains("public"), "{display}");
        let text = without_comment_marks(&display);
        assert!(
            text.contains("symfony console debug:container log"),
            "{text}"
        );
    });
}

#[test]
fn testNoDumpedXML() {
    with_test_case(CLASS, "testNoDumpedXML", |case| {
        let kernel = boot_kernel(case, "no_dump.yml", Some(true));
        let mut tester = application_tester(&kernel);

        run(
            &mut tester,
            php_array!["command" => "debug:container"],
            None,
        );

        assert!(display(&tester).contains("public"));
    });
}

#[test]
fn testDecorationStack() {
    with_test_case(CLASS, "testDecorationStack", |case| {
        let kernel = boot_kernel(case, "config.yml", None);
        let mut tester = application_tester(&kernel);

        // Decoration stack should be displayed by default
        run(
            &mut tester,
            php_array!["command" => "debug:container", "name" => "original_service"],
            None,
        );
        let display = display(&tester);
        assert!(display.contains("Decoration Stack"), "{display}");

        // Check for specific stack items
        assert!(
            display.contains("Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\BackslashClass")
        );
        assert!(display.contains("Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\WarmedClass"));
        assert!(
            display.contains("Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\DeclaredClass")
        );

        // Ensure the service IDs are present in the stack
        assert!(display.contains("original_service"));
        assert!(display.contains("decorator_1"));
        assert!(display.contains("decorator_2"));
    });
}

/// `runDecorationStackWithFormat($format)`.
fn run_decoration_stack_with_format(case: &Case, format: &str) -> String {
    let kernel = boot_kernel(case, "config.yml", None);
    let mut tester = application_tester(&kernel);
    run(
        &mut tester,
        php_array!["command" => "debug:container", "name" => "original_service", "--format" => format],
        None,
    );

    display(&tester)
}

#[test]
fn testDecorationStackTxtFormat() {
    with_test_case(CLASS, "testDecorationStackTxtFormat", |case| {
        let output = run_decoration_stack_with_format(case, "txt");

        assert!(
            output.contains("Decoration Stack"),
            "Failed asserting decoration stack in txt format"
        );
        assert!(
            output.contains("original_service"),
            "Failed asserting service name in txt format"
        );
    });
}

#[test]
fn testDecorationStackJsonFormat() {
    with_test_case(CLASS, "testDecorationStackJsonFormat", |case| {
        let output = run_decoration_stack_with_format(case, "json");

        let data: serde_json::Value = serde_json::from_str(&output)
            .unwrap_or_else(|_| panic!("Failed asserting output is valid JSON: {output}"));
        assert!(
            data.is_array() || data.is_object(),
            "Failed asserting output is valid JSON: {output}"
        );

        let entry = if data.get(1).is_some() {
            &data[1]
        } else {
            &data
        };
        let stack = entry
            .get("decoration_stack")
            .expect("Failed checking for decoration_stack key in JSON output");
        let stack = stack.as_array().expect("decoration_stack is an array");
        assert!(stack.len() > 1);
    });
}

#[test]
fn testDecorationStackXmlFormat() {
    with_test_case(CLASS, "testDecorationStackXmlFormat", |case| {
        let output = run_decoration_stack_with_format(case, "xml");

        assert!(
            output.contains("<decoration-stack>"),
            "Failed asserting XML tag in output"
        );
        assert!(output.contains("id=\"original_service\""));
    });
}

#[test]
fn testDecorationStackMdFormat() {
    with_test_case(CLASS, "testDecorationStackMdFormat", |case| {
        let output = run_decoration_stack_with_format(case, "md");

        assert!(
            output.contains("Decoration Stack"),
            "Failed asserting decoration stack in md format"
        );
        assert!(
            output.contains("original_service"),
            "Failed asserting service name in md format"
        );
    });
}

#[test]
fn testNoDecorationStackForNonDecoratedService() {
    with_test_case(
        CLASS,
        "testNoDecorationStackForNonDecoratedService",
        |case| {
            let kernel = boot_kernel(case, "config.yml", None);
            let mut tester = application_tester(&kernel);
            // Use a service that is not decorated
            run(
                &mut tester,
                php_array!["command" => "debug:container", "name" => "console.command.container_debug"],
                None,
            );

            // Decoration stack section should NOT appear for non-decorated services
            assert!(!display(&tester).contains("Decoration Stack"));
        },
    );
}

#[test]
fn testPrivateAlias() {
    with_test_case(CLASS, "testPrivateAlias", |case| {
        let kernel = boot_kernel(case, "config.yml", None);
        let mut tester = application_tester(&kernel);

        run(
            &mut tester,
            php_array!["command" => "debug:container", "--show-hidden" => true],
            None,
        );
        assert!(!display(&tester).contains("public"));
        assert!(!display(&tester).contains("private_alias"));

        run(
            &mut tester,
            php_array!["command" => "debug:container"],
            None,
        );
        assert!(display(&tester).contains("public"));
        assert!(display(&tester).contains("private_alias"));

        run(
            &mut tester,
            php_array!["command" => "debug:container", "name" => "private_alias"],
            None,
        );
        assert!(
            display(&tester).contains("The \"private_alias\" service or alias has been removed"),
            "{}",
            display(&tester)
        );
    });
}

#[test]
fn testDeprecatedServiceAndAlias() {
    with_test_case(CLASS, "testDeprecatedServiceAndAlias", |case| {
        let kernel = boot_kernel(case, "config.yml", None);
        let mut tester = application_tester(&kernel);

        run(
            &mut tester,
            php_array!["command" => "debug:container", "name" => "deprecated", "--format" => "txt"],
            None,
        );
        assert!(collapse_whitespace(&display(&tester)).contains(
            "The \"deprecated\" service is deprecated since foo/bar 1.9 and will be removed in 2.0"
        ));

        run(
            &mut tester,
            php_array!["command" => "debug:container", "name" => "deprecated_alias", "--format" => "txt"],
            None,
        );
        assert!(collapse_whitespace(&display(&tester)).contains(
            "The \"deprecated_alias\" alias is deprecated since foo/bar 1.9 and will be removed in 2.0"
        ));
    });
}

#[test]
fn testExcludedService() {
    with_test_case(CLASS, "testExcludedService", |case| {
        let kernel = boot_kernel(case, "config.yml", None);
        let mut tester = application_tester(&kernel);

        run(
            &mut tester,
            php_array!["command" => "debug:container"],
            None,
        );
        assert!(!display(&tester).contains(CONTAINER_EXCLUDED));
    });
}

/// `provideIgnoreBackslashWhenFindingService()`.
fn ignore_backslash_when_finding_service() -> Vec<String> {
    vec![
        BACKSLASH_CLASS.to_owned(),
        "FixturesBackslashClass".to_owned(),
        format!("\\{BACKSLASH_CLASS}"),
    ]
}

#[test]
fn testIgnoreBackslashWhenFindingService() {
    for valid_service_id in ignore_backslash_when_finding_service() {
        with_test_case(
            CLASS,
            &format!("testIgnoreBackslashWhenFindingService-{valid_service_id}"),
            |case| {
                let kernel = boot_kernel(case, "config.yml", None);
                let mut tester = application_tester(&kernel);
                run(
                    &mut tester,
                    php_array!["command" => "debug:container", "name" => valid_service_id.as_str()],
                    None,
                );
                assert!(
                    !display(&tester).contains("No services found"),
                    "{valid_service_id}"
                );
            },
        );
    }
}

#[test]
fn testTagsPartialSearch() {
    with_test_case(CLASS, "testTagsPartialSearch", |case| {
        let kernel = boot_kernel(case, "config.yml", None);
        let mut tester = application_tester(&kernel);
        tester.set_inputs(["0"]);
        run(
            &mut tester,
            php_array!["command" => "debug:container", "--tag" => "kernel."],
            Some(false),
        );

        let display = display(&tester);
        assert!(
            string_matches_format(
                concat!(
                    "\n",
                    " Select one of the following tags to display its information:\n",
                    "%A\n",
                    "  [%d] kernel.reset\n",
                    "%A\n",
                    "\n",
                    "Symfony Container Services Tagged with \"kernel.%a\" Tag\n",
                    "%A",
                )
                .as_bytes(),
                display.as_bytes(),
            ),
            "{display}"
        );
    });
}

#[test]
fn testDescribeUnknownParameter() {
    with_test_case(CLASS, "testDescribeUnknownParameter", |case| {
        let kernel = boot_kernel(case, "config.yml", Some(true));
        let mut tester = application_tester(&kernel);
        run(
            &mut tester,
            php_array!["command" => "debug:container", "--parameter" => ".unknown"],
            None,
        );

        assert!(
            display(&tester).contains("You have requested a non-existent parameter \".unknown\"."),
            "{}",
            display(&tester)
        );
    });
}

/// Dates the dump's `.meta` file one minute ahead. PHP's tests run one
/// after the other, each kernel in less than a second, so the dump is
/// fresh. Here the kernels of other tests can write the shared
/// `config/reference.php` and `config/schema.json` after the dump.
fn dump_is_fresh(dump: &str) {
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(format!("{dump}.meta"))
        .and_then(|file| file.set_modified(later))
        .expect("modification time");
}

/// The kernel of an entry of [`RECORDED_KERNELS`], with a fresh dump if it
/// has one.
fn boot_recorded_kernel(case: &Case, debug: bool, root_config: &str) -> TestKernel {
    let kernel = boot_kernel(case, root_config, Some(debug));
    if debug && root_config != "no_dump.yml" {
        dump_is_fresh(&parameter(&kernel, "debug.container.dump"));
    }
    kernel
}

#[test]
fn testDescribeServiceWithEnvClosureArguments() {
    with_test_case(
        CLASS,
        "testDescribeServiceWithEnvClosureArguments",
        |case| {
            let kernel = boot_kernel(case, "config.yml", Some(true));
            dump_is_fresh(&parameter(&kernel, "debug.container.dump"));
            let mut tester = application_tester(&kernel);
            run(
                &mut tester,
                php_array!["command" => "debug:container", "name" => "env_closure"],
                Some(false),
            );

            assert_eq!(
                0,
                tester.get_status_code().expect("status"),
                "{}",
                display(&tester)
            );
            assert!(
                display(&tester).contains("Env closure (%env(REAL)%)"),
                "{}",
                display(&tester)
            );
            assert!(
                display(&tester).contains("Stringable env closure (%env(UNKNOWN)%, default: foo)")
            );
        },
    );
}

/// `putenv()`: for the console and for the kernel, whose env var
/// processors read it too.
fn putenv(case: &Case, name: &str, value: &str) {
    symfony_console::env::putenv(name, Some(value));
    case.globals().putenv(format!("{name}={value}").as_bytes());
}

/// `runEnvVarsCommand()`: the display.
fn run_env_vars_command(case: &Case) -> String {
    let kernel = boot_kernel(case, "config.yml", Some(true));
    let mut tester = application_tester(&kernel);

    unlink(&parameter(&kernel, "debug.container.dump"));

    run(
        &mut tester,
        php_array!["command" => "debug:container", "--env-vars" => true],
        Some(false),
    );

    tester.get_display(true).expect("display")
}

/// The row of the table of env vars that begins with the cell `name`, with
/// one space for each run of white space.
fn env_var_row(display: &str, name: &str) -> String {
    display
        .lines()
        .find(|line| line.starts_with(&format!("  {name} ")))
        .map_or_else(|| panic!("no row {name}: {display}"), collapse_whitespace)
}

/// `$expected` rows, as `env_var_row()` gives them.
fn assert_env_var_rows(display: &str, expected: &[(&str, &str)]) {
    for (name, cells) in expected {
        let row = env_var_row(display, name);
        assert_eq!(format!(" {name} {cells}"), format!(" {}", row.trim()));
    }
}

#[test]
fn testDescribeEnvVars() {
    with_test_case(CLASS, "testDescribeEnvVars", |case| {
        symfony_console::env::set_server("SYMFONY_DOTENV_VARS", Some("APP_FOO,APP_BAR,APP_BAZ"));
        putenv(case, "REAL", "value");
        putenv(case, "APP_FOO", "foo");
        putenv(case, "APP_BAR", "bar");
        putenv(case, "APP_BAZ", "baz");

        let display = run_env_vars_command(case);

        assert_eq!(
            1,
            display
                .lines()
                .filter(|line| collapse_whitespace(line).trim()
                    == "Name Default value Real value Used Inlined")
                .count(),
            "{display}"
        );

        assert_env_var_rows(
            &display,
            &[
                // APP_FOO has a container default and APP_BAR has nothing,
                // but no service reads either, so both are unused; APP_BAZ
                // is in .env and read by a service, so it is used
                ("APP_BAR", "n/a \"bar\" no no"),
                ("APP_BAZ", "n/a \"baz\" yes no"),
                ("APP_FOO", "\"foo\" \"foo\" no no"),
                ("JSON", "\"[1, \"2.5\", 3]\" n/a yes no"),
                ("REAL", "n/a \"value\" yes no"),
                ("UNKNOWN", "n/a n/a yes no"),
                // "framework.form.enabled" reads FORM_ENABLED while the
                // container is compiled, even if a service reads it at
                // runtime too
                ("FORM_ENABLED", "\"true\" n/a yes yes"),
            ],
        );

        // variables the framework itself reads are listed, and are not
        // reported as missing because their placeholder carries a "default"
        // fallback
        let trusted_hosts = env_var_row(&display, "SYMFONY_TRUSTED_HOSTS");
        assert!(trusted_hosts.trim().ends_with(" yes no"), "{trusted_hosts}");
        for expected in [
            "The following variables are missing:",
            "* UNKNOWN",
            "Inlined variables were read in at least one place",
        ] {
            assert!(display.contains(expected), "{expected}: {display}");
        }
        for unexpected in ["* SYMFONY_TRUSTED_HOSTS", "* APP_RUNTIME_ENV"] {
            assert!(!display.contains(unexpected), "{unexpected}: {display}");
        }
    });
}

#[test]
fn testDescribeEnvVarsDoesNotReportTheVariablesReadOutsideTheContainerAsUnused() {
    with_test_case(CLASS, "testDescribeEnvVarsOutside", |case| {
        symfony_console::env::set_server(
            "SYMFONY_DOTENV_VARS",
            Some("APP_ENV,APP_SHARE_DIR,APP_CACHE_DIR,KERNEL_CLASS,APP_FOO"),
        );
        putenv(case, "APP_ENV", "test");
        putenv(case, "APP_SHARE_DIR", "var/share");
        putenv(case, "APP_CACHE_DIR", "var/cache");
        putenv(case, "KERNEL_CLASS", "App\\Kernel");
        putenv(case, "APP_FOO", "foo");

        assert_env_var_rows(
            &run_env_vars_command(case),
            &[
                ("APP_ENV", "n/a \"test\" yes no"),
                ("APP_SHARE_DIR", "n/a \"var/share\" yes no"),
                ("APP_CACHE_DIR", "n/a \"var/cache\" yes no"),
                ("KERNEL_CLASS", "n/a \"App\\Kernel\" yes no"),
                ("APP_FOO", "\"foo\" \"foo\" no no"),
            ],
        );
    });
}

#[test]
fn testDescribeEnvVarsWithoutDotenv() {
    with_test_case(CLASS, "testDescribeEnvVarsWithoutDotenv", |case| {
        putenv(case, "REAL", "value");

        let display = run_env_vars_command(case);

        // an absent SYMFONY_DOTENV_VARS used to add a row with no name and
        // a count of its own
        for line in display.lines() {
            assert!(!collapse_whitespace(line).trim().starts_with("n/a n/a "));
            assert_ne!("*", line.trim(), "{display}");
        }
        assert_env_var_rows(&display, &[("REAL", "n/a \"value\" yes no")]);
        assert!(!display.contains("APP_BAR"), "{display}");
    });
}

#[test]
fn testDescribeEnvVar() {
    with_test_case(CLASS, "testDescribeEnvVar", |case| {
        let kernel = boot_kernel(case, "config.yml", Some(true));
        let mut tester = application_tester(&kernel);

        unlink(&parameter(&kernel, "debug.container.dump"));

        run(
            &mut tester,
            php_array!["command" => "debug:container", "--env-var" => "js"],
            Some(false),
        );

        let expected = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../upstream/symfony/framework-bundle/Tests/Functional/Fixtures/describe_env_vars.txt"
        ));
        let Ok(expected) = expected else {
            eprintln!("upstream/ is not fetched: testDescribeEnvVar skipped");
            return;
        };
        let display = tester.get_display(true).expect("display");
        assert!(display.contains(&expected), "{display}");
    });
}

/// The deprecation log of the booted kernel:
/// `%kernel.build_dir%/%kernel.container_class%Deprecations.log`.
fn deprecations_log(kernel: &TestKernel) -> String {
    format!(
        "{}/{}Deprecations.log",
        parameter(kernel, "kernel.build_dir"),
        parameter(kernel, "kernel.container_class")
    )
}

#[rstest]
#[case::debug(true, "config.yml")]
#[case::no_debug(false, "config.yml")]
#[case::no_dump(true, "no_dump.yml")]
fn testDescribeParameterWithPercentSigns(#[case] debug: bool, #[case] root_config: &str) {
    let name = format!("testDescribeParameterWithPercentSigns-{debug}-{root_config}");
    with_test_case(CLASS, &name, |case| {
        let kernel = boot_recorded_kernel(case, debug, root_config);
        let mut tester = application_tester(&kernel);

        run(
            &mut tester,
            php_array!["command" => "debug:container", "--parameter" => "percent"],
            Some(false),
        );

        let one = display(&tester);
        assert!(one.contains(" 50%off% "), "{one}");

        run(
            &mut tester,
            php_array!["command" => "debug:container", "--parameters" => true],
            Some(false),
        );

        let all = display(&tester);
        assert!(
            all.lines().any(|line| {
                line.split_once(" percent ")
                    .is_some_and(|(_, value)| value.trim_start().starts_with("50%off% "))
            }),
            "{all}"
        );
    });
}

#[test]
fn testGetDeprecation() {
    with_test_case(CLASS, "testGetDeprecation", |case| {
        let kernel = boot_kernel(case, "config.yml", Some(true));
        let path = deprecations_log(&kernel);
        let logs = PhpArray::list([Value::Array(php_array![
            "type" => 16384,
            "message" => "The \"Symfony\\Bundle\\FrameworkBundle\\Controller\\Controller\" class is deprecated since Symfony 4.2, use Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController instead.",
            "file" => "/home/hamza/project/contrib/sf/vendor/symfony/framework-bundle/Controller/Controller.php",
            "line" => 17,
            "trace" => Value::Array(PhpArray::list([Value::Array(php_array![
                "file" => "/home/hamza/project/contrib/sf/src/Controller/DefaultController.php",
                "line" => 9,
                "function" => "spl_autoload_call",
            ])])),
            "count" => 1,
        ])]);
        std::fs::write(
            &path,
            php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(logs)).as_bytes(),
        )
        .expect("write the log");
        let mut tester = application_tester(&kernel);

        unlink(&parameter(&kernel, "debug.container.dump"));

        run(
            &mut tester,
            php_array!["command" => "debug:container", "--deprecations" => true],
            None,
        );

        assert_eq!(
            0,
            tester.get_status_code().expect("status"),
            "{}",
            display(&tester)
        );
        assert!(
            display(&tester).contains("Symfony\\Bundle\\FrameworkBundle\\Controller\\Controller")
        );
        assert!(display(&tester).contains(
            "/home/hamza/project/contrib/sf/vendor/symfony/framework-bundle/Controller/Controller.php"
        ));
    });
}

#[test]
fn testGetDeprecationNone() {
    with_test_case(CLASS, "testGetDeprecationNone", |case| {
        let kernel = boot_kernel(case, "config.yml", Some(true));
        let path = deprecations_log(&kernel);
        std::fs::write(
            &path,
            php2rs_compatibility_tools::value::serialize::serialize(&Value::Array(PhpArray::new()))
                .as_bytes(),
        )
        .expect("write the log");

        let mut tester = application_tester(&kernel);

        unlink(&parameter(&kernel, "debug.container.dump"));

        run(
            &mut tester,
            php_array!["command" => "debug:container", "--deprecations" => true],
            None,
        );

        assert_eq!(
            0,
            tester.get_status_code().expect("status"),
            "{}",
            display(&tester)
        );
        assert!(display(&tester).contains("[OK] There are no deprecations in the logs!"));
    });
}

#[test]
fn testGetDeprecationNoFile() {
    with_test_case(CLASS, "testGetDeprecationNoFile", |case| {
        let kernel = boot_kernel(case, "config.yml", Some(true));
        unlink(&deprecations_log(&kernel));

        let mut tester = application_tester(&kernel);

        unlink(&parameter(&kernel, "debug.container.dump"));

        run(
            &mut tester,
            php_array!["command" => "debug:container", "--deprecations" => true],
            None,
        );

        assert_eq!(
            0,
            tester.get_status_code().expect("status"),
            "{}",
            display(&tester)
        );
        assert!(
            display(&tester).contains("[WARNING] The deprecation file does not exist"),
            "{}",
            display(&tester)
        );
    });
}

/// `provideCompletionSuggestions()`.
#[expect(clippy::type_complexity, reason = "upstream's provider rows")]
fn completion_suggestions() -> Vec<(
    &'static str,
    Vec<&'static str>,
    Vec<&'static str>,
    Vec<&'static str>,
)> {
    let service_id = "console.command.container_debug";
    let hidden_service_id = ".console.command.container_debug.lazy";
    let interface_service_id = "Symfony\\Component\\HttpKernel\\HttpKernelInterface";

    vec![
        (
            "name",
            vec![""],
            vec![service_id, interface_service_id],
            vec![hidden_service_id],
        ),
        (
            "name (with hidden)",
            vec!["--show-hidden", ""],
            vec![service_id, interface_service_id, hidden_service_id],
            vec![],
        ),
        (
            "name (with current value)",
            vec!["--show-hidden", "console"],
            vec![service_id, hidden_service_id],
            vec![interface_service_id],
        ),
        (
            "name (no suggestion with --tags)",
            vec!["--tags", ""],
            vec![],
            vec![service_id, interface_service_id, hidden_service_id],
        ),
        (
            "option --tag",
            vec!["--tag", ""],
            vec!["console.command"],
            vec![],
        ),
        (
            "option --parameter",
            vec!["--parameter", ""],
            vec!["kernel.debug"],
            vec![],
        ),
        (
            "option --format",
            vec!["--format", ""],
            vec!["txt", "xml", "json", "md"],
            vec![],
        ),
    ]
}

#[test]
fn testComplete() {
    for (name, input, expected_suggestions, not_expected_suggestions) in completion_suggestions() {
        with_test_case(CLASS, &format!("testComplete-{name}"), |case| {
            let kernel = boot_kernel(case, "config.yml", Some(true));
            let mut application = Application::new(kernel.clone()).expect("new Application");
            let tester = CommandCompletionTester::new(
                application
                    .find("debug:container")
                    .expect("debug:container"),
            );
            let suggestions = tester.complete(&input).expect("complete");

            for expected_suggestion in &expected_suggestions {
                assert!(
                    suggestions.iter().any(|s| s == expected_suggestion),
                    "{name}: {expected_suggestion}"
                );
            }
            for not_expected_suggestion in &not_expected_suggestions {
                assert!(
                    !suggestions.iter().any(|s| s == not_expected_suggestion),
                    "{name}: {not_expected_suggestion}"
                );
            }
        });
    }
}

/// The recorder's runs, in its order (all not interactive).
fn recorded_runs() -> Vec<PhpArray> {
    let backslash = format!("\\{BACKSLASH_CLASS}");
    vec![
        php_array!["name" => "original_service", "--format" => "json"],
        php_array!["name" => "original_service", "--format" => "xml"],
        php_array!["name" => "original_service", "--format" => "md"],
        php_array!["name" => "decorator_2", "--format" => "json"],
        php_array!["name" => "env", "--format" => "json"],
        php_array!["name" => "env_closure", "--format" => "json"],
        php_array!["name" => "env_closure", "--format" => "xml"],
        php_array!["name" => "deprecated", "--format" => "json"],
        php_array!["name" => "deprecated_alias", "--format" => "md"],
        php_array!["name" => "abstract_definition", "--format" => "xml"],
        php_array!["name" => BACKSLASH_CLASS, "--format" => "json"],
        php_array!["name" => backslash.as_str(), "--format" => "md"],
        php_array!["name" => "FixturesBackslashClass", "--format" => "json"],
        php_array!["name" => "@public", "--format" => "json"],
        php_array![
            "name" => "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\ClassAliasExampleClass",
            "--format" => "json",
        ],
        php_array!["--parameter" => "kernel.debug", "--format" => "json"],
        php_array!["--parameter" => "env(JSON)", "--format" => "xml"],
        php_array!["--parameter" => ".unknown", "--format" => "json"],
        php_array!["--tag" => "kernel.locale_aware", "--format" => "json"],
        php_array!["--tag" => "container.excluded", "--format" => "md", "--show-hidden" => true],
        php_array!["--env-vars" => true, "--format" => "json"],
        php_array!["--env-var" => "js", "--format" => "xml"],
        php_array!["--env-vars" => true, "--format" => "md"],
        php_array!["--tags" => true, "--tag" => "kernel.reset"],
        php_array!["name" => "public", "--parameter" => "kernel.debug"],
    ]
}

/// `text` with the random part of each env placeholder
/// (`env_<prefix>_<name>_<32 hex digits>`, a `random_bytes()` hash) as
/// `HASH`.
fn without_placeholder_hashes(text: &str) -> String {
    let bytes = text.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"env_") && (i == 0 || !is_word(bytes[i - 1])) {
            let end = i + bytes[i..].iter().take_while(|&&b| is_word(b)).count();
            let word = &text[i..end];
            let hash_start = word.len().saturating_sub(32);
            if word.len() > 37
                && word.as_bytes()[hash_start - 1] == b'_'
                && word[hash_start..].bytes().all(|b| b.is_ascii_hexdigit())
            {
                out.push_str(&word[..hash_start]);
                out.push_str("HASH");
            } else {
                out.push_str(word);
            }
            i = end;
        } else {
            let next = text[i..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&text[i..i + next]);
            i += next;
        }
    }
    out
}

/// The run's result with [`without_placeholder_hashes`] in its display.
fn normalized(mut run: serde_json::Value) -> serde_json::Value {
    if let Some(display) = run.get("display").and_then(serde_json::Value::as_str) {
        let display = without_placeholder_hashes(display);
        run["display"] = serde_json::Value::String(display);
    }
    run
}

/// The recorded kernels: their key and debug flag, and root config.
const RECORDED_KERNELS: [(&str, bool, &str); 3] = [
    ("config.yml", false, "config.yml"),
    ("config.yml debug", true, "config.yml"),
    ("no_dump.yml debug", true, "no_dump.yml"),
];

/// PHP's cycle collector frees a kernel that is shut down and its
/// container, also with every public service created and after a console
/// application ran a command of that container (the port's own test).
#[test]
fn a_kernel_shut_down_is_freed_with_its_container() {
    for (debug, command) in [(false, false), (true, false), (false, true), (true, true)] {
        let freed = with_test_case(CLASS, "freed", |case| {
            let kernel = boot_kernel(case, "config.yml", Some(debug));
            let container = kernel.get_container().expect("container");
            let ids = container
                .as_container()
                .expect("a Container")
                .get_service_ids();
            for id in ids {
                // some need a request, or a service the app does not have
                let _ = container.get(&id, InvalidBehavior::Null);
            }
            if command {
                run(
                    &mut application_tester(&kernel),
                    php_array!["command" => "debug:container"],
                    None,
                );
            }

            kernel.shutdown().expect("shutdown");

            let freed = Arc::downgrade(&container);
            drop(container);
            assert_eq!(0, freed.strong_count(), "container, debug: {debug}");
            Arc::downgrade(&kernel)
        });
        if let Some(kernel) = freed {
            assert_eq!(
                0,
                kernel.strong_count(),
                "kernel, debug: {debug}, command: {command}"
            );
        }
    }
}

/// Each run gives PHP's status code and display, or PHP's exception.
#[test]
fn the_runs_are_php_s() {
    for (key, debug, root_config) in RECORDED_KERNELS {
        let recorded = &data("ContainerDebug").expect("recorded")["kernels"][key];
        let runs = recorded["commands"]["container"]
            .as_array()
            .expect("runs")
            .clone();
        with_test_case(CLASS, &format!("recorded-{key}"), |case| {
            assert_eq!(runs.len(), recorded_runs().len());
            for (input, expected) in recorded_runs().into_iter().zip(runs) {
                let kernel = boot_recorded_kernel(case, debug, root_config);
                let mut application = Application::new(kernel).expect("new Application");
                let mut tester = CommandTester::new(
                    application.get("debug:container").expect("debug:container"),
                );
                let actual = match tester.execute(
                    input.clone(),
                    ExecuteOptions {
                        interactive: Some(false),
                        decorated: Some(false),
                        ..ExecuteOptions::default()
                    },
                ) {
                    Ok(status) => serde_json::json!({
                        "status": status,
                        "display": tester.get_display(false).expect("display"),
                    }),
                    Err(e) => serde_json::json!({"exception": [e.class(), e.message()]}),
                };
                assert_eq!(normalized(expected), normalized(actual), "{key}: {input:?}");
            }
        });
    }
}

/// The completions are PHP's.
#[test]
fn the_completions_are_php_s() {
    for (key, debug, root_config) in RECORDED_KERNELS {
        let recorded = &data("ContainerDebug").expect("recorded")["kernels"][key];
        let expected = recorded["completions"]["debug:container"].clone();
        with_test_case(CLASS, &format!("recorded-completions-{key}"), |case| {
            let kernel = boot_recorded_kernel(case, debug, root_config);
            let mut application = Application::new(kernel).expect("new Application");
            let tester =
                CommandCompletionTester::new(application.get("debug:container").expect("command"));
            let actual: Vec<Vec<String>> = [
                vec![""],
                vec!["--show-hidden", ""],
                vec!["--show-hidden", "console"],
                vec!["--tags", ""],
                vec!["--tag", ""],
                vec!["--parameter", ""],
                vec!["--format", ""],
            ]
            .iter()
            .map(|input| tester.complete(input).expect("complete"))
            .collect();
            assert_eq!(expected, serde_json::json!(actual), "{key}");
        });
    }
}
