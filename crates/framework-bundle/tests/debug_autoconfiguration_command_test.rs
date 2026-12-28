//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\DebugAutoconfigurationCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ContainerDebug` test case (`functional_app`, which also has the Rust
//! form of `autoconfiguration.php`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/DebugAutoconfigurationCommandTest.php
#![allow(non_snake_case)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::command::debug_autoconfiguration_command::DebugAutoconfigurationCommand;
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::TestKernel;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_dependency_injection::loader::{
    ConfigCallable, IgnoreErrors, PhpFile, PhpFileLoader, lock,
};

use super::functional_app::{Case, with_test_case};

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\DebugAutoconfigurationCommandTest";

/// The namespace of `Tests/Fixtures`.
const FIXTURES: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\";

const COMMAND: &str = "Symfony\\Component\\Console\\Command\\Command";

const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

const AS_EVENT_LISTENER: &str = "Symfony\\Component\\EventDispatcher\\Attribute\\AsEventListener";

/// The Rust form of `ContainerDebug/autoconfiguration.php`, in the
/// directory of `root_config`.
pub fn register_php_files(loader: &PhpFileLoader, root_config: &str) {
    let Some((directory, _)) = root_config.rsplit_once('/') else {
        return;
    };
    loader.register(
        &format!("{directory}/autoconfiguration.php"),
        PhpFile::callable(ConfigCallable::new(|arguments| {
            arguments.configurator.import(
                "config.yml",
                None,
                IgnoreErrors::Bool(false),
                &Value::Null,
            )?;

            let percent_tagged = format!("{FIXTURES}PercentTagged");
            arguments
                .configurator
                .services()?
                .set(Some(&percent_tagged), None)?
                .autoconfigure(true)?;

            let mut builder = lock(&arguments.container);
            builder
                .register_for_autoconfiguration(&format!("{FIXTURES}AutoconfiguredInterface"))
                .add_tag("app.autoconfigured", PhpArray::new())
                .add_method_call("setFoo", PhpArray::new(), false)?
                .set_bindings(&php_array!["$bar" => "bar"]);

            builder
                .register_for_autoconfiguration(&format!(
                    "{FIXTURES}DeprecatedAutoconfiguredInterface"
                ))
                .add_tag("app.deprecated", PhpArray::new());

            builder.register_attribute_for_autoconfiguration(
                &format!("{FIXTURES}AutoconfiguredAttribute"),
                Arc::new(|definition, _, _| {
                    definition.add_tag("app.autoconfigured_attribute", PhpArray::new());
                    Ok(())
                }),
            );
            Ok(())
        })),
    );
}

/// `static::bootKernel(['test_case' => 'ContainerDebug', 'root_config' =>
/// $rootConfig, 'debug' => $debug])`.
fn boot_kernel(case: &Case, root_config: &str, debug: bool) -> TestKernel {
    case.boot_kernel(&php_array![
        "test_case" => "ContainerDebug",
        "root_config" => root_config,
        "debug" => debug,
    ])
    .expect("bootKernel")
}

/// `runDebugAutoconfiguration($input)`: the status and the display.
fn run(kernel: &TestKernel, search: Option<&str>) -> (i64, String) {
    let mut application = Application::new(kernel.clone()).expect("new Application");
    application.set_auto_exit(false);
    let mut tester = ApplicationTester::new(application.into_base());
    let mut input: PhpArray = php_array!["command" => "debug:autoconfiguration"];
    if let Some(search) = search {
        input.insert("search", Value::from(search));
    }
    let status = tester
        .run(
            input,
            RunOptions {
                decorated: Some(false),
                ..RunOptions::default()
            },
        )
        .expect("run");
    (status, tester.get_display(true).expect("getDisplay"))
}

/// The display of a test's run of `search` with `root_config`, which
/// must succeed.
fn successful(name: &str, root_config: &str, debug: bool, search: Option<&str>) -> Option<String> {
    with_test_case(CLASS, name, |case| {
        let (status, display) = run(&boot_kernel(case, root_config, debug), search);
        assert_eq!(0, status, "{display}");
        display
    })
}

fn assert_contains(needle: &str, display: &str) {
    assert!(display.contains(needle), "{needle:?} is not in {display}");
}

fn assert_not_contains(needle: &str, display: &str) {
    assert!(!display.contains(needle), "{needle:?} is in {display}");
}

