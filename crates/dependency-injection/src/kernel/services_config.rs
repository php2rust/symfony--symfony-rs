//! Port of Symfony\Component\DependencyInjection\Kernel\Resources\config\services.php:
//! the core infrastructure services `ServicesBundle` loads (the kernel,
//! the parameter bag, the event dispatcher, the filesystem, the file
//! locator, the config cache factory, the reverse container, the
//! services resetter, the env var processor and the clock).
//!
//! The file is embedded under [`SERVICES_PHP`] (see
//! [`symfony_finder::embedded`]); [`services_php`] is its Rust port, run
//! by the `PhpFileLoader` that imports it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/Resources/config/services.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};

use crate::exception::Result;
use crate::loader::configurator::{
    ContainerConfigurator, service, service_locator, tagged_iterator,
};
use crate::loader::{ConfigCallable, PhpFile};

/// `vendor/symfony/dependency-injection/Kernel/Resources/config/services.php`,
/// relative to the embedded vendor directory.
pub const SERVICES_PHP: &str = "symfony/dependency-injection/Kernel/Resources/config/services.php";

const ENV_NOT_FOUND_EXCEPTION: &str =
    "Symfony\\Component\\DependencyInjection\\Exception\\EnvNotFoundException";
const LISTENER_INTROSPECTION_INTERFACE: &str =
    "Symfony\\Contracts\\EventDispatcher\\ListenerIntrospectionInterface";
const PSR_CLOCK_INTERFACE: &str = "Psr\\Clock\\ClockInterface";
const PSR_EVENT_DISPATCHER_INTERFACE: &str = "Psr\\EventDispatcher\\EventDispatcherInterface";
const CLOCK: &str = "Symfony\\Component\\Clock\\Clock";
const CLOCK_INTERFACE: &str = "Symfony\\Component\\Clock\\ClockInterface";
const LOADER_INTERFACE: &str = "Symfony\\Component\\Config\\Loader\\LoaderInterface";
const SELF_CHECKING_RESOURCE_CHECKER: &str =
    "Symfony\\Component\\Config\\Resource\\SelfCheckingResourceChecker";
const RESOURCE_CHECKER_CONFIG_CACHE_FACTORY: &str =
    "Symfony\\Component\\Config\\ResourceCheckerConfigCacheFactory";
const CONTAINER_PARAMETERS_RESOURCE_CHECKER: &str =
    "Symfony\\Component\\DependencyInjection\\Config\\ContainerParametersResourceChecker";
