//! The `Command` namespace: the bundle's console commands, and their
//! constructors for a container's class registry.
//!
//! Upstream: none

pub mod about_command;
pub mod abstract_config_command;
pub mod assets_install_command;
pub mod build_debug_container_trait;
pub mod cache_clear_command;
pub mod cache_pool_clear_command;
pub mod cache_pool_delete_command;
pub mod cache_pool_invalidate_tags_command;
pub mod cache_pool_list_command;
pub mod cache_pool_prune_command;
pub mod cache_warmup_command;
pub mod config_debug_command;
pub mod config_dump_reference_command;
pub mod container_debug_command;
pub mod container_lint_command;
pub mod debug_autowiring_command;
pub mod event_dispatcher_debug_command;
pub mod router_debug_command;
pub mod router_match_command;
pub mod secrets_decrypt_to_local_command;
pub mod secrets_encrypt_from_local_command;
pub mod secrets_generate_keys_command;
pub mod secrets_list_command;
pub mod secrets_remove_command;
pub mod secrets_reveal_command;
pub mod secrets_set_command;
pub mod translation_debug_command;
pub mod translation_extract_command;
mod translation_paths;
pub mod xliff_lint_command;
pub mod yaml_lint_command;

use std::sync::Arc;

use php_value::array::Key;
use php_value::reflection::engine::call;
use php_value::value::Thrown;
use php_value::{PhpArray, Value};
use symfony_console::application::{ApplicationHandle, SharedCommand};
use symfony_console::command::command::Command;
use symfony_console::exception::{ConsoleError, Result};
use symfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::{Error, ErrorKind};
use symfony_http_kernel::cache_clearer::Psr6CacheClearer;
use symfony_http_kernel::kernel::KernelInterface;
use symfony_http_kernel::services::arc_of;

use crate::console::application::kernel_of;
use crate::secrets::{ABSTRACT_VAULT, vault_of};

/// The constructors of the ported commands.
pub fn register_classes(registry: &mut ClassRegistry) {
    about_command::register_classes(registry);
    assets_install_command::register_classes(registry);
    cache_pool_clear_command::register_classes(registry);
    cache_pool_delete_command::register_classes(registry);
    cache_pool_invalidate_tags_command::register_classes(registry);
    cache_pool_list_command::register_classes(registry);
    cache_pool_prune_command::register_classes(registry);
    cache_clear_command::register_classes(registry);
    cache_warmup_command::register_classes(registry);
    config_debug_command::register_classes(registry);
    config_dump_reference_command::register_classes(registry);
    container_debug_command::register_classes(registry);
    container_lint_command::register_classes(registry);
    debug_autowiring_command::register_classes(registry);
    event_dispatcher_debug_command::register_classes(registry);
    router_debug_command::register_classes(registry);
    router_match_command::register_classes(registry);
    register_secrets_commands(registry);
    translation_debug_command::register_classes(registry);
    translation_extract_command::register_classes(registry);
    xliff_lint_command::register_classes(registry);
    yaml_lint_command::register_classes(registry);
}

/// The constructor of the command `class` for a container's class
/// registry. The metadata the registry already has (recorded from PHP) is
/// kept.
fn add_command(
    registry: &mut ClassRegistry,
    class: &str,
    command: impl Fn(&PhpArray) -> Result<Command> + Send + Sync + 'static,
) {
    let metadata = registry
        .class(class)
        .map_or_else(|| ClassMetadata::class(class), |c| (*c).clone())
        .with_constructor(move |arguments: &PhpArray| {
            let command = command(arguments).map_err(|e| constructor_error(&e))?;
            Ok(SharedCommand::new(command).to_value())
        });
    registry.add_implementation(metadata);
}

/// A secrets vault, as the `secrets:*` commands hold it.
pub type Vault = Arc<dyn crate::secrets::AbstractVault>;

/// The constructors of the `secrets:*` commands: `AbstractVault $vault,
/// ?AbstractVault $localVault = null`.
fn register_secrets_commands(registry: &mut ClassRegistry) {
    type NewCommand = fn(Vault, Option<Vault>) -> Result<Command>;
    let commands: [(&'static str, NewCommand); 7] = [
        (
            secrets_decrypt_to_local_command::CLASS,
            secrets_decrypt_to_local_command::SecretsDecryptToLocalCommand::command,
        ),
        (
            secrets_encrypt_from_local_command::CLASS,
            secrets_encrypt_from_local_command::SecretsEncryptFromLocalCommand::command,
        ),
        (
            secrets_generate_keys_command::CLASS,
            secrets_generate_keys_command::SecretsGenerateKeysCommand::command,
        ),
        (
            secrets_list_command::CLASS,
            secrets_list_command::SecretsListCommand::command,
        ),
        (
            secrets_remove_command::CLASS,
            secrets_remove_command::SecretsRemoveCommand::command,
        ),
        (
            secrets_reveal_command::CLASS,
            secrets_reveal_command::SecretsRevealCommand::command,
        ),
        (
            secrets_set_command::CLASS,
            secrets_set_command::SecretsSetCommand::command,
        ),
    ];
    for (class, new_command) in commands {
        add_command(registry, class, move |arguments| {
            let vault = argument(arguments, 0, "vault").unwrap_or_default();
            let vault = vault_of(&vault)
                .ok_or_else(|| argument_type_error(class, 1, "vault", ABSTRACT_VAULT, &vault))?;
            let local_vault = argument(arguments, 1, "localVault").unwrap_or_default();
            let local_vault = if local_vault.is_null() {
                None
            } else {
                Some(vault_of(&local_vault).ok_or_else(|| {
                    argument_type_error(
                        class,
                        2,
                        "localVault",
                        &format!("?{ABSTRACT_VAULT}"),
                        &local_vault,
                    )
                })?)
            };
            new_command(vault, local_vault)
        });
    }
}

/// PHP's `TypeError` for an argument of a constructor.
fn argument_type_error(
    class: &str,
    position: usize,
    name: &str,
    expected: &str,
    given: &Value,
) -> ConsoleError {
    ConsoleError::Thrown(Thrown::new(
        "TypeError",
        format!(
            "{class}::__construct(): Argument #{position} (${name}) must be of type {expected}, {} given",
            given.debug_type()
        ),
        0,
    ))
}

/// `$this->vault === $vault`.
fn same_vault(a: &Vault, b: Option<&Vault>) -> bool {
    b.is_some_and(|b| std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)))
}

