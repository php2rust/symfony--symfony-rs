//! Port of Symfony\Bundle\FrameworkBundle\Tests\Secrets\SodiumVaultTest.php:
//! testEmptySecretEnvVar. The other tests need libsodium's sealed boxes
//! (`generateKeys()`, `seal()`), not ported yet. Two more tests pin the
//! derived secret env var of a key and the empty list of a vault without
//! files.
//!
//! Upstream: symfony/framework-bundle Tests/Secrets/SodiumVaultTest.php

use php_value::{PhpArray, Value};
use symfony_framework_bundle::secrets::SodiumVault;
use symfony_string::lazy_string::{Callable, LazyString, Returned};

/// `sys_get_temp_dir().'/sf_secrets/test/'`, per test (the tests run in
/// parallel), removed by `setUp()` and `tearDown()`.
struct SecretsDir(std::path::PathBuf);

impl SecretsDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir()
            .join(format!("sf_secrets-{}-{name}", std::process::id()))
            .join("test");
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    fn path(&self) -> String {
        format!("{}/", self.0.to_string_lossy().replace('\\', "/"))
    }
}

impl Drop for SecretsDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `$envVars['MY_SECRET'] = (string) $envVars['MY_SECRET']`.
fn cast_my_secret(mut env_vars: PhpArray) -> PhpArray {
    let key = php_value::Key::from("MY_SECRET");
    let value = match env_vars.get(&key) {
        Some(Value::Object(object)) => match object.call_method("__toString", &[]) {
            Some(Ok(Value::String(s))) => s,
            other => panic!("(string) failed: {other:?}"),
        },
        other => panic!("not a LazyString: {other:?}"),
    };
    env_vars.insert(key, Value::String(value));
    env_vars
}

fn my_secret(value: &str) -> PhpArray {
    let mut expected = PhpArray::new();
    expected.insert("MY_SECRET", Value::from(value));
    expected
}

#[test]
fn testEmptySecretEnvVar() {
    let dir = SecretsDir::new("empty");

    let vault = SodiumVault::new(&dir.path(), Value::from(""), Some("MY_SECRET".to_owned()));
    let env_vars = cast_my_secret(vault.load_env_vars().unwrap());
    assert_eq!(env_vars, my_secret(""));

    let key = LazyString::from_callable(
        Callable::new("{closure}", |_: &[Value]| Ok(Returned::from(""))),
        Vec::new(),
    );
    let vault = SodiumVault::new(
        &dir.path(),
        Value::new_object(key),
        Some("MY_SECRET".to_owned()),
    );
    let env_vars = cast_my_secret(vault.load_env_vars().unwrap());
    assert_eq!(env_vars, my_secret(""));
}

#[test]
fn the_derived_secret_env_var_is_the_base64_sha256_of_the_key() {
    let dir = SecretsDir::new("derived");

    let vault = SodiumVault::new(
        &dir.path(),
        Value::from("abc"),
        Some("MY_SECRET".to_owned()),
    );
    let env_vars = cast_my_secret(vault.load_env_vars().unwrap());

    // base64_encode(hash('sha256', 'abc', true))
    assert_eq!(
        env_vars,
        my_secret("ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=")
    );
}

#[test]
fn a_vault_without_files_lists_no_secret() {
    let dir = SecretsDir::new("none");

    let vault = SodiumVault::new(&dir.path(), Value::Null, None);

    assert_eq!(vault.list(true).unwrap(), PhpArray::new());
    assert_eq!(vault.load_env_vars().unwrap(), PhpArray::new());
    assert_eq!(vault.get_last_message(), None);
}
