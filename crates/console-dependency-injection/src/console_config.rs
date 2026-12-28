//! Port of Symfony\Component\Console\Resources\config\console.php: the
//! services `ConsoleBundle` loads (the error listener, dotenv's debug
//! command, the argument resolver and its value resolvers).
//!
//! The file is embedded under [`CONSOLE_PHP`] (see
//! [`symfony_finder::embedded`]); [`console_php`] is its Rust port, run
//! by the `PhpFileLoader` that imports it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Resources/config/console.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service,
};
use symfony_dependency_injection::loader::{ConfigCallable, PhpFile};

/// `vendor/symfony/console/Resources/config/console.php`, relative to
/// the embedded vendor directory.
pub const CONSOLE_PHP: &str = "symfony/console/Resources/config/console.php";

const ARGUMENT_RESOLVER: &str = "Symfony\\Component\\Console\\ArgumentResolver\\ArgumentResolver";
const BACKED_ENUM_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\BackedEnumValueResolver";
const BUILTIN_TYPE_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\BuiltinTypeValueResolver";
const DATE_TIME_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\DateTimeValueResolver";
const DEFAULT_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\DefaultValueResolver";
const INPUT_FILE_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\InputFileValueResolver";
const MAP_INPUT_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\MapInputValueResolver";
const SERVICE_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\ServiceValueResolver";
const UID_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\UidValueResolver";
const VARIADIC_VALUE_RESOLVER: &str =
    "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\VariadicValueResolver";
/// `ErrorListener::class`.
pub const ERROR_LISTENER: &str = "Symfony\\Component\\Console\\EventListener\\ErrorListener";
/// `Symfony\Component\Dotenv\Command\DebugCommand::class`.
pub const DOTENV_DEBUG_COMMAND: &str = "Symfony\\Component\\Dotenv\\Command\\DebugCommand";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's file")]
fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some("console.error_listener"), Some(ERROR_LISTENER))?
        .args(php_array![service("logger").null_on_invalid()])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("monolog.logger", php_array!["channel" => "console"])?;

    services
        .set(
            Some("console.command.dotenv_debug"),
            Some(DOTENV_DEBUG_COMMAND),
        )?
        .args(php_array![
            param("kernel.environment"),
            param("kernel.project_dir")
        ])?
        .tag("console.command", PhpArray::new())?;

    services
        .set(Some("console.argument_resolver"), Some(ARGUMENT_RESOLVER))?
        .public()?
        .args(php_array![
            abstract_arg("argument value resolvers"),
            abstract_arg("named argument value resolvers")
        ])?;

    for (id, class) in [
        (
            "console.argument_resolver.backed_enum",
            BACKED_ENUM_VALUE_RESOLVER,
        ),
        ("console.argument_resolver.uid", UID_VALUE_RESOLVER),
        (
            "console.argument_resolver.input_file",
            INPUT_FILE_VALUE_RESOLVER,
        ),
        (
            "console.argument_resolver.builtin_type",
            BUILTIN_TYPE_VALUE_RESOLVER,
        ),
    ] {
        services.set(Some(id), Some(class))?.tag(
            "console.argument_value_resolver",
            php_array!["priority" => 100, "name" => class],
        )?;
    }

    services
        .set(
            Some("console.argument_resolver.datetime"),
            Some(DATE_TIME_VALUE_RESOLVER),
        )?
        .args(php_array![service("clock").null_on_invalid()])?
        .tag(
            "console.argument_value_resolver",
            php_array!["priority" => 100, "name" => DATE_TIME_VALUE_RESOLVER],
        )?;

    services
        .set(
            Some("console.argument_resolver.map_input"),
            Some(MAP_INPUT_VALUE_RESOLVER),
        )?
        .args(php_array![
            service("console.argument_resolver.builtin_type"),
            service("console.argument_resolver.backed_enum"),
            service("console.argument_resolver.datetime"),
            service("validator").null_on_invalid(),
            service("console.argument_resolver.input_file"),
            service("console.argument_resolver.uid")
        ])?
        .tag(
            "console.argument_value_resolver",
            php_array!["priority" => 100, "name" => MAP_INPUT_VALUE_RESOLVER],
        )?;

    services
        .set(
            Some("console.argument_resolver.service"),
            Some(SERVICE_VALUE_RESOLVER),
        )?
        .args(php_array![abstract_arg(
            "service locator, set in RegisterCommandArgumentLocatorsPass"
        )])?
        .tag(
            "console.argument_value_resolver",
            php_array!["priority" => -50, "name" => SERVICE_VALUE_RESOLVER],
        )?;

    services
        .set(
            Some("console.argument_resolver.default"),
            Some(DEFAULT_VALUE_RESOLVER),
        )?
        .tag(
            "console.argument_value_resolver",
            php_array!["priority" => -100, "name" => DEFAULT_VALUE_RESOLVER],
        )?;

    services
        .set(
            Some("console.argument_resolver.variadic"),
            Some(VARIADIC_VALUE_RESOLVER),
        )?
        .tag(
            "console.argument_value_resolver",
            php_array!["priority" => -150, "name" => VARIADIC_VALUE_RESOLVER],
        )?;

    Ok(())
}

/// The Rust port of `console.php`.
pub fn console_php() -> PhpFile {
    PhpFile::callable(ConfigCallable::new(|arguments| {
        configure(&arguments.configurator)
    }))
}
