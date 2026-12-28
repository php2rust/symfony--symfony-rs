//! Port of `Tests/Command/DebugRolesCommandTest.php`.
//!
//! The mocks of `RoleHierarchyInterface` are [`MockHierarchy`]s; the
//! anonymous subclass of `RoleHierarchy` is a [`RoleHierarchy`] that the
//! command gets as an application's own hierarchy.
//!
//! Upstream: symfony/security-bundle Tests/Command/DebugRolesCommandTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_bundle::command::{DebugRolesCommand, DebuggedRoles};
use php2rs_rustfony_security_bundle::debug::DebugRoleHierarchy;
use symfony_console::application::{Application, SharedCommand};
use symfony_console::command::command::SUCCESS;
use symfony_console::env::set_server;
use symfony_console::exception::ConsoleError;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_security_core::role::{RoleHierarchy, RoleHierarchyInterface};

/// `createMock(RoleHierarchyInterface::class)`: `getReachableRoleNames()`
/// gives the roles, or its argument when there are none.
#[derive(Default)]
struct MockHierarchy {
    reachable: Option<Vec<String>>,
    calls: Mutex<Vec<Vec<String>>>,
}

impl RoleHierarchyInterface for MockHierarchy {
    fn get_reachable_role_names(&self, roles: &[String]) -> Vec<String> {
        self.calls.lock().unwrap().push(roles.to_vec());
        self.reachable.clone().unwrap_or_else(|| roles.to_vec())
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

fn map(entries: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    entries
        .iter()
        .map(|(role, children)| ((*role).to_owned(), strings(children)))
        .collect()
}

fn built_in(entries: &[(&str, &[&str])]) -> DebuggedRoles {
    DebuggedRoles::BuiltIn(Arc::new(DebugRoleHierarchy::new(map(entries))))
}

/// `new class([...]) extends RoleHierarchy {}`.
fn subclass(entries: &[(&str, &[&str])]) -> DebuggedRoles {
    DebuggedRoles::Custom(Arc::new(RoleHierarchy::new(map(entries))))
}

fn custom(hierarchy: &Arc<MockHierarchy>) -> DebuggedRoles {
    DebuggedRoles::Custom(Arc::clone(hierarchy) as Arc<dyn RoleHierarchyInterface>)
}

fn create_command_tester(role_hierarchy: DebuggedRoles) -> CommandTester {
    let mut application = Application::default();
    let command = SharedCommand::new(DebugRolesCommand::new(role_hierarchy).command().unwrap());
    application.add_command(command.clone()).unwrap();

    CommandTester::new(command)
}

fn interactive(interactive: bool) -> ExecuteOptions {
    ExecuteOptions {
        interactive: Some(interactive),
        ..ExecuteOptions::default()
    }
}

fn roles(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|&v| Value::from(v))))
}

/// `$_SERVER` of a console that the Symfony CLI started.
fn started_by_the_symfony_cli() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/main.rs");
    set_server("SCRIPT_FILENAME", Some(file));
    set_server(
        "SYMFONY_CLI_CONSOLE_COMMAND",
        Some(r#"["symfony","console"]"#),
    );
    set_server("SYMFONY_CLI_CONSOLE_SCRIPT", Some(file));
}

#[test]
fn testDebugBuiltInRoleHierarchy() {
    started_by_the_symfony_cli();

    let mut tester = create_command_tester(built_in(&[
        ("ROLE_FOO", &["ROLE_BAR"]),
        ("ROLE_BAR", &["ROLE_BAZ"]),
    ]));

    assert_eq!(
        SUCCESS,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap()
    );

    let display = tester.get_display(false).unwrap();
    let expected = "ROLE_FOO:
  - ROLE_BAR
  - ROLE_BAZ

ROLE_BAR:
  - ROLE_BAZ
";
    assert!(display.contains(expected), "{display}");
    let words: Vec<&str> = display
        .lines()
        .map(|line| {
            let line = line.trim_start();
            line.strip_prefix("//").unwrap_or(line)
        })
        .flat_map(str::split_whitespace)
        .collect();
    let display = words.join(" ");
    assert!(
        display.contains("symfony console debug:roles ROLE_USER"),
        "{display}"
    );
}

#[test]
fn testDebugBuiltInHierarchyWithTreeOption() {
    let mut tester = create_command_tester(built_in(&[
        ("ROLE_FOO", &["ROLE_BAR"]),
        ("ROLE_BAR", &["ROLE_BAZ"]),
    ]));

    assert_eq!(
        SUCCESS,
        tester
            .execute(php_array!["--tree" => true], ExecuteOptions::default())
            .unwrap()
    );

    let display = tester.get_display(false).unwrap();
    let expected = "ROLE_FOO
└── ROLE_BAR
    └── ROLE_BAZ

ROLE_BAR
└── ROLE_BAZ
";
    assert!(display.contains(expected), "{display}");
}

#[test]
fn testDebugCustomRoleHierarchy() {
    let role_hierarchy = Arc::new(MockHierarchy {
        reachable: Some(strings(&["ROLE_FOO", "ROLE_BAR"])),
        ..MockHierarchy::default()
    });
    let mut tester = create_command_tester(custom(&role_hierarchy));

    assert_eq!(
        SUCCESS,
        tester
            .execute(
                php_array!["roles" => roles(&["ROLE_FOO"])],
                ExecuteOptions::default()
            )
            .unwrap()
    );

    assert_eq!(
        vec![strings(&["ROLE_FOO"])],
        *role_hierarchy.calls.lock().unwrap()
    );
    let display = tester.get_display(false).unwrap();
    assert!(display.contains(" * ROLE_FOO\n * ROLE_BAR"), "{display}");
}

