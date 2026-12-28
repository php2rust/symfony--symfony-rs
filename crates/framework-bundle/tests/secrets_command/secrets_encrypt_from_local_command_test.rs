//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\SecretsEncryptFromLocalCommandTest.php.
//!
//! Upstream: symfony/framework-bundle Tests/Command/SecretsEncryptFromLocalCommandTest.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString};
use php2rs_rustfony_framework_bundle::command::secrets_encrypt_from_local_command::SecretsEncryptFromLocalCommand;
use php2rs_rustfony_framework_bundle::secrets::{AbstractVault, SodiumVault};
use symfony_console::tester::command_tester::{CommandTester, ExecuteOptions};

use super::{SecretsDir, StubVault, shared};

/// `setUp()`: the two vault directories, and their vaults with keys.
fn vaults(test: &str) -> (SecretsDir, SecretsDir, SodiumVault, SodiumVault) {
    let vault_dir = SecretsDir::new(test, "vault");
    let local_vault_dir = SecretsDir::new(test, "local");

    let vault = vault_dir.vault();
    vault.generate_keys(false).unwrap();

    let local_vault = local_vault_dir.vault();
    local_vault.generate_keys(false).unwrap();

    (vault_dir, local_vault_dir, vault, local_vault)
}

fn execute(vault: &SodiumVault, local_vault: &SodiumVault) -> i64 {
    let command = SecretsEncryptFromLocalCommand::command(
        shared(vault.clone()),
        Some(shared(local_vault.clone())),
    )
    .unwrap();
    CommandTester::new(command)
        .execute(PhpArray::new(), ExecuteOptions::default())
        .unwrap()
}

#[test]
fn testFailsWhenLocalVaultIsDisabled() {
    let command =
        SecretsEncryptFromLocalCommand::command(shared(StubVault::default()), None).unwrap();
    let mut tester = CommandTester::new(command);

    assert_eq!(
        1,
        tester
            .execute(PhpArray::new(), ExecuteOptions::default())
            .unwrap()
    );
    assert!(
        tester
            .get_display(false)
            .unwrap()
            .contains("The local vault is disabled.")
    );
}

#[test]
fn testEncryptsLocalOverrides() {
    let (_vault_dir, _local_dir, vault, local_vault) = vaults("encrypt_overrides");

    vault.seal("MY_SECRET", b"prod-value").unwrap();
    local_vault.seal("MY_SECRET", b"local-value").unwrap();

    assert_eq!(0, execute(&vault, &local_vault));

    assert_eq!(
        Some(PhpString::from("local-value")),
        vault.reveal("MY_SECRET").unwrap()
    );
}

#[test]
fn testDoesNotSealIfSameValue() {
    let (_vault_dir, _local_dir, vault, local_vault) = vaults("encrypt_same");

    vault.seal("SHARED_SECRET", b"same-value").unwrap();
    local_vault.seal("SHARED_SECRET", b"same-value").unwrap();

    assert_eq!(0, execute(&vault, &local_vault));

    assert_eq!(
        Some(PhpString::from("same-value")),
        vault.reveal("SHARED_SECRET").unwrap()
    );
}

#[test]
fn testStillSucceedsIfLocalSecretIsMissing() {
    let (_vault_dir, _local_dir, vault, local_vault) = vaults("encrypt_missing");

    vault.seal("MISSING_IN_LOCAL", b"prod-only").unwrap();

    assert_eq!(0, execute(&vault, &local_vault));
    assert_eq!(
        Some(PhpString::from("prod-only")),
        vault.reveal("MISSING_IN_LOCAL").unwrap()
    );
}
