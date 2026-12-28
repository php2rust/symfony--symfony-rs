//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\RouterDebugCommandTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `RouterDebug`
//! test case (`functional_app`). The runs that render no table or
//! question are also compared with PHP's
//! (`data/functional/RouterDebug.json`; the recorder's PHP has no intl,
//! which tables and questions need), and so are the completions.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/RouterDebugCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::test::KernelTestCaseHooks as _;
use symfony_console::exception::ConsoleError;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\RouterDebugCommandTest";

/// `setUp()`: the application of `static::createKernel(['test_case' =>
/// 'RouterDebug', 'root_config' => 'config.yml'])`.
fn set_up(case: &Case) -> Application {
    let kernel = case
        .hooks()
        .create_kernel(
            case,
            &php_array!["test_case" => "RouterDebug", "root_config" => "config.yml"],
        )
        .expect("createKernel");
    Application::new(kernel).expect("new Application")
}

/// `createCommandTester()`.
fn create_command_tester(application: &mut Application) -> CommandTester {
    let command = application.get("debug:router").expect("debug:router");

    CommandTester::new(command)
}

fn test(name: &str, body: impl FnOnce(&mut Application)) {
    with_test_case(CLASS, name, |case| {
        let mut application = set_up(case);
        body(&mut application);
    });
}

fn execute(tester: &mut CommandTester, input: PhpArray, interactive: Option<bool>) -> i64 {
    tester
        .execute(
            input,
            ExecuteOptions {
                interactive,
                ..ExecuteOptions::default()
            },
        )
        .expect("execute")
}

/// `strpos($display, $needle)`.
fn position(display: &str, needle: &str) -> usize {
    display
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} in {display}"))
}

#[test]
fn testDumpAllRoutes() {
    test("testDumpAllRoutes", |application| {
        let mut tester = create_command_tester(application);
        let ret = execute(&mut tester, PhpArray::new(), None);
        let display = tester.get_display(false).expect("display");

        assert_eq!(0, ret, "Returns 0 in case of success");
        assert!(display.contains("routerdebug_test"));
        assert!(display.contains("/test"));
        assert!(display.contains("/session"));
    });
}

#[test]
fn testDumpOneRoute() {
    test("testDumpOneRoute", |application| {
        let mut tester = create_command_tester(application);
        let ret = execute(
            &mut tester,
            php_array!["name" => "routerdebug_session_welcome"],
            None,
        );

        assert_eq!(0, ret, "Returns 0 in case of success");
        let display = tester.get_display(false).expect("display");
        assert!(display.contains("routerdebug_session_welcome"));
        assert!(display.contains("/session"));
    });
}

#[test]
fn testSearchMultipleRoutes() {
    test("testSearchMultipleRoutes", |application| {
        let mut tester = create_command_tester(application);
        tester.set_inputs(["3"]);
        let ret = execute(&mut tester, php_array!["name" => "routerdebug"], Some(true));

        assert_eq!(0, ret, "Returns 0 in case of success");
        let display = tester.get_display(false).expect("display");
        assert!(display.contains("Select one of the matching routes:"));
        assert!(display.contains("routerdebug_test"));
        assert!(display.contains("/test"));
    });
}

#[test]
fn testSearchMultipleRoutesWithoutInteraction() {
    test(
        "testSearchMultipleRoutesWithoutInteraction",
        |application| {
            let mut tester = create_command_tester(application);
            let ret = execute(
                &mut tester,
                php_array!["name" => "routerdebug"],
                Some(false),
            );

            assert_eq!(0, ret, "Returns 0 in case of success");
            let display = tester.get_display(false).expect("display");
            assert!(!display.contains("Select one of the matching routes:"));
            assert!(display.contains("routerdebug_session_welcome"));
            assert!(display.contains("/session"));
            assert!(display.contains("routerdebug_session_welcome_name"));
            assert!(display.contains("/session/{name} "));
            assert!(display.contains("routerdebug_session_logout"));
            assert!(display.contains("/session_logout"));
            assert!(display.contains("routerdebug_test"));
            assert!(display.contains("/test"));
        },
    );
}

#[test]
fn testSearchWithThrow() {
    test("testSearchWithThrow", |application| {
        let mut tester = create_command_tester(application);

        let error = tester
            .execute(
                php_array!["name" => "gerard"],
                ExecuteOptions {
                    interactive: Some(true),
                    ..ExecuteOptions::default()
                },
            )
            .expect_err("an exception");
        assert!(matches!(error, ConsoleError::InvalidArgument(_)));
        assert_eq!("The route \"gerard\" does not exist.", error.message());
    });
}

#[test]
fn testSortRoutesByPath() {
    test("testSortRoutesByPath", |application| {
        let mut tester = create_command_tester(application);
        let ret = execute(&mut tester, php_array!["--sort" => "path"], None);
        let display = tester.get_display(false).expect("display");

        assert_eq!(0, ret, "Returns 0 in case of success");
        let session_pos = position(&display, "/session ");
        let session_name_pos = position(&display, "/session/{name}");
        let logout_pos = position(&display, "/session_logout");
        let test_pos = position(&display, "/test");
        assert!(session_pos < session_name_pos);
        assert!(session_name_pos < logout_pos);
        assert!(logout_pos < test_pos);
    });
}

