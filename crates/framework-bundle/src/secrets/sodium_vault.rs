//! Port of Symfony\Bundle\FrameworkBundle\Secrets\SodiumVault.php: the
//! secrets vault of a project, as its env var loader reads it.
//!
//! Ported: the constructor, `getLastMessage()`, `list()` of a vault
//! without a `list.php` file, and `loadEnvVars()` (each listed secret, and
//! the derived secret env var as a `LazyString`). Not ported yet: reading
//! `list.php` and the key and secret files (PHP files, refused with a
//! `LogicException`), and what needs libsodium's sealed boxes
//! (`generateKeys()`, `seal()`, `reveal()`, `remove()`, `rotate()`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Secrets/SodiumVault.php

use std::sync::{Mutex, PoisonError};

use php_value::value::{PhpObject, Thrown};
use php_value::{PhpArray, PhpString, Value};
use sha2::{Digest as _, Sha256};
use symfony_string::lazy_string::{Callable, LazyString, Returned};

use super::ABSTRACT_VAULT;

/// `EnvVarLoaderInterface::class`.
pub(super) const ENV_VAR_LOADER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\EnvVarLoaderInterface";

/// `class SodiumVault extends AbstractVault implements EnvVarLoaderInterface`.
#[derive(Debug)]
pub struct SodiumVault {
    /// `$decryptionKey`: a string, a `\Stringable` object or null.
    decryption_key: Value,
    path_prefix: String,
    derived_secret_env_var: Option<String>,
    /// `AbstractVault::$lastMessage`.
    last_message: Mutex<Option<String>>,
}

impl SodiumVault {
    /// `SodiumVault::class`.
    pub const CLASS: &'static str = "Symfony\\Bundle\\FrameworkBundle\\Secrets\\SodiumVault";

    /// `new SodiumVault($secretsDir, $decryptionKey, $derivedSecretEnvVar)`.
    pub fn new(
        secrets_dir: &str,
        decryption_key: Value,
        derived_secret_env_var: Option<String>,
    ) -> Self {
        let separator = std::path::MAIN_SEPARATOR;
        let dir = secrets_dir.replace('/', &separator.to_string());
        let path_prefix = format!(
            "{}{separator}{}.",
            dir.trim_end_matches(separator),
            php_value::path::basename_str(secrets_dir)
        );
        Self {
            decryption_key,
            path_prefix,
            derived_secret_env_var,
            last_message: Mutex::new(None),
        }
    }

    fn set_last_message(&self, message: Option<String>) {
        *self
            .last_message
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = message;
    }

    /// `getLastMessage()`.
    pub fn get_last_message(&self) -> Option<String> {
        self.last_message
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `list($reveal)`: the secrets' names (`list.php`), none without
    /// that file.
    pub fn list(&self, _reveal: bool) -> Result<PhpArray, Thrown> {
        self.set_last_message(None);
        let file = format!("{}list.php", self.path_prefix);
        if !php_value::path::to_path(file.as_bytes()).is_some_and(|p| p.is_file()) {
            return Ok(PhpArray::new());
        }
        Err(Thrown::new(
            "LogicException",
            format!(
                "Reading the secrets list \"{file}\" (a PHP file) is not supported by this port yet."
            ),
            0,
        ))
    }

    /// `loadEnvVars()`: each secret as a `LazyString` revealing it, then
    /// the derived secret env var (the SHA-256 of the decryption key, in
    /// base64; `""` without a key) unless a secret has its name.
    pub fn load_env_vars(&self) -> Result<PhpArray, Thrown> {
        let mut envs = PhpArray::new();
        for (name, _) in self.list(false)?.iter() {
            // Not reached: list() refuses a vault with secrets.
            envs.insert(name.clone(), Value::Null);
        }
        if let Some(derived) = self
            .derived_secret_env_var
            .as_deref()
            .filter(|d| !d.is_empty() && !envs.contains_key(&php_value::Key::from(*d)))
        {
            let key = self.decryption_key.clone();
            let callable = Callable::new("{closure}", move |_: &[Value]| {
                let key = string_cast(&key)?;
                if key.as_bytes().is_empty() {
                    return Ok(Returned::from(""));
                }
                Ok(Returned::from(php_value::base64::encode(&Sha256::digest(
                    key.as_bytes(),
                ))))
            });
            envs.insert(
                derived,
                Value::new_object(LazyString::from_callable(callable, Vec::new())),
            );
        }
        Ok(envs)
    }
}

/// `(string) $k` of a decryption key: a string, a `\Stringable` object or
/// null.
fn string_cast(key: &Value) -> Result<PhpString, symfony_string::lazy_string::Thrown> {
    match key {
        Value::Null => Ok(PhpString::from("")),
        Value::Object(object) => {
            match php_value::reflection::engine::call(object, "__toString", &[]) {
                Ok(Value::String(s)) => Ok(s),
                Ok(other) => Ok(other.to_php_string().unwrap_or_default()),
                Err(thrown) => Err(symfony_string::lazy_string::Thrown::callback(thrown)),
            }
        }
        other => LazyString::resolve(other),
    }
}

impl PhpObject for SodiumVault {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        [Self::CLASS, ABSTRACT_VAULT, ENV_VAR_LOADER_INTERFACE]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        ["getLastMessage", "list", "loadEnvVars"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "getlastmessage" => Ok(self.get_last_message().map_or(Value::Null, Value::from)),
            "list" => self
                .list(arguments.first().is_some_and(Value::is_truthy))
                .map(Value::Array),
            "loadenvvars" => self.load_env_vars().map(Value::Array),
            _ => return None,
        })
    }
}
