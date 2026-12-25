//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\test.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/test.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, service_locator,
};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .parameters()
        .set("test.client.parameters", PhpArray::new())?;
    let services = container.services()?;
    services
        .set(
            Some("test.client"),
            Some("Symfony\\Bundle\\FrameworkBundle\\KernelBrowser"),
        )?
        .args(php_array![
            service("kernel"),
            param("test.client.parameters"),
            service("test.client.history"),
            service("test.client.cookiejar"),
        ])?
        .share(false)?
        .public()?;
    services
        .set(
            Some("test.client.history"),
            Some("Symfony\\Component\\BrowserKit\\History"),
        )?
        .share(false)?;
    services
        .set(
            Some("test.client.cookiejar"),
            Some("Symfony\\Component\\BrowserKit\\CookieJar"),
        )?
        .share(false)?;
    services
        .set(
            Some("test.session.listener"),
            Some("Symfony\\Component\\HttpKernel\\EventListener\\SessionListener"),
        )?
        .args(php_array![
            service_locator(php_array![
                "session_factory" => service("session.factory").ignore_on_invalid(),
                "logger" => service("logger").ignore_on_invalid(),
                "session_collector" => service("data_collector.request.session_collector").ignore_on_invalid(),
                "request_stack" => service("request_stack").ignore_on_invalid(),
            ])?,
            param("kernel.debug"),
            param("session.storage.options"),
        ])?
        .tag("kernel.event_subscriber", PhpArray::new())?
        .tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(
            Some("test.service_container"),
            Some("Symfony\\Bundle\\FrameworkBundle\\Test\\TestContainer"),
        )?
        .args(php_array![
            service("kernel"),
            "test.private_services_locator",
        ])?
        .public()?;
    services
        .set(
            Some("test.private_services_locator"),
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )?
        .args(php_array![abstract_arg("callable collection")])?
        .public()?;

    Ok(())
}