/// What a vault threw, as the command throws it.
fn vault_error(thrown: Thrown) -> ConsoleError {
    ConsoleError::Thrown(thrown)
}

/// `new SymfonyStyle($input, $output instanceof ConsoleOutputInterface ?
/// $output->getErrorOutput() : $output)`.
fn error_style<'a>(
    input: &'a symfony_console::input::input::Input,
    output: &'a mut dyn symfony_console::output::output::OutputInterface,
) -> Result<symfony_console::style::symfony_style::SymfonyStyle<'a>> {
    let output = if output.has_error_output() {
        output
            .get_error_output()
            .ok_or_else(|| ConsoleError::Other {
                class: "LogicException".to_owned(),
                message: "The output has no error output.".to_owned(),
            })?
    } else {
        output
    };
    symfony_console::style::symfony_style::SymfonyStyle::new(input, output)
}

/// `$this->getApplication()->getKernel()`: PHP's `\Error` for an
/// application that is not `FrameworkBundle`'s.
fn application_kernel(application: Option<&ApplicationHandle>) -> Result<Arc<dyn KernelInterface>> {
    let application = application.map(ApplicationHandle::application);
    application.as_ref().and_then(kernel_of).ok_or_else(|| {
        ConsoleError::Thrown(Thrown::new(
            "Error",
            "Call to undefined method Symfony\\Component\\Console\\Application::getKernel()",
            0,
        ))
    })
}

/// `$value->$method(...$arguments)`.
fn call_method(value: &Value, method: &str, arguments: &[Value]) -> Result<Value> {
    match value {
        Value::Object(object) => call(object, method, arguments).map_err(ConsoleError::Thrown),
        other => Err(ConsoleError::Thrown(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                other.debug_type()
            ),
            0,
        ))),
    }
}

/// `$value instanceof $class`.
fn instance_of(value: &Value, class: &str) -> bool {
    value.as_object().is_some_and(|o| o.instance_of(class))
}

/// `(string) $value`.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The strings of an array argument or option, in order.
fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map_or_default(|array| array.values().map(text).collect())
}

/// A constructor argument, by position or by name.
fn argument(arguments: &PhpArray, position: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

/// The `Psr6CacheClearer` a constructor argument holds, or PHP's
/// `TypeError`.
fn pool_clearer(class: &str, value: &Value) -> Result<Arc<Psr6CacheClearer>> {
    arc_of::<Psr6CacheClearer>(value).ok_or_else(|| {
        ConsoleError::Thrown(Thrown::new(
            "TypeError",
            format!(
                "{class}::__construct(): Argument #1 ($poolClearer) must be of type {}, {} given",
                Psr6CacheClearer::CLASS,
                value.value_name()
            ),
            0,
        ))
    })
}

/// A `?array $poolNames` argument: `None` for null, or PHP's `TypeError`.
fn pool_names(class: &str, position: usize, value: Option<&Value>) -> Result<Option<Vec<String>>> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(value @ Value::Array(_)) => Ok(Some(strings(value))),
        Some(other) => Err(ConsoleError::Thrown(Thrown::new(
            "TypeError",
            format!(
                "{class}::__construct(): Argument #{position} ($poolNames) must be of type ?array, {} given",
                other.value_name()
            ),
            0,
        ))),
    }
}

/// `foreach ($iterable as $key => $value)` over a `RewindableGenerator`
/// or an array.
fn iterable_entries(value: &Value) -> Result<Vec<(String, Value)>> {
    if let Some(generator) =
        symfony_dependency_injection::object::downcast::<RewindableGenerator>(value)
    {
        let mut entries = Vec::new();
        for pair in generator.get_iterator() {
            let (key, service) = pair.map_err(|e| di_error(&e))?;
            entries.push((text(&key), service));
        }
        return Ok(entries);
    }
    Ok(value.as_array().map_or_default(|array| {
        array
            .iter()
            .map(|(k, v)| {
                let key = match k {
                    Key::Int(i) => i.to_string(),
                    Key::Str(s) => s.to_string_lossy().into_owned(),
                };
                (key, v.clone())
            })
            .collect()
    }))
}

/// A container error as the exception PHP throws.
fn di_error(error: &Error) -> ConsoleError {
    crate::console::application::console_error(error)
}

/// A console error as the container's error, for a constructor.
pub(crate) fn constructor_error(error: &ConsoleError) -> Error {
    Error::new(ErrorKind::Other(error.class().to_owned()), error.message())
}