#[test]
fn testSortRoutesByName() {
    test("testSortRoutesByName", |application| {
        let mut tester = create_command_tester(application);
        let ret = execute(&mut tester, php_array!["--sort" => "name"], None);
        let display = tester.get_display(false).expect("display");

        assert_eq!(0, ret, "Returns 0 in case of success");
        let logout_pos = position(&display, "routerdebug_session_logout");
        let welcome_pos = position(&display, "routerdebug_session_welcome ");
        let welcome_name_pos = position(&display, "routerdebug_session_welcome_name");
        let test_pos = position(&display, "routerdebug_test");
        assert!(logout_pos < welcome_pos);
        assert!(welcome_pos < welcome_name_pos);
        assert!(welcome_name_pos < test_pos);
    });
}

#[test]
fn testSortRoutesInvalidColumn() {
    test("testSortRoutesInvalidColumn", |application| {
        let mut tester = create_command_tester(application);

        let error = tester
            .execute(php_array!["--sort" => "invalid"], ExecuteOptions::default())
            .expect_err("an exception");
        assert_eq!("InvalidArgumentException", error.class());
        assert!(
            error
                .message()
                .contains("The sort column \"invalid\" is not supported")
        );
    });
}

/// `provideCompletionSuggestions()`.
fn completion_suggestions() -> Vec<(&'static str, Vec<&'static str>, Vec<&'static str>)> {
    vec![
        (
            "option --format",
            vec!["--format", ""],
            vec!["txt", "xml", "json", "md"],
        ),
        (
            "option --sort",
            vec!["--sort", ""],
            vec!["name", "path", "method", "scheme", "host"],
        ),
        (
            "route_name",
            vec![""],
            vec![
                "routerdebug_session_welcome",
                "routerdebug_session_welcome_name",
                "routerdebug_session_logout",
                "routerdebug_test",
            ],
        ),
    ]
}

#[test]
fn testComplete() {
    for (name, input, expected_suggestions) in completion_suggestions() {
        test(&format!("testComplete-{name}"), |application| {
            let tester =
                CommandCompletionTester::new(application.get("debug:router").expect("command"));
            assert_eq!(
                expected_suggestions,
                tester.complete(&input).expect("complete"),
                "{name}"
            );
        });
    }
}

#[test]
fn testShowAliases() {
    for format in ["txt", "xml", "json", "md"] {
        test(&format!("testShowAliases-{format}"), |application| {
            let mut tester = create_command_tester(application);

            assert_eq!(
                0,
                execute(
                    &mut tester,
                    php_array!["--show-aliases" => true, "--format" => format],
                    None
                )
            );
            assert!(
                tester
                    .get_display(false)
                    .expect("display")
                    .contains("my_custom_alias"),
                "{format}"
            );
        });
    }
}

/// The recorder's runs, in its order: the input and `interactive`.
fn recorded_runs() -> Vec<(PhpArray, Option<bool>)> {
    vec![
        (php_array!["--format" => "json"], None),
        (php_array!["--format" => "xml"], None),
        (php_array!["--format" => "md"], None),
        (
            php_array!["name" => "routerdebug_session_welcome", "--format" => "md"],
            None,
        ),
        (
            php_array!["name" => "routerdebug_session_welcome", "--format" => "json"],
            None,
        ),
        (
            php_array!["name" => "routerdebug", "--format" => "json"],
            Some(false),
        ),
        (php_array!["name" => "gerard"], Some(true)),
        (php_array!["--sort" => "path", "--format" => "json"], None),
        (php_array!["--sort" => "name", "--format" => "json"], None),
        (php_array!["--sort" => "invalid"], None),
        (php_array!["--method" => "get", "--format" => "json"], None),
        (
            php_array!["--show-aliases" => true, "--format" => "xml"],
            None,
        ),
        (
            php_array!["--show-aliases" => true, "--format" => "json"],
            None,
        ),
        (
            php_array!["--show-aliases" => true, "--format" => "md"],
            None,
        ),
        (
            php_array!["--show-controllers" => true, "--format" => "yaml"],
            None,
        ),
    ]
}

/// Each run gives PHP's status code and display, or PHP's exception.
#[test]
fn the_runs_are_php_s() {
    let recorded = &data("RouterDebug").expect("recorded")["kernels"]["config.yml"];
    let runs = recorded["commands"]["router"]
        .as_array()
        .expect("runs")
        .clone();
    test("recorded", |application| {
        assert_eq!(runs.len(), recorded_runs().len());
        for ((input, interactive), expected) in recorded_runs().into_iter().zip(runs) {
            let mut tester = create_command_tester(application);
            let actual = match tester.execute(
                input,
                ExecuteOptions {
                    interactive,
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
            assert_eq!(expected, actual);
        }
    });
}

/// The completions are PHP's.
#[test]
fn the_completions_are_php_s() {
    let recorded = &data("RouterDebug").expect("recorded")["kernels"]["config.yml"];
    let expected = recorded["completions"]["debug:router"].clone();
    test("recorded-completions", |application| {
        let tester =
            CommandCompletionTester::new(application.get("debug:router").expect("command"));
        let actual: Vec<Vec<String>> = [vec!["--format", ""], vec!["--sort", ""], vec![""]]
            .iter()
            .map(|input| tester.complete(input).expect("complete"))
            .collect();
        assert_eq!(expected, serde_json::json!(actual));
    });
}
