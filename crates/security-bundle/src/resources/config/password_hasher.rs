//! The service definitions of `Resources/config/password_hasher.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/password_hasher.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const PASSWORD_HASHER_FACTORY: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactory";
const PASSWORD_HASHER_FACTORY_INTERFACE: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactoryInterface";
const PASSWORD_HASHER_LISTENER: &str =
    "Symfony\\Component\\Form\\Extension\\PasswordHasher\\EventListener\\PasswordHasherListener";
const PASSWORD_TYPE_PASSWORD_HASHER_EXTENSION: &str = "Symfony\\Component\\Form\\Extension\\PasswordHasher\\Type\\PasswordTypePasswordHasherExtension";
const USER_PASSWORD_HASHER: &str = "Symfony\\Component\\PasswordHasher\\Hasher\\UserPasswordHasher";
const USER_PASSWORD_HASHER_INTERFACE: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\UserPasswordHasherInterface";

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.password_hasher_factory"),
            Some(PASSWORD_HASHER_FACTORY),
        )?
        .args(php_array![PhpArray::new()])?;
    services.alias(
        PASSWORD_HASHER_FACTORY_INTERFACE,
        "security.password_hasher_factory",
    )?;
    services
        .set(
            Some("security.user_password_hasher"),
            Some(USER_PASSWORD_HASHER),
        )?
        .args(php_array![service("security.password_hasher_factory")])?;
    services.alias("security.password_hasher", "security.user_password_hasher")?;
    services.alias(USER_PASSWORD_HASHER_INTERFACE, "security.password_hasher")?;
    services
        .set(
            Some("form.listener.password_hasher"),
            Some(PASSWORD_HASHER_LISTENER),
        )?
        .args(php_array![
            service("security.password_hasher"),
            service("property_accessor").null_on_invalid()
        ])?
        .tag(
            "kernel.reset",
            php_array!["method" => "reset", "on_invalid" => "ignore"],
        )?;
    services
        .set(
            Some("form.type_extension.password.password_hasher"),
            Some(PASSWORD_TYPE_PASSWORD_HASHER_EXTENSION),
        )?
        .args(php_array![service("form.listener.password_hasher")])?
        .tag("form.type_extension", PhpArray::new())?;

    Ok(())
}
