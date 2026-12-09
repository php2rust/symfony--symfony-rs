//! Port of Symfony\Bundle\FrameworkBundle\Secrets\AbstractVault.php (the
//! class name; its helpers serve the vault methods not ported yet), with
//! `SodiumVault` and the class metadata a container creates the
//! `secrets.*` services from (`SodiumVault`, and `LazyString::fromCallable()`
//! for `secrets.decryption_key`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Secrets/AbstractVault.php

mod sodium_vault;

use php_value::array::Key;
use php_value::{PhpArray, Value};
pub use sodium_vault::SodiumVault;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_string::lazy_string::{self, Callable, LazyString, Returned};

/// `AbstractVault::class`.
pub const ABSTRACT_VAULT: &str = "Symfony\\Bundle\\FrameworkBundle\\Secrets\\AbstractVault";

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
/// $derivedSecretEnvVar = null`) and `LazyString::fromCallable()` of a
/// closure, by position or by name. The metadata the registry already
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