#[test]
fn testDebugCustomRoleHierarchyWithNoArgumentsAsksInteractively() {
    let role_hierarchy = Arc::new(MockHierarchy::default());
    let mut tester = create_command_tester(custom(&role_hierarchy));

    tester.set_inputs(["ROLE_FOO", ""]);
    assert_eq!(
        SUCCESS,
        tester.execute(PhpArray::new(), interactive(true)).unwrap()
    );

    assert_eq!(
        vec![strings(&["ROLE_FOO"])],
        *role_hierarchy.calls.lock().unwrap()
    );
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("Enter a role to debug")
    );
    assert_eq!(
        roles(&["ROLE_FOO"]),
        tester.get_input().unwrap().get_argument("roles").unwrap()
    );
}

#[test]
fn testOnlyAnEmptyAnswerStopsAskingForRoles() {
    let role_hierarchy = Arc::new(MockHierarchy::default());
    let mut tester = create_command_tester(custom(&role_hierarchy));

    tester.set_inputs(["ROLE_FOO", "0", ""]);
    assert_eq!(
        SUCCESS,
        tester.execute(PhpArray::new(), interactive(true)).unwrap()
    );

    assert_eq!(
        vec![strings(&["ROLE_FOO", "0"])],
        *role_hierarchy.calls.lock().unwrap()
    );
    assert_eq!(
        roles(&["ROLE_FOO", "0"]),
        tester.get_input().unwrap().get_argument("roles").unwrap()
    );
}

/// The command does not run without a role.
fn assert_requires_roles(mut tester: CommandTester) {
    let error = tester
        .execute(PhpArray::new(), interactive(false))
        .unwrap_err();

    assert!(matches!(error, ConsoleError::Runtime(_)), "{error:?}");
    assert_eq!(
        "Not enough arguments (missing: \"roles\").",
        error.message()
    );
}

#[test]
fn testDebugCustomRoleHierarchyRequiresRoleArgument() {
    assert_requires_roles(create_command_tester(custom(&Arc::default())));
}

#[test]
fn testDebugCustomRoleHierarchyIgnoresTreeOption() {
    let role_hierarchy = Arc::new(MockHierarchy::default());
    let mut tester = create_command_tester(custom(&role_hierarchy));

    assert_eq!(
        SUCCESS,
        tester
            .execute(
                php_array!["roles" => roles(&["ROLE_FOO"]), "--tree" => true],
                ExecuteOptions::default()
            )
            .unwrap()
    );

    assert_eq!(
        vec![strings(&["ROLE_FOO"])],
        *role_hierarchy.calls.lock().unwrap()
    );
    assert_eq!(
        Value::Null,
        tester.get_input().unwrap().get_option("tree").unwrap()
    );
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("Ignoring option \"--tree\""), "{display}");
}

#[test]
fn testDumpBuiltInRoleHierarchyAsMermaid() {
    let mut tester = create_command_tester(built_in(&[
        ("ROLE_ADMIN", &["ROLE_USER"]),
        ("ROLE_SUPER_ADMIN", &["ROLE_ADMIN"]),
    ]));

    assert_eq!(
        SUCCESS,
        tester
            .execute(
                php_array!["--format" => "mermaid", "--direction" => "LR"],
                ExecuteOptions::default()
            )
            .unwrap()
    );

    assert_eq!(
        "graph LR
    ROLE_ADMIN
    ROLE_USER
    ROLE_SUPER_ADMIN
    ROLE_ADMIN --> ROLE_USER
    ROLE_SUPER_ADMIN --> ROLE_ADMIN
",
        tester.get_display(false).unwrap()
    );
}

#[test]
fn testMermaidFormatDumpsTheWholeHierarchy() {
    let mut tester = create_command_tester(built_in(&[("ROLE_ADMIN", &["ROLE_USER"])]));

    assert_eq!(
        1,
        tester
            .execute(
                php_array!["roles" => roles(&["ROLE_ADMIN"]), "--format" => "mermaid"],
                ExecuteOptions::default()
            )
            .unwrap()
    );
    let display = tester.get_display(false).unwrap();
    assert!(
        display.contains("The \"mermaid\" format dumps the whole role hierarchy"),
        "{display}"
    );
}

#[test]
fn testDumpRoleHierarchySubclassAsMermaid() {
    let mut tester = create_command_tester(subclass(&[("ROLE_ADMIN", &["ROLE_USER"])]));

    assert_eq!(
        SUCCESS,
        tester
            .execute(php_array!["--format" => "mermaid"], interactive(false))
            .unwrap()
    );
    let display = tester.get_display(false).unwrap();
    assert!(display.contains("ROLE_ADMIN --> ROLE_USER"), "{display}");
}

#[test]
fn testRoleHierarchySubclassRequiresRoleArgumentWithTheTxtFormat() {
    assert_requires_roles(create_command_tester(subclass(&[(
        "ROLE_ADMIN",
        &["ROLE_USER"],
    )])));
}

#[test]
fn testMermaidFormatRequiresTheBuiltInRoleHierarchy() {
    let mut tester = create_command_tester(custom(&Arc::default()));

    let error = tester
        .execute(php_array!["--format" => "mermaid"], interactive(false))
        .unwrap_err();

    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert_eq!(
        "The \"mermaid\" format requires the role hierarchy to extend \"Symfony\\Component\\Security\\Core\\Role\\RoleHierarchy\".",
        error.message()
    );
}

#[test]
fn testInvalidFormat() {
    let mut tester = create_command_tester(built_in(&[]));

    let error = tester
        .execute(php_array!["--format" => "json"], ExecuteOptions::default())
        .unwrap_err();

    assert!(matches!(error, ConsoleError::InvalidOption(_)), "{error:?}");
    assert!(
        error
            .message()
            .contains("Supported formats are \"txt\", \"mermaid\"."),
        "{error:?}"
    );
}
