//! Port of `Tests/Command/SecurityRoleHierarchyDumpCommandTest.php`.
//!
//! Upstream: symfony/security-bundle Tests/Command/SecurityRoleHierarchyDumpCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_security_bundle::command::SecurityRoleHierarchyDumpCommand;
use symfony_console::command::command::{FAILURE, SUCCESS};
use symfony_console::env::set_server;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};
use symfony_security_core::role::RoleHierarchy;

fn hierarchy(entries: &[(&str, &[&str])]) -> RoleHierarchy {
    RoleHierarchy::new(
        entries
            .iter()
            .map(|(role, children)| {
                (
                    (*role).to_owned(),
                    children.iter().map(|&c| c.to_owned()).collect(),
                )
            })
            .collect(),
    )
}

fn tester(role_hierarchy: RoleHierarchy) -> CommandTester {
    let command = SecurityRoleHierarchyDumpCommand::new(Arc::new(role_hierarchy));
    CommandTester::new(command.command().unwrap())
}

fn direction(value: &str) -> PhpArray {
    let mut input = PhpArray::new();
    input.insert("--direction", Value::from(value));
    input
}

#[test]
fn testExecuteWithRoleHierarchy() {
    let hierarchy = hierarchy(&[
        ("ROLE_ADMIN", &["ROLE_USER"]),
        ("ROLE_SUPER_ADMIN", &["ROLE_ADMIN", "ROLE_USER"]),
    ]);

    let mut command_tester = tester(hierarchy);

    command_tester.set_capture_stderr_separately(true);
    let exit_code = command_tester
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap();

    assert_eq!(SUCCESS, exit_code);
    let output = command_tester.get_display(false).unwrap();
    let expected_output = "graph TB
    ROLE_ADMIN
    ROLE_USER
    ROLE_SUPER_ADMIN
    ROLE_ADMIN --> ROLE_USER
    ROLE_SUPER_ADMIN --> ROLE_ADMIN
    ROLE_SUPER_ADMIN --> ROLE_USER
";

    assert_eq!(expected_output, output);
}

#[test]
fn testExecuteWithCustomDirection() {
    let hierarchy = hierarchy(&[("ROLE_ADMIN", &["ROLE_USER"])]);

    let mut command_tester = tester(hierarchy);

    let exit_code = command_tester
        .execute(direction("BT"), ExecuteOptions::default())
        .unwrap();

    assert_eq!(SUCCESS, exit_code);
    let output = command_tester.get_display(false).unwrap();
    assert!(output.contains("graph BT"));
}

#[test]
fn testExecuteWithInvalidDirection() {
    let hierarchy = hierarchy(&[("ROLE_ADMIN", &["ROLE_USER"])]);

    let mut command_tester = tester(hierarchy);

    let exit_code = command_tester
        .execute(direction("INVALID"), ExecuteOptions::default())
        .unwrap();

    assert_eq!(FAILURE, exit_code);
    assert!(
        command_tester
            .get_display(false)
            .unwrap()
            .contains("Invalid direction")
    );
}

#[test]
fn testCommandIsDeprecated() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/main.rs");
    set_server("SCRIPT_FILENAME", Some(file));
    set_server(
        "SYMFONY_CLI_CONSOLE_COMMAND",
        Some(r#"["symfony","console"]"#),
    );
    set_server("SYMFONY_CLI_CONSOLE_SCRIPT", Some(file));

    let mut command_tester = tester(hierarchy(&[("ROLE_ADMIN", &["ROLE_USER"])]));
    command_tester.set_capture_stderr_separately(true);
    let (result, deprecations) = symfony_deprecation_contracts::collect(|| {
        command_tester.execute(PhpArray::new(), ExecuteOptions::default())
    });
    result.unwrap();

    let messages: Vec<String> = deprecations
        .iter()
        .map(|seen| String::from_utf8_lossy(&seen.message).into_owned())
        .collect();
    assert_eq!(
        vec![
            "Since symfony/security-bundle 8.2: The \"debug:security:role-hierarchy\" command is deprecated, use \"debug:roles --format=mermaid\" instead."
        ],
        messages
    );
    let error_output = command_tester.get_error_output(false).unwrap();
    let error_output = error_output
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        error_output.contains("use \"symfony console debug:roles --format=mermaid\" instead"),
        "{error_output}"
    );
}
