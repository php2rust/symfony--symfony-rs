//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\DebugAutowiringCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ContainerDebug` test case (`functional_app`). The command's output is
//! text only (titles and blocks), which the recorder's PHP cannot render
//! without intl, so the tests' own assertions are the check.
//!
//! `testDoesNotLoadDeprecatedAliasClasses` asserts that PHP did not
//! autoload the deprecated alias's interface. Rust loads no classes; what
//! the port checks is the rule behind it: a type whose alias is
//! deprecated is not looked up in the class registry
//! (`$skipReflection`), and the alias is listed as `[deprecated]`.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/DebugAutowiringCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::command::debug_autowiring_command::DebugAutowiringCommand;
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::TestKernel;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};
use symfony_console::tester::command_completion_tester::CommandCompletionTester;

use super::functional_app::{Case, with_test_case};

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\DebugAutowiringCommandTest";

/// `HttpKernelInterface::class`.
const HTTP_KERNEL_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\HttpKernelInterface";

/// `static::bootKernel(['test_case' => 'ContainerDebug', 'root_config'
/// => 'config.yml'])`.
fn boot_kernel(case: &Case) -> TestKernel {
    case.boot_kernel(&php_array!["test_case" => "ContainerDebug", "root_config" => "config.yml"])
        .expect("bootKernel")
}

/// `new Application(static::$kernel)`, `setAutoExit(false)`, in an
/// `ApplicationTester`.
fn application_tester(kernel: &TestKernel) -> ApplicationTester {
    let mut application = Application::new(kernel.clone()).expect("new Application");
    application.set_auto_exit(false);
    ApplicationTester::new(application.into_base())
}

/// `$tester->run($input, $options)` and its display.
fn run(input: PhpArray, options: RunOptions) -> impl FnOnce(&Case) -> (i64, String, String) {
    move |case| {
        let kernel = boot_kernel(case);
        let mut tester = application_tester(&kernel);
        let status = tester.run(input, options).expect("run");
        let display = tester.get_display(false).expect("display");
        let error_output = tester.get_error_output(false).unwrap_or_default();
        (status, display, error_output)
    }
}

fn undecorated() -> RunOptions {
    RunOptions {
        decorated: Some(false),
        ..RunOptions::default()
    }
}

#[test]
fn testBasicFunctionality() {
    with_test_case(CLASS, "testBasicFunctionality", |case| {
        let (_, display, _) = run(php_array!["command" => "debug:autowiring"], undecorated())(case);

        assert!(display.contains(HTTP_KERNEL_INTERFACE), "{display}");
        assert!(display.contains("→ http_kernel"), "{display}");
    });
}

#[test]
fn testDoesNotLoadDeprecatedAliasClasses() {
    with_test_case(CLASS, "testDoesNotLoadDeprecatedAliasClasses", |case| {
        let (_, display, _) = run(
            php_array!["command" => "debug:autowiring", "--all" => true],
            undecorated(),
        )(case);

        // The legacy ServicesResetterInterface alias is deprecated: it is
        // listed without its description.
        let legacy =
            "Symfony\\Component\\HttpKernel\\DependencyInjection\\ServicesResetterInterface";
        let line = display
            .lines()
            .find(|line| line.contains(legacy))
            .unwrap_or_else(|| panic!("{legacy} in {display}"));
        assert!(line.contains("[deprecated]"), "{line}");
        assert!(display.contains("[deprecated]"));
    });
}

#[test]
fn testDeprecatedAliasesAreListedOnlyWithAll() {
    with_test_case(CLASS, "testDeprecatedAliasesOnlyWithAll", |case| {
        let mut input =
            php_array!["command" => "debug:autowiring", "search" => "ServicesResetterInterface"];
        let (_, display, _) = run(input.clone(), undecorated())(case);
        assert!(!display.contains("[deprecated]"), "{display}");
        assert!(
            display.contains(
                "1 deprecated alias would be displayed when adding the \"--all\" option."
            ),
            "{display}"
        );

        input.insert("--all", Value::Bool(true));
        let (_, display, _) = run(input, undecorated())(case);
        assert!(
            display.contains("Symfony\\Component\\HttpKernel\\DependencyInjection\\ServicesResetterInterface → services_resetter [deprecated]"),
            "{display}"
        );
    });
}