#[rstest::rstest]
#[case::dumped_container("config.yml", true)]
#[case::no_dump("no_dump.yml", true)]
#[case::no_debug("config.yml", false)]
fn testBasicFunctionality(#[case] root_config: &str, #[case] debug: bool) {
    let Some(display) = successful("testBasicFunctionality", root_config, debug, None) else {
        return;
    };
    assert_contains(&format!("\n {COMMAND}\n"), &display);
    assert_contains("\n   tag console.command.service_arguments\n", &display);
    assert_contains("\n Psr\\Log\\LoggerAwareInterface\n", &display);
    assert_contains("\n   call setLogger()\n", &display);
    assert_contains(&format!("\n {AS_EVENT_LISTENER}\n"), &display);
}

#[test]
fn testTypesAndAttributesAreDescribed() {
    let Some(display) = successful(
        "testTypesAndAttributes",
        "autoconfiguration.php",
        true,
        Some("Fixtures\\Autoconfigured"),
    ) else {
        return;
    };
    assert_contains(
        &format!(
            "\n {FIXTURES}AutoconfiguredInterface\n   An interface that autoconfiguration applies to.\n   tag app.autoconfigured\n   call setFoo()\n   bind $bar\n"
        ),
        &display,
    );
    assert_contains(
        &format!(
            "\n {FIXTURES}AutoconfiguredAttribute\n   An attribute that autoconfiguration reads.\n"
        ),
        &display,
    );
}

#[test]
fn testDescribingDeprecatedTypesDoesNotTriggerTheirDeprecation() {
    with_test_case(CLASS, "testDescribingDeprecated", |case| {
        let kernel = boot_kernel(case, "autoconfiguration.php", true);
        let ((status, display), deprecations) = symfony_deprecation_contracts::collect(|| {
            run(&kernel, Some("DeprecatedAutoconfigured"))
        });
        assert_eq!(0, status, "{display}");
        // without PHPUnit, the extension also asks for `intl`
        assert!(
            deprecations
                .iter()
                .all(|d| d.message.starts_with(b"Please install the \"intl\"")),
            "{deprecations:?}"
        );
        assert_contains(
            &format!(
                "\n {FIXTURES}DeprecatedAutoconfiguredInterface\n   A deprecated interface that autoconfiguration applies to.\n   tag app.deprecated\n"
            ),
            &display,
        );
    });
}

#[test]
fn testSearchArgument() {
    let Some(display) = successful("testSearchArgument", "config.yml", true, Some("reset")) else {
        return;
    };
    assert_contains(RESET_INTERFACE, &display);
    assert_not_contains(COMMAND, &display);
    assert_not_contains(AS_EVENT_LISTENER, &display);
}

#[test]
fn testSearchMatchesTagNames() {
    let Some(display) = successful(
        "testSearchMatchesTagNames",
        "config.yml",
        true,
        Some("console.command.service_arguments"),
    ) else {
        return;
    };
    assert_contains(COMMAND, &display);
    assert_not_contains(RESET_INTERFACE, &display);
}

#[test]
fn testSearchWithoutMatch() {
    with_test_case(CLASS, "testSearchWithoutMatch", |case| {
        let (status, display) = run(&boot_kernel(case, "config.yml", true), Some("NoSuchType"));
        assert_eq!(1, status);
        assert_contains(
            "No autoconfiguration rules found matching \"NoSuchType\"",
            &display,
        );
    });
}

#[test]
fn testTagNamesAreShownUnescaped() {
    let Some(display) = successful(
        "testTagNamesUnescaped",
        "autoconfiguration.php",
        true,
        Some("PercentTagged"),
    ) else {
        return;
    };
    assert_contains(
        &format!("{FIXTURES}PercentTagged\n   tag app.%weird%.tag\n"),
        &display,
    );
}

#[test]
fn testComplete() {
    with_test_case(CLASS, "testComplete", |case| {
        let kernel = boot_kernel(case, "config.yml", true);
        let mut application = Application::new(kernel).expect("new Application");
        let command = application
            .add_command(DebugAutoconfigurationCommand::command().expect("the command"))
            .expect("addCommand")
            .expect("an enabled command");

        let suggestions = CommandCompletionTester::new(command)
            .complete(&[""])
            .expect("complete");

        for expected in [RESET_INTERFACE, AS_EVENT_LISTENER] {
            assert!(suggestions.iter().any(|s| s == expected), "{suggestions:?}");
        }
    });
}
