//! Port of Symfony\Bundle\FrameworkBundle\Tests\Secrets\DotenvVaultTest.php.
//! `$_ENV` and `$_SERVER` are the vault's globals, which `Dotenv::load()`
//! fills.
//!
//! Upstream: symfony/framework-bundle Tests/Secrets/DotenvVaultTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_framework_bundle::secrets::{AbstractVault, DotenvVault};
use symfony_dotenv::{Dotenv, Globals};

/// `sys_get_temp_dir().'/sf_secrets.env.test'`, per test (the tests run
/// in parallel), removed by `setUp()` and `tearDown()`.
struct EnvFile(std::path::PathBuf);

impl EnvFile {
    fn new(name: &str) -> Self {
        let file =
            std::env::temp_dir().join(format!("sf_secrets-{}-{name}.env.test", std::process::id()));
        let _ = std::fs::remove_file(&file);
        Self(file)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for EnvFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `unset($_SERVER['foo'], $_ENV['foo']); (new Dotenv())->load($envFile)`.
fn reload(globals: &Arc<Mutex<Globals>>, env_file: &EnvFile) {
    let mut globals = globals.lock().unwrap();
    globals.server.remove(&Key::from("foo"));
    globals.env.remove(&Key::from("foo"));
    Dotenv::new()
        .load(&mut globals, &[&env_file.path()])
        .unwrap();
}

/// `array_intersect_key($list, ['foo' => 123])`.
fn only_foo(list: &PhpArray) -> PhpArray {
    let mut kept = PhpArray::new();
    if let Some(value) = list.get(&Key::from("foo")) {
        kept.insert(Key::from("foo"), value.clone());
    }
    kept
}

/// `['foo' => $value]`.
fn foo_is(value: Value) -> PhpArray {
    let mut array = PhpArray::new();
    array.insert(Key::from("foo"), value);
    array
}

#[test]
fn testGenerateKeys() {
    let env_file = EnvFile::new("generate");
    let vault = DotenvVault::new(&env_file.path(), Arc::new(Mutex::new(Globals::new())));

    assert!(!vault.generate_keys(false).unwrap());
    assert_eq!(
        Some("The dotenv vault doesn't encrypt secrets thus doesn't need keys.".to_owned()),
        vault.get_last_message()
    );
}

#[test]
fn testEncryptAndDecrypt() {
    let env_file = EnvFile::new("encrypt");
    let globals = Arc::new(Mutex::new(Globals::new()));
    let vault = DotenvVault::new(&env_file.path(), Arc::clone(&globals));

    let plain = "plain\ntext";

    vault.seal("foo", plain.as_bytes()).unwrap();

    reload(&globals, &env_file);

    let decrypted = vault.reveal("foo").unwrap();
    assert_eq!(Some(PhpString::from(plain)), decrypted);

    assert_eq!(foo_is(Value::Null), only_foo(&vault.list(false).unwrap()));
    assert_eq!(
        foo_is(Value::from(plain)),
        only_foo(&vault.list(true).unwrap())
    );

    assert!(vault.remove("foo").unwrap());
    assert!(!vault.remove("foo").unwrap());

    reload(&globals, &env_file);

    assert!(!vault.list(false).unwrap().contains_key(&Key::from("foo")));
}

#[test]
fn testSealOverwritesValueContainingBackReference() {
    let env_file = EnvFile::new("back_reference");
    let globals = Arc::new(Mutex::new(Globals::new()));
    let vault = DotenvVault::new(&env_file.path(), Arc::clone(&globals));

    vault.seal("foo", b"old").unwrap();
    vault.seal("foo", b"abc$0xyz").unwrap();

    reload(&globals, &env_file);

    assert_eq!(
        Some(PhpString::from("abc$0xyz")),
        vault.reveal("foo").unwrap()
    );
}

#[test]
fn testSealTellsWhetherTheSecretWasAddedOrUpdated() {
    let env_file = EnvFile::new("added-or-updated");
    let vault = DotenvVault::new(&env_file.path(), Arc::new(Mutex::new(Globals::new())));

    vault.seal("foo", b"old").unwrap();
    let message = vault.get_last_message().unwrap();
    assert!(
        message.starts_with("Secret \"foo\" added in \""),
        "{message}"
    );

    vault.seal("foo", b"new").unwrap();
    let message = vault.get_last_message().unwrap();
    assert!(
        message.starts_with("Secret \"foo\" updated in \""),
        "{message}"
    );
}
