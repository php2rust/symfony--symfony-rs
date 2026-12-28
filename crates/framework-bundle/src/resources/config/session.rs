//! The service definitions of `Resources/config/session.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/session.php

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, service_closure,
    service_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

const ABSTRACT_SESSION_HANDLER: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\AbstractSessionHandler";
const ATTRIBUTE_BAG: &str = "Symfony\\Component\\HttpFoundation\\Session\\Attribute\\AttributeBag";
const IDENTITY_MARSHALLER: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\IdentityMarshaller";
const MARSHALLING_SESSION_HANDLER: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\MarshallingSessionHandler";
const METADATA_BAG: &str = "Symfony\\Component\\HttpFoundation\\Session\\Storage\\MetadataBag";
const MOCK_FILE_SESSION_STORAGE_FACTORY: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\MockFileSessionStorageFactory";
const NATIVE_FILE_SESSION_HANDLER: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\NativeFileSessionHandler";
const NATIVE_SESSION_STORAGE_FACTORY: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\NativeSessionStorageFactory";
const PHP_BRIDGE_SESSION_STORAGE_FACTORY: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\PhpBridgeSessionStorageFactory";
const SESSION_CLEAR_COMMAND: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Command\\SessionClearCommand";
const SESSION_FACTORY: &str = "Symfony\\Component\\HttpFoundation\\Session\\SessionFactory";
const SESSION_HANDLER_FACTORY: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\SessionHandlerFactory";
const SESSION_LISTENER: &str = "Symfony\\Component\\HttpKernel\\EventListener\\SessionListener";
const STRICT_SESSION_HANDLER: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\StrictSessionHandler";

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    container
        .parameters()
        .set("session.metadata.storage_key", "_sf2_meta")?;
    services
        .set(Some("session.factory"), Some(SESSION_FACTORY))?
        .args(php_array![
            service("request_stack"),
            service("session.storage.factory"),
            php_array![service("session_listener"), "onSessionUsage"],
            service_closure("session.attribute_bag")
        ])?;
    services
        .set(Some("session.attribute_bag"), Some(ATTRIBUTE_BAG))?
        .share(false)?
        .args(php_array!["_sf2_attributes", false, param("kernel.debug")])?;
    services
        .set(
            Some("session.storage.factory.native"),
            Some(NATIVE_SESSION_STORAGE_FACTORY),
        )?
        .args(php_array![
            param("session.storage.options"),
            service("session.handler"),
            inline_service(Some(METADATA_BAG)).args(php_array![
                param("session.metadata.storage_key"),
                param("session.metadata.update_threshold"),
                param("session.metadata.cookie_lifetime"),
                service("clock").null_on_invalid()
            ])?,
            false
        ])?;
    services
        .set(
            Some("session.storage.factory.php_bridge"),
            Some(PHP_BRIDGE_SESSION_STORAGE_FACTORY),
        )?
        .args(php_array![
            service("session.handler"),
            inline_service(Some(METADATA_BAG)).args(php_array![
                param("session.metadata.storage_key"),
                param("session.metadata.update_threshold"),
                param("session.metadata.cookie_lifetime"),
                service("clock").null_on_invalid()
            ])?,
            false
        ])?;
    services
        .set(
            Some("session.storage.factory.mock_file"),
            Some(MOCK_FILE_SESSION_STORAGE_FACTORY),
        )?
        .args(php_array![
            "%kernel.cache_dir%/sessions",
            "MOCKSESSID",
            inline_service(Some(METADATA_BAG)).args(php_array![
                param("session.metadata.storage_key"),
                param("session.metadata.update_threshold"),
                param("session.metadata.cookie_lifetime"),
                service("clock").null_on_invalid()
            ])?
        ])?;
    services.alias("SessionHandlerInterface", "session.handler")?;
    services
        .set(Some("session.handler.native"), Some(STRICT_SESSION_HANDLER))?
        .args(php_array![inline_service(Some("SessionHandler"))])?;
    services
        .set(
            Some("session.handler.native_file"),
            Some(STRICT_SESSION_HANDLER),
        )?
        .args(php_array![
            inline_service(Some(NATIVE_FILE_SESSION_HANDLER))
                .args(php_array![param("session.save_path")])?
        ])?;
    services
        .set(
            Some("session.abstract_handler"),
            Some(ABSTRACT_SESSION_HANDLER),
        )?
        .factory(php_array![SESSION_HANDLER_FACTORY, "createHandler"])?
        .args(php_array![
            abstract_arg("A string or a connection object"),
            PhpArray::new()
        ])?
        .tag(
            "kernel.reset",
            php_array!["method" => "shutdown", "on_invalid" => "ignore", "on_shutdown" => "only"],
        )?;
    services.set(Some("session_listener"), Some(SESSION_LISTENER))?.args(php_array![service_locator(php_array!["session_factory" => service("session.factory").ignore_on_invalid(), "logger" => service("logger").ignore_on_invalid(), "session_collector" => service("data_collector.request.session_collector").ignore_on_invalid(), "request_stack" => service("request_stack").ignore_on_invalid()])?, param("kernel.debug"), param("session.storage.options")])?.tag("kernel.event_subscriber", PhpArray::new())?.tag("kernel.reset", php_array!["method" => "reset"])?;
    services.set(Some("session.marshaller"), Some(IDENTITY_MARSHALLER))?;
    services
        .set(
            Some("session.marshalling_handler"),
            Some(MARSHALLING_SESSION_HANDLER),
        )?
        .decorate(Some("session.handler"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![
            service("session.marshalling_handler.inner"),
            service("session.marshaller")
        ])?;
    services
        .set(
            Some("console.command.session_clear"),
            Some(SESSION_CLEAR_COMMAND),
        )?
        .args(php_array![service("session.handler")])?
        .tag("console.command", PhpArray::new())?;

    Ok(())
}
