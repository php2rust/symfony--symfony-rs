//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\session.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/session.php

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, inline_service, param, service, service_locator,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
#[expect(clippy::too_many_lines, reason = "upstream's service list")]
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    container
        .parameters()
        .set("session.metadata.storage_key", "_sf2_meta")?;
    let services = container.services()?;
    services
        .set(
            Some("session.factory"),
            Some("Symfony\\Component\\HttpFoundation\\Session\\SessionFactory"),
        )?
        .args(php_array![
            service("request_stack"),
            service("session.storage.factory"),
            php_array![service("session_listener"), "onSessionUsage"],
        ])?;
    services
        .set(
            Some("session.storage.factory.native"),
            Some(
                "Symfony\\Component\\HttpFoundation\\Session\\Storage\\NativeSessionStorageFactory",
            ),
        )?
        .args(php_array![
            param("session.storage.options"),
            service("session.handler"),
            inline_service(Some(
                "Symfony\\Component\\HttpFoundation\\Session\\Storage\\MetadataBag"
            ))
            .args(php_array![
                param("session.metadata.storage_key"),
                param("session.metadata.update_threshold"),
                param("session.metadata.cookie_lifetime"),
            ])?,
            false,
        ])?;
    services
        .set(Some("session.storage.factory.php_bridge"), Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\PhpBridgeSessionStorageFactory"))?
        .args(php_array![
            service("session.handler"),
            inline_service(Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\MetadataBag"))
                .args(php_array![
                    param("session.metadata.storage_key"),
                    param("session.metadata.update_threshold"),
                    param("session.metadata.cookie_lifetime"),
                ])?,
            false,
        ])?;
    services
        .set(Some("session.storage.factory.mock_file"), Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\MockFileSessionStorageFactory"))?
        .args(php_array![
            "%kernel.cache_dir%/sessions",
            "MOCKSESSID",
            inline_service(Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\MetadataBag"))
                .args(php_array![
                    param("session.metadata.storage_key"),
                    param("session.metadata.update_threshold"),
                    param("session.metadata.cookie_lifetime"),
                ])?,
        ])?;
    services.alias("SessionHandlerInterface", "session.handler")?;
    services
        .set(Some("session.handler.native"), Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\StrictSessionHandler"))?
        .args(php_array![inline_service(Some("SessionHandler"))])?;
    services
        .set(Some("session.handler.native_file"), Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\StrictSessionHandler"))?
        .args(php_array![
            inline_service(Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\NativeFileSessionHandler"))
                .args(php_array![param("session.save_path")])?,
        ])?;
    services
        .set(Some("session.abstract_handler"), Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\AbstractSessionHandler"))?
        .factory(php_array![
            "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\SessionHandlerFactory",
            "createHandler",
        ])?
        .args(php_array![
            abstract_arg("A string or a connection object"),
            PhpArray::new(),
        ])?;
    services
        .set(Some("session_listener"), Some("Symfony\\Component\\HttpKernel\\EventListener\\SessionListener"))?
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
    services.set(
        Some("session.marshaller"),
        Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\IdentityMarshaller"),
    )?;
    services
        .set(Some("session.marshalling_handler"), Some("Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\MarshallingSessionHandler"))?
        .decorate(Some("session.handler"), None, 0, InvalidBehavior::Exception)?
        .args(php_array![
            service("session.marshalling_handler.inner"),
            service("session.marshaller"),
        ])?;

    Ok(())
}
