//! Port of Symfony\Bundle\FrameworkBundle\Secrets\AbstractVault.php (the
//! [`AbstractVault`] trait, `rotate()` and the helpers of the vaults),
//! with the vaults (`SodiumVault`, `DotenvVault`) and the class metadata a
//! container creates the `secrets.*` services from (`SodiumVault`, and
//! `LazyString::fromCallable()` for `secrets.decryption_key`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Secrets/AbstractVault.php

mod dotenv_vault;
mod sodium_vault;

use std::sync::Arc;

pub use dotenv_vault::DotenvVault;
use php_value::array::Key;
use php_value::value::Thrown;
use php_value::{PhpArray, PhpString, Value};
pub use sodium_vault::SodiumVault;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, current_globals,
};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_http_kernel::services::arc_of;
use symfony_string::lazy_string::{self, Callable, LazyString, Returned};

/// `AbstractVault::class`.
pub const ABSTRACT_VAULT: &str = "Symfony\\Bundle\\FrameworkBundle\\Secrets\\AbstractVault";

/// `abstract class AbstractVault`: a store of secrets by name.
pub trait AbstractVault: Send + Sync {
    /// `getLastMessage()`: what the last call did, for the user.
    fn get_last_message(&self) -> Option<String>;

    /// `$this->lastMessage = $message`.
    fn set_last_message(&self, message: Option<String>);

    /// `generateKeys($override)`.
    ///
    /// # Errors
    ///
    /// What writing the keys throws.
    fn generate_keys(&self, override_keys: bool) -> Result<bool, Thrown>;

    /// `seal($name, $value)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for an invalid name; what writing throws.
    fn seal(&self, name: &str, value: &[u8]) -> Result<(), Thrown>;

    /// `reveal($name)`: the value, or `None` (see the last message).
    ///
    /// # Errors
    ///
    /// A `LogicException` for an invalid name; what reading throws.
    fn reveal(&self, name: &str) -> Result<Option<PhpString>, Thrown>;

    /// `remove($name)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for an invalid name; what writing throws.
    fn remove(&self, name: &str) -> Result<bool, Thrown>;

    /// `list($reveal)`: the names, with their values when `reveal`
    /// (`null` for a value that cannot be revealed).
    ///
    /// # Errors
    ///
    /// What reading throws.
    fn list(&self, reveal: bool) -> Result<PhpArray, Thrown>;

    /// `rotate($secrets)`: new keys, then each secret sealed again (plain
    /// values by name).
    ///
    /// # Errors
    ///
    /// What generating the keys or sealing throws.
    fn rotate(&self, secrets: &PhpArray) -> Result<bool, Thrown> {
        if !self.generate_keys(true)? {
            return Ok(false);
        }

        let message = self.get_last_message();

        for (name, value) in secrets.iter() {
            let value = value.to_php_string().unwrap_or_default();
            self.seal(&String::from_utf8_lossy(&name.bytes()), value.as_bytes())?;
        }

        self.set_last_message(message);

        Ok(true)
    }
}

/// `validateName($name)`: only "word" characters (`/^\w++$/D`).
///
/// # Errors
///
/// Upstream's `LogicException`.
pub fn validate_name(name: &str) -> Result<(), Thrown> {
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(Thrown::new(
            "LogicException",
            format!("Invalid secret name \"{name}\": only \"word\" characters are allowed."),
            0,
        ));
    }
    Ok(())
}

/// `getPrettyPath($path)`: the path without the working directory.
pub fn get_pretty_path(path: &str) -> String {
    let Ok(cwd) = std::env::current_dir() else {
        return path.to_owned();
    };
    let cwd = String::from_utf8_lossy(&php_value::path::from_path(&cwd)).into_owned();
    path.replace(&format!("{cwd}{}", std::path::MAIN_SEPARATOR), "")
}

/// The methods of an `AbstractVault`.
const VAULT_METHODS: [&str; 7] = [
    "getLastMessage",
    "generateKeys",
    "rotate",
    "seal",
    "reveal",
    "remove",
    "list",
];