const ENV_VAR_PROCESSOR: &str = "Symfony\\Component\\DependencyInjection\\EnvVarProcessor";
const FILE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\Kernel\\FileLocator";
const KERNEL_INTERFACE: &str = "Symfony\\Component\\DependencyInjection\\Kernel\\KernelInterface";
const CONTAINER_BAG: &str = "Symfony\\Component\\DependencyInjection\\ParameterBag\\ContainerBag";
const CONTAINER_BAG_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\ContainerBagInterface";
const PARAMETER_BAG_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\ParameterBag\\ParameterBagInterface";
const REVERSE_CONTAINER: &str = "Symfony\\Component\\DependencyInjection\\ReverseContainer";
const SERVICES_RESETTER: &str = "Symfony\\Component\\DependencyInjection\\ServicesResetter";
const SERVICES_RESETTER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\ServicesResetterInterface";
const EVENT_DISPATCHER: &str = "Symfony\\Component\\EventDispatcher\\EventDispatcher";
const EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface";
const FILESYSTEM: &str = "Symfony\\Component\\Filesystem\\Filesystem";
const CONTRACTS_EVENT_DISPATCHER_INTERFACE: &str =
    "Symfony\\Contracts\\EventDispatcher\\EventDispatcherInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;

    services
        .set(Some("kernel"), None)?
        .synthetic(true)?
        .public()?;
    services.alias(KERNEL_INTERFACE, "kernel")?;

    services
        .set(Some("parameter_bag"), Some(CONTAINER_BAG))?
        .args(php_array![service("service_container")])?;
    services.alias(CONTAINER_BAG_INTERFACE, "parameter_bag")?;
    services.alias(PARAMETER_BAG_INTERFACE, "parameter_bag")?;

    services
        .set(Some("event_dispatcher"), Some(EVENT_DISPATCHER))?
        .public()?
        .tag("container.hot_path", PhpArray::new())?
        .tag(
            "event_dispatcher.dispatcher",
            php_array!["name" => "event_dispatcher"],
        )?
        .tag(
            "kernel.reset",
            php_array!["method" => "shutdown", "on_invalid" => "ignore", "on_shutdown" => "only"],
        )?;
    services
        .alias(EVENT_DISPATCHER_INTERFACE, "event_dispatcher")?
        .deprecate(
            "symfony/dependency-injection",
            "8.2",
            &format!("The \"%alias_id%\" alias is deprecated, use \"{CONTRACTS_EVENT_DISPATCHER_INTERFACE}\" instead."),
        )?;
    services.alias(CONTRACTS_EVENT_DISPATCHER_INTERFACE, "event_dispatcher")?;
    services.alias(LISTENER_INTROSPECTION_INTERFACE, "event_dispatcher")?;
    services.alias(PSR_EVENT_DISPATCHER_INTERFACE, "event_dispatcher")?;

    services.set(Some("filesystem"), Some(FILESYSTEM))?;
    services.alias(FILESYSTEM, "filesystem")?;

    services
        .set(Some("file_locator"), Some(FILE_LOCATOR))?
        .args(php_array![service("kernel")])?;
    services.alias(FILE_LOCATOR, "file_locator")?;

    services
        .set(
            Some("config_cache_factory"),
            Some(RESOURCE_CHECKER_CONFIG_CACHE_FACTORY),
        )?
        .args(php_array![tagged_iterator(
            "config_cache.resource_checker",
            None,
            PhpArray::new(),
            true
        )])?;

    services
        .set(
            Some("dependency_injection.config.container_parameters_resource_checker"),
            Some(CONTAINER_PARAMETERS_RESOURCE_CHECKER),
        )?
        .args(php_array![service("service_container")])?
        .tag(
            "config_cache.resource_checker",
            php_array!["priority" => -980],
        )?;

    services
        .set(
            Some("config.resource.self_checking_resource_checker"),
            Some(SELF_CHECKING_RESOURCE_CHECKER),
        )?
        .tag(
            "config_cache.resource_checker",
            php_array!["priority" => -990],
        )?;

    services
        .set(Some("reverse_container"), Some(REVERSE_CONTAINER))?
        .args(php_array![
            service("service_container"),
            service_locator(PhpArray::new())?
        ])?;
    services.alias(REVERSE_CONTAINER, "reverse_container")?;

    services
        .set(Some("services_resetter"), Some(SERVICES_RESETTER))?
        .public()?;
    services.alias(SERVICES_RESETTER_INTERFACE, "services_resetter")?;

    services
        .set(Some("container.env_var_processor"), Some(ENV_VAR_PROCESSOR))?
        .args(php_array![
            service("service_container"),
            tagged_iterator("container.env_var_loader", None, PhpArray::new(), true)
        ])?
        .tag("container.env_var_processor", PhpArray::new())?
        .tag(
            "container.preload",
            php_array!["class" => ENV_NOT_FOUND_EXCEPTION],
        )?
        .tag("kernel.reset", php_array!["method" => "reset"])?;

    services.set(Some("clock"), Some(CLOCK))?;
    services.alias(CLOCK_INTERFACE, "clock")?;
    services.alias(PSR_CLOCK_INTERFACE, "clock")?;

    // register as abstract and excluded, aka not-autowirable types
    services
        .set(Some(LOADER_INTERFACE), None)?
        .r#abstract(true)?
        .tag("container.excluded", PhpArray::new())?;

    Ok(())
}

/// The Rust port of `services.php`.
pub fn services_php() -> PhpFile {
    PhpFile::callable(ConfigCallable::new(|arguments| {
        configure(&arguments.configurator)
    }))
}
