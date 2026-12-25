//! Port of Symfony\Bundle\SecurityBundle\Resources\config\password_hasher.php: the
//! service definitions `SecurityExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle Resources/config/password_hasher.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php_value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("security.password_hasher_factory"),
            Some("Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactory"),
        )?
        .args(php_array![PhpArray::new()])?;
    services.alias(
        "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactoryInterface",
        "security.password_hasher_factory",
    )?;
    services
        .set(
            Some("security.user_password_hasher"),
            Some("Symfony\\Component\\PasswordHasher\\Hasher\\UserPasswordHasher"),
        )?
        .args(php_array![service("security.password_hasher_factory")])?;
    services.alias("security.password_hasher", "security.user_password_hasher")?;
    services.alias(
        "Symfony\\Component\\PasswordHasher\\Hasher\\UserPasswordHasherInterface",
        "security.password_hasher",
    )?;
    services
        .set(Some("form.listener.password_hasher"), Some("Symfony\\Component\\Form\\Extension\\PasswordHasher\\EventListener\\PasswordHasherListener"))?
        .args(php_array![service("security.password_hasher"), service("property_accessor").null_on_invalid()])?
        .tag("kernel.reset", php_array!["method" => "reset", "on_invalid" => "ignore"])?;
    services
        .set(Some("form.type_extension.form.password_hasher"), Some("Symfony\\Component\\Form\\Extension\\PasswordHasher\\Type\\FormTypePasswordHasherExtension"))?
        .args(php_array![service("form.listener.password_hasher")])?
        .tag("form.type_extension", php_array!["extended-type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\FormType"])?;
    services
        .set(Some("form.type_extension.password.password_hasher"), Some("Symfony\\Component\\Form\\Extension\\PasswordHasher\\Type\\PasswordTypePasswordHasherExtension"))?
        .args(php_array![service("form.listener.password_hasher")])?
        .tag("form.type_extension", php_array!["extended-type" => "Symfony\\Component\\Form\\Extension\\Core\\Type\\PasswordType"])?;

    Ok(())
}