/// `$vault->$name(...$arguments)` for the methods of `AbstractVault`;
/// `None` for another method.
fn call_vault_method(
    vault: &dyn AbstractVault,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    let flag = || arguments.first().is_some_and(Value::is_truthy);
    let string = |i: usize| {
        arguments
            .get(i)
            .and_then(Value::to_php_string)
            .unwrap_or_default()
    };
    let secret = || string(0).to_string_lossy().into_owned();
    Some(match name.to_ascii_lowercase().as_str() {
        "getlastmessage" => Ok(vault.get_last_message().map_or(Value::Null, Value::from)),
        "generatekeys" => vault.generate_keys(flag()).map(Value::Bool),
        "rotate" => match arguments.first() {
            Some(Value::Array(secrets)) => vault.rotate(secrets).map(Value::Bool),
            _ => vault.rotate(&PhpArray::new()).map(Value::Bool),
        },
        "seal" => vault
            .seal(&secret(), string(1).as_bytes())
            .map(|()| Value::Null),
        "reveal" => vault
            .reveal(&secret())
            .map(|value| value.map_or(Value::Null, Value::String)),
        "remove" => vault.remove(&secret()).map(Value::Bool),
        "list" => vault.list(flag()).map(Value::Array),
        _ => return None,
    })
}

/// A vault service of another class, called by the names of its methods.
struct ObjectVault(Value);

impl ObjectVault {
    fn call(&self, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
        symfony_dependency_injection::service_object::call_method(&self.0, name, arguments)
            .map_err(|e| Thrown::new(e.class(), e.message(), 0))
    }
}

impl AbstractVault for ObjectVault {
    fn get_last_message(&self) -> Option<String> {
        self.call("getLastMessage", &[])
            .ok()
            .filter(|message| !message.is_null())
            .and_then(|message| message.to_php_string())
            .map(|message| message.to_string_lossy().into_owned())
    }

    /// `$lastMessage` is protected: only the service sets it.
    fn set_last_message(&self, _message: Option<String>) {}

    fn generate_keys(&self, override_keys: bool) -> Result<bool, Thrown> {
        self.call("generateKeys", &[Value::Bool(override_keys)])
            .map(|generated| generated.is_truthy())
    }

    fn seal(&self, name: &str, value: &[u8]) -> Result<(), Thrown> {
        self.call(
            "seal",
            &[Value::from(name), Value::String(value.to_vec().into())],
        )
        .map(|_| ())
    }

    fn reveal(&self, name: &str) -> Result<Option<PhpString>, Thrown> {
        let value = self.call("reveal", &[Value::from(name)])?;
        Ok(if value.is_null() {
            None
        } else {
            value.to_php_string()
        })
    }

    fn remove(&self, name: &str) -> Result<bool, Thrown> {
        self.call("remove", &[Value::from(name)])
            .map(|removed| removed.is_truthy())
    }

    fn list(&self, reveal: bool) -> Result<PhpArray, Thrown> {
        let secrets = self.call("list", &[Value::Bool(reveal)])?;
        Ok(secrets.as_array().cloned().unwrap_or_default())
    }

    fn rotate(&self, secrets: &PhpArray) -> Result<bool, Thrown> {
        self.call("rotate", &[Value::Array(secrets.clone())])
            .map(|rotated| rotated.is_truthy())
    }
}

/// The vault a service is; `None` for a value that is not an
/// `AbstractVault`.
pub fn vault_of(value: &Value) -> Option<Arc<dyn AbstractVault>> {
    if let Some(vault) = arc_of::<SodiumVault>(value) {
        return Some(vault);
    }
    if let Some(vault) = arc_of::<DotenvVault>(value) {
        return Some(vault);
    }
    value
        .as_object()
        .filter(|object| object.instance_of(ABSTRACT_VAULT))
        .map(|_| Arc::new(ObjectVault(value.clone())) as Arc<dyn AbstractVault>)
}

