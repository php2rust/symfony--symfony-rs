//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SecretsRevealCommandTest.php.
//! `$_ENV` is the `DotenvVault`'s own globals (`#[BackupGlobals]`).
//!
//! Upstream: symfony/framework-bundle Tests/Command/SecretsRevealCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::command::Vault;
use php2rs_rustfony_framework_bundle::command::secrets_reveal_command::SecretsRevealCommand;
use symfony_console::command::command::{INVALID, SUCCESS};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::{StubVault, dotenv_vault, shared};

fn tester(list: PhpArray, local_vault: Option<Vault>) -> CommandTester {
    CommandTester::new(
        SecretsRevealCommand::command(shared(StubVault::listing(list)), local_vault).unwrap(),
    )
}

fn execute(tester: &mut CommandTester, name: &str) -> i64 {
    tester
        .execute(php_array!["name" => name], ExecuteOptions::default())
        .unwrap()
}

fn display(tester: &mut CommandTester) -> String {
    tester.get_display(true).unwrap().trim().to_owned()
}

#[test]
fn testExecute() {
    let mut tester = tester(php_array!["secretKey" => "secretValue"], None);
    assert_eq!(SUCCESS, execute(&mut tester, "secretKey"));

    assert_eq!("secretValue", display(&mut tester));
}

#[test]
fn testInvalidName() {
    let mut tester = tester(php_array!["secretKey" => "secretValue"], None);
    assert_eq!(INVALID, execute(&mut tester, "undefinedKey"));

    assert!(display(&mut tester).contains("The secret \"undefinedKey\" does not exist."));
}

#[test]
fn testFailedDecrypt() {
    let mut tester = tester(php_array!["secretKey" => Value::Null], None);
    assert_eq!(INVALID, execute(&mut tester, "secretKey"));

    assert!(display(&mut tester).contains("The secret \"secretKey\" could not be decrypted."));
}

#[test]
fn testLocalVaultOverride() {
    let local_vault = dotenv_vault(php_array!["secretKey" => "newSecretValue"]);
    let mut tester = tester(php_array!["secretKey" => "secretValue"], Some(local_vault));
    assert_eq!(SUCCESS, execute(&mut tester, "secretKey"));

    assert_eq!("newSecretValue", display(&mut tester));
}

#[test]
fn testOnlyLocalVaultContainsName() {
    let local_vault = dotenv_vault(php_array!["secretKey" => "secretValue"]);
    let mut tester = tester(php_array!["otherKey" => "secretValue"], Some(local_vault));
    assert_eq!(SUCCESS, execute(&mut tester, "secretKey"));

    assert_eq!("secretValue", display(&mut tester));
}

#[test]
fn testExecuteKeepsTextThatLooksLikeStyleTags() {
    let mut tester = tester(php_array!["secretKey" => r"<info>a</info>\<b"], None);
    assert_eq!(SUCCESS, execute(&mut tester, "secretKey"));

    assert_eq!(r"<info>a</info>\<b", display(&mut tester));
}
