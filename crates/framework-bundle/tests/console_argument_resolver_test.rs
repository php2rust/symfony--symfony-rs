//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ConsoleArgumentResolverTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ConsoleArgumentResolver` test case (`functional_app`; the fixtures in
//! `functional_console_commands`). Each run's status and display are
//! also compared with PHP's (`data/functional/ConsoleArgumentResolver.json`,
//! with the date of the recording made today's).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ConsoleArgumentResolverTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::console::Application;
use serde_json::Value as Json;
use symfony_console::tester::application_tester::{ApplicationTester, RunOptions};

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConsoleArgumentResolverTest";

/// `setUp()`, then the test with `new ApplicationTester($application)` of
/// `new Application(static::$kernel)` without auto exit.
fn test(name: &str, body: impl FnOnce(&mut Runs)) {
    with_test_case(CLASS, name, |case: &Case| {
        let kernel = case
            .boot_kernel(&php_array![
                "test_case" => "ConsoleArgumentResolver",
                "root_config" => "config.yml",
            ])
            .expect("bootKernel");
        let mut application = Application::new(kernel).expect("new Application");
        application.set_auto_exit(false);
        let mut runs = Runs {
            tester: ApplicationTester::new(application.into_base()),
            recorded: data("ConsoleArgumentResolver").expect("recorded")["kernels"]["config.yml"]
                ["application_runs"][name]
                .as_array()
                .expect("the test's runs")
                .clone(),
            next: 0,
        };
        body(&mut runs);
        assert_eq!(runs.recorded.len(), runs.next, "the recorded runs");
    });
}

/// The test's tester and PHP's runs of it.
struct Runs {
    tester: ApplicationTester,
    recorded: Vec<Json>,
    next: usize,
}

impl Runs {
    /// `$tester->run($input)` and `$tester->assertCommandIsSuccessful()`,
    /// checked against PHP's run; gives the display.
    fn run(&mut self, input: &[(&str, &str)]) -> String {
        let (status, display) = self.run_any(input);
        // assertCommandIsSuccessful()
        assert_eq!(0, status, "the command is successful");
        display
    }

    /// `$tester->run($input)`, checked against PHP's run; gives the
    /// status code and the display.
    fn run_any(&mut self, input: &[(&str, &str)]) -> (i64, String) {
        let recorded = self.recorded[self.next].clone();
        self.next += 1;
        let mut parameters = PhpArray::new();
        for (key, value) in input {
            assert_eq!(recorded["input"][key], *value, "the recorded input");
            parameters.insert(*key, Value::from(*value));
        }
        let status = self
            .tester
            .run(parameters, RunOptions::default())
            .expect("run");
        let display = self.tester.get_display(false).expect("display");
        let today = symfony_clock::php::DateTimeImmutable::now().format("Y-m-d");
        let expected = recorded["display"]
            .as_str()
            .expect("display")
            .replace(recorded["date"].as_str().expect("date"), &today);
        assert_eq!(recorded["status"], status, "status");
        assert_eq!(expected, display, "display");
        (status, display)
    }
}

#[test]
fn testCustomArgumentResolver() {
    test("testCustomArgumentResolver", |runs| {
        let output = runs.run(&[
            ("command", "app:custom-type"),
            ("name", "test-value"),
            ("count", "10"),
            ("status", "inactive"),
            ("--format", "xml"),
        ]);

        let today = symfony_clock::php::DateTimeImmutable::now().format("Y-m-d");
        assert!(output.contains("CustomType value: resolved:test-value"));
        assert!(output.contains("Name: test-value"));
        assert!(output.contains("Count: 10"));
        assert!(output.contains("Status: inactive"));
        assert!(output.contains(&format!("Date: {today}")));
        assert!(output.contains("Service: Service injected!"));
        assert!(output.contains("Format: xml"));
        assert!(output.contains("CustomOption: option:xml"));
    });
}

#[test]
fn testAdvancedFeatures() {
    test("testAdvancedFeatures", |runs| {
        let output = runs.run(&[("command", "app:advanced"), ("name", "test-advanced")]);

        assert!(output.contains("Autowired: Service injected!"));
        assert!(output.contains("Environment:"));
        assert!(output.contains("Targeted: Service injected!"));
        assert!(output.contains("Regular: Service injected!"));
        assert!(output.contains("Name: test-advanced"));
    });
}

#[test]
fn testValueResolverAutoconfiguration() {
    test("testValueResolverAutoconfiguration", |runs| {
        // Test auto-tagged value resolver (implements ValueResolverInterface)
        let output = runs.run(&[
            ("command", "app:resolver-test"),
            ("scenario", "auto-tagged"),
        ]);
        assert!(output.contains("Auto-tagged: auto-tagged-value"));

        // Test targeted value resolver (#[AsTargetedValueResolver])
        let output = runs.run(&[("command", "app:resolver-test"), ("scenario", "targeted")]);
        assert!(output.contains("Targeted: targeted-value"));
    });
}

#[test]
fn testValidatedMapInputWithValidData() {
    test("testValidatedMapInputWithValidData", |runs| {
        let output = runs.run(&[
            ("command", "app:validated-input"),
            ("name", "John"),
            ("--email", "john@example.com"),
        ]);

        assert!(output.contains("Name: John"));
        assert!(output.contains("Email: john@example.com"));
    });
}

#[test]
fn testValidatedMapInputWithInvalidData() {
    test("testValidatedMapInputWithInvalidData", |runs| {
        let (status, output) = runs.run_any(&[
            ("command", "app:validated-input"),
            ("name", ""),
            ("--email", "not-an-email"),
        ]);

        assert_ne!(0, status);
        assert!(output.contains("name:"));
        assert!(output.contains("email:"));
    });
}
