//! The service definitions of `Resources/config/test.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/test.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, param, service, service_locator,
};

const COOKIE_JAR: &str = "Symfony\\Component\\BrowserKit\\CookieJar";
const HISTORY: &str = "Symfony\\Component\\BrowserKit\\History";
const KERNEL_BROWSER: &str = "Symfony\\Bundle\\FrameworkBundle\\KernelBrowser";
const SERVICE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\ServiceLocator";
const SESSION_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\SessionListener";
const TEST_CONTAINER: &str = "Symfony\\Bundle\\FrameworkBundle\\Test\\TestContainer";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container
        .parameters()
        .set("test.client.parameters", PhpArray::new())?;
    services
        .set(Some("test.client"), Some(KERNEL_BROWSER))?
        .args(php_array![
            service("kernel"),
            param("test.client.parameters"),
            service("test.client.history"),
            service("test.client.cookiejar")
        ])?
        .share(false)?
        .public()?;
    services
        .set(Some("test.client.history"), Some(HISTORY))?
        .share(false)?;
    services
        .set(Some("test.client.cookiejar"), Some(COOKIE_JAR))?
        .share(false)?;
    services.set(Some("test.session.listener"), Some(SESSION_LISTENER))?.args(php_array![service_locator(php_array!["session_factory" => service("session.factory").ignore_on_invalid(), "logger" => service("logger").ignore_on_invalid(), "session_collector" => service("data_collector.request.session_collector").ignore_on_invalid(), "request_stack" => service("request_stack").ignore_on_invalid()])?, param("kernel.debug"), param("session.storage.options")])?.tag("kernel.event_subscriber", PhpArray::new())?.tag("kernel.reset", php_array!["method" => "reset"])?;
    services
        .set(Some("test.service_container"), Some(TEST_CONTAINER))?
        .args(php_array![
            service("kernel"),
            "test.private_services_locator",
            PhpArray::new(),
            PhpArray::new(),
            abstract_arg("the services to keep a copy of before each reset"),
            abstract_arg("the methods to call at the end of each test")
        ])?
        .public()?;
    services
        .set(Some("test.private_services_locator"), Some(SERVICE_LOCATOR))?
        .args(php_array![abstract_arg("callable collection")])?
        .public()?;

    Ok(())
}
