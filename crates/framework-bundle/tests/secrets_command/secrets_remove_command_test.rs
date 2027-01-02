//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SecretsRemoveCommandTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Command/SecretsRemoveCommandTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_framework_bundle::command::secrets_remove_command::SecretsRemoveCommand;
use rstest::rstest;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::{StubVault, names, shared};

#[rstest]
#[case::name(true, &[""], &["SECRET", "OTHER_SECRET"])]
#[case::local_name_with_local_vault(true, &["--local", ""], &["SECRET"])]
#[case::local_name_without_local_vault(false, &["--local", ""], &[])]
fn testComplete(
    #[case] with_local_vault: bool,
    #[case] input: &[&str],
    #[case] expected_suggestions: &[&str],
) {
    let vault = shared(StubVault::listing(names(&["SECRET", "OTHER_SECRET"])));
    let local_vault = with_local_vault.then(|| shared(StubVault::listing(names(&["SECRET"]))));
    let command = SecretsRemoveCommand::command(vault, local_vault).unwrap();
    let tester = CommandCompletionTester::new(command);
    let suggestions = tester.complete(input).unwrap();
    assert_eq!(expected_suggestions, suggestions);
}

#[test]
fn testExecuteWhenLocalVaultIsDisabled() {
    let vault = StubVault::listing(names(&["SECRET"]));
    let calls = Arc::clone(&vault.calls);

    let mut tester =
        CommandTester::new(SecretsRemoveCommand::command(shared(vault), None).unwrap());

    assert_eq!(
        0,
        tester
            .execute(php_array!["name" => "SECRET"], ExecuteOptions::default())
            .unwrap()
    );
    assert_eq!(
        vec![("remove", "SECRET".to_owned())],
        *calls.lock().unwrap()
    );
}