fn argument(arguments: &PhpArray, i: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(i))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

fn type_error(message: String) -> Error {
    Error::new(ErrorKind::Other("TypeError".to_owned()), message)
}

/// `LazyString::fromCallable($callback, ...$arguments)` for a callback
/// the container gives: a closure.
fn lazy_string_from_callable(arguments: &PhpArray) -> Result<Value> {
    let mut values = arguments.values().cloned();
    let callback = values.next().unwrap_or_default();
    let rest: Vec<Value> = values.collect();
    let Some(closure) = Closure::from_value(&callback).cloned() else {
        return Err(Error::logic(format!(
            "LazyString::fromCallable() of {} needs PHP code to run, which this port does not do; only a closure is supported.",
            callback.debug_type()
        )));
    };
    let callable = Callable::new("Closure::__invoke", move |arguments: &[Value]| {
        closure
            .invoke(arguments)
            .map(Returned::Value)
            .map_err(lazy_string::Thrown::callback)
    });
    Ok(Value::new_object(LazyString::from_callable(callable, rest)))
}

/// The constructors of `SodiumVault` (`string $secretsDir,
/// string|\Stringable|null $decryptionKey = null, ?string
/// $derivedSecretEnvVar = null`), `DotenvVault` (`string $dotenvFile`)
/// and `LazyString::fromCallable()` of a closure, by position or by name. The metadata the registry already
/// has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let vault = registry
        .class(SodiumVault::CLASS)
        .map_or_else(
            || {
                ClassMetadata::class(SodiumVault::CLASS)
                    .with_parent(ABSTRACT_VAULT)
                    .with_interfaces(&[sodium_vault::ENV_VAR_LOADER_INTERFACE])
            },
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let secrets_dir = match argument(arguments, 0, "secretsDir") {
                Some(Value::String(dir)) => dir.to_string_lossy().into_owned(),
                other => {
                    return Err(type_error(format!(
                        "{}::__construct(): Argument #1 ($secretsDir) must be of type string, {} given",
                        SodiumVault::CLASS,
                        other.unwrap_or_default().debug_type()
                    )));
                }
            };
            let decryption_key = argument(arguments, 1, "decryptionKey").unwrap_or_default();
            let derived = argument(arguments, 2, "derivedSecretEnvVar")
                .filter(|v| !v.is_null())
                .and_then(|v| v.to_php_string())
                .map(|s| s.to_string_lossy().into_owned());
            Ok(Value::new_object(SodiumVault::new(
                &secrets_dir,
                decryption_key,
                derived,
            )))
        });
    if registry.class(ABSTRACT_VAULT).is_none() {
        registry.add_class(ClassMetadata::class(ABSTRACT_VAULT).with_abstract(true));
    }
    registry.add_class(vault);
    registry.add_implementation(
        ClassMetadata::class(DotenvVault::CLASS)
            .with_parent(ABSTRACT_VAULT)
            .with_constructor(|arguments| {
                let dotenv_file = argument(arguments, 0, "dotenvFile")
                    .and_then(|file| file.to_php_string())
                    .unwrap_or_default();
                Ok(Value::new_object(DotenvVault::new(
                    &dotenv_file.to_string_lossy(),
                    current_globals(),
                )))
            }),
    );

    let mut lazy = registry.class(lazy_string::CLASS).map_or_else(
        || ClassMetadata::class(lazy_string::CLASS),
        |c| (*c).clone(),
    );
    match lazy
        .methods
        .iter_mut()
        .find(|m| m.name.eq_ignore_ascii_case("fromCallable"))
    {
        Some(method) => {
            method.implementation = MethodMetadata::default()
                .with_implementation(lazy_string_from_callable)
                .implementation;
        }
        None => lazy.methods.push(
            MethodMetadata::public("fromCallable")
                .with_static(true)
                .with_return_type("static")
                .with_implementation(lazy_string_from_callable),
        ),
    }
    registry.add_class(lazy);
}
