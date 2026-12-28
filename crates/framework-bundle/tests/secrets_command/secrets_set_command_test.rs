//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SecretsSetCommandTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Command/SecretsSetCommandTest.php

use php2rs_rustfony_framework_bundle::command::secrets_set_command::SecretsSetCommand;
use rstest::rstest;
use symfony_console::completion::suggestion::PathSuggestion;
use symfony_console::tester::command_completion_tester::CommandCompletionTester;

use super::{StubVault, names, shared};
use crate::command_mocks::path_suggestion;

#[rstest]
#[case::name(&[""], &["SECRET", "OTHER_SECRET"])]
#[case::local_name_with_local_vault(&["--local", ""], &["SECRET", "OTHER_SECRET"])]
fn testComplete(#[case] input: &[&str], #[case] expected_suggestions: &[&str]) {
    let vault = shared(StubVault::listing(names(&["SECRET", "OTHER_SECRET"])));
    let local_vault = shared(StubVault::default());
    let command = SecretsSetCommand::command(vault, Some(local_vault)).unwrap();
    let tester = CommandCompletionTester::new(command);
    let suggestions = tester.complete(input).unwrap();
    assert_eq!(expected_suggestions, suggestions);
}

#[test]
fn testCompleteFile() {
    let mut command = SecretsSetCommand::command(
        shared(StubVault::default()),
        Some(shared(StubVault::default())),
    )
    .unwrap();

    assert_eq!(
        Some(PathSuggestion::Paths),
        path_suggestion(&mut command, &["secrets:set", "SECRET"], 2)
    );
}
