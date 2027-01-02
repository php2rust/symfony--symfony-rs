//! The tests of the `secrets:*` commands, and what they share: a vault
//! directory per test (`sys_get_temp_dir().'/sf_secrets/...'`) and
//! PHPUnit's stub of `AbstractVault`.
//!
//! Upstream: none

mod secrets_decrypt_to_local_command_test;
mod secrets_encrypt_from_local_command_test;
mod secrets_generate_keys_command_test;
mod secrets_list_command_test;
mod secrets_remove_command_test;
mod secrets_reveal_command_test;
mod secrets_set_command_test;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::value::Thrown;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_framework_bundle::command::Vault;
use php2rs_rustfony_framework_bundle::secrets::{AbstractVault, DotenvVault, SodiumVault};
use symfony_dotenv::Globals;

/// A vault directory, per test (the tests run in parallel), removed on
/// drop; its last component is `name`.
pub struct SecretsDir(PathBuf);

impl SecretsDir {
    pub fn new(test: &str, name: &str) -> Self {
        let dir = std::env::temp_dir()
            .join(format!("sf_secrets-{}-{test}", std::process::id()))
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        Self(dir)
    }

    /// The directory, with a trailing `/` as the tests write it.
    pub fn path(&self) -> String {
        format!("{}/", self.0.to_string_lossy().replace('\\', "/"))
    }

    /// `$this->secretsDir.'/'.$name`.
    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// `new SodiumVault($dir)`.
    pub fn vault(&self) -> SodiumVault {
        SodiumVault::new(&self.path(), Value::Null, None)
    }
}

impl Drop for SecretsDir {
    fn drop(&mut self) {
        if let Some(parent) = self.0.parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }
}

/// A vault as a command holds it.
pub fn shared(vault: impl AbstractVault + 'static) -> Vault {
    Arc::new(vault)
}

/// `new DotenvVault('/not/a/path')` with `$_ENV = $env`.
pub fn dotenv_vault(env: PhpArray) -> Vault {
    let mut globals = Globals::new();
    globals.env = env;
    shared(DotenvVault::new(
        "/not/a/path",
        Arc::new(Mutex::new(globals)),
    ))
}

/// `$this->createStub(AbstractVault::class)`, with `list()` answering
/// `list` and `remove()` whether the name is in it: every other method
/// gives its type's default.
#[derive(Debug, Default)]
pub struct StubVault {
    pub list: PhpArray,
    /// The calls of `seal()` and `remove()`: the method and the name.
    pub calls: Arc<Mutex<Vec<(&'static str, String)>>>,
}

impl StubVault {
    pub fn listing(list: PhpArray) -> Self {
        Self {
            list,
            ..Self::default()
        }
    }

    fn called(&self, method: &'static str, name: &str) {
        let mut calls = self.calls.lock().unwrap();
        calls.push((method, name.to_owned()));
    }
}

impl AbstractVault for StubVault {
    fn get_last_message(&self) -> Option<String> {
        None
    }

    fn set_last_message(&self, _message: Option<String>) {}

    fn generate_keys(&self, _override_keys: bool) -> Result<bool, Thrown> {
        Ok(false)
    }

    fn seal(&self, name: &str, _value: &[u8]) -> Result<(), Thrown> {
        self.called("seal", name);
        Ok(())
    }

    fn reveal(&self, _name: &str) -> Result<Option<PhpString>, Thrown> {
        Ok(None)
    }

    fn remove(&self, name: &str) -> Result<bool, Thrown> {
        self.called("remove", name);
        Ok(self.list.contains_key(&Key::from(name)))
    }

    fn list(&self, _reveal: bool) -> Result<PhpArray, Thrown> {
        Ok(self.list.clone())
    }

    fn rotate(&self, _secrets: &PhpArray) -> Result<bool, Thrown> {
        Ok(false)
    }
}

/// `['A' => null, ...]` of names.
pub fn names(names: &[&str]) -> PhpArray {
    let mut array = PhpArray::new();
    for name in names {
        array.insert(*name, Value::Null);
    }
    array
}