#[test]
fn testSearchArgument() {
    with_test_case(CLASS, "testSearchArgument", |case| {
        let (_, display, _) = run(
            php_array!["command" => "debug:autowiring", "search" => "kern"],
            RunOptions::default(),
        )(case);

        assert!(display.contains(HTTP_KERNEL_INTERFACE), "{display}");
        assert!(!display.contains("Symfony\\Component\\Routing\\RouterInterface"));
    });
}

#[test]
fn testSearchIgnoreBackslashWhenFindingService() {
    with_test_case(
        CLASS,
        "testSearchIgnoreBackslashWhenFindingService",
        |case| {
            let (_, display, _) = run(
                php_array!["command" => "debug:autowiring", "search" => "HttpKernelHttpKernelInterface"],
                RunOptions::default(),
            )(case);
            assert!(display.contains(HTTP_KERNEL_INTERFACE), "{display}");
        },
    );
}

#[test]
fn testSearchNoResults() {
    with_test_case(CLASS, "testSearchNoResults", |case| {
        let (status, _, error_output) = run(
            php_array!["command" => "debug:autowiring", "search" => "foo_fake"],
            RunOptions {
                capture_stderr_separately: true,
                ..RunOptions::default()
            },
        )(case);

        assert!(
            error_output
                .contains("No autowirable classes or interfaces found matching \"foo_fake\""),
            "{error_output}"
        );
        assert_eq!(1, status);
    });
}

#[test]
fn testSearchNotAliasedService() {
    with_test_case(CLASS, "testSearchNotAliasedService", |case| {
        let (_, display, _) = run(
            php_array!["command" => "debug:autowiring", "search" => "redirect"],
            RunOptions::default(),
        )(case);

        assert!(
            display.contains(
                "1 more concrete service and 1 deprecated alias would be displayed when adding the \"--all\" option."
            ),
            "{display}"
        );
    });
}

#[test]
fn testSearchNotAliasedServiceWithAll() {
    with_test_case(CLASS, "testSearchNotAliasedServiceWithAll", |case| {
        let (_, display, _) = run(
            php_array!["command" => "debug:autowiring", "search" => "redirect", "--all" => true],
            RunOptions::default(),
        )(case);
        assert!(
            display.contains("Pro-tip: use interfaces in your type-hints instead of classes to benefit from the dependency inversion principle."),
            "{display}"
        );
    });
}

#[test]
fn testNotConfusedByClassAliases() {
    with_test_case(CLASS, "testNotConfusedByClassAliases", |case| {
        let (_, display, _) = run(
            php_array!["command" => "debug:autowiring", "search" => "ClassAlias"],
            RunOptions::default(),
        )(case);
        assert!(
            display.contains(
                "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\ClassAliasExampleClass"
            ),
            "{display}"
        );
    });
}

#[test]
fn testNotListingAliasesOfAbstractServices() {
    with_test_case(CLASS, "testNotListingAliasesOfAbstractServices", |case| {
        let (_, display, _) = run(
            php_array!["command" => "debug:autowiring", "--all" => true],
            RunOptions::default(),
        )(case);

        assert!(!display.contains(
            "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\AbstractDefinitionClass"
        ));
    });
}

#[test]
fn testListingAliasesOfMissingServices() {
    with_test_case(CLASS, "testListingAliasesOfMissingServices", |case| {
        let (status, display, _) = run(
            php_array!["command" => "debug:autowiring", "--all" => true],
            undecorated(),
        )(case);

        assert_eq!(0, status, "{display}");
        assert!(
            display.contains("Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\MissingServiceInterface → missing_service"),
            "{display}"
        );
    });
}

/// `provideCompletionSuggestions()`.
fn completion_suggestions() -> Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)> {
    vec![(
        "search",
        vec![""],
        vec![
            "SessionHandlerInterface",
            "Psr\\Log\\LoggerInterface",
            "Psr\\Container\\ContainerInterface $parameterBag",
        ],
    )]
}

#[test]
fn testComplete() {
    for (name, input, expected_suggestions) in completion_suggestions() {
        with_test_case(CLASS, &format!("testComplete-{name}"), |case| {
            let kernel = boot_kernel(case);
            let mut application = Application::new(kernel).expect("new Application");
            let command = application
                .add_command(DebugAutowiringCommand::command(None, None).expect("command"))
                .expect("addCommand")
                .expect("a command");

            let tester = CommandCompletionTester::new(command);

            let suggestions = tester.complete(&input).expect("complete");

            for expected_suggestion in &expected_suggestions {
                assert!(
                    suggestions.iter().any(|s| s == expected_suggestion),
                    "{expected_suggestion} in {suggestions:?}"
                );
            }
        });
    }
}
