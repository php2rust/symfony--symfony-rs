//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\form_csrf.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/form_csrf.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, param, service};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services
        .set(
            Some("form.type_extension.csrf"),
            Some("Symfony\\Component\\Form\\Extension\\Csrf\\Type\\FormTypeCsrfExtension"),
        )?
        .args(php_array![
            service("security.csrf.token_manager"),
            param("form.type_extension.csrf.enabled"),
            param("form.type_extension.csrf.field_name"),
            service("translator").null_on_invalid(),
            param("validator.translation_domain"),
            service("form.server_params"),
            param("form.type_extension.csrf.field_attr"),
            param(".form.type_extension.csrf.token_id"),
        ])?
        .tag("form.type_extension", PhpArray::new())?;

    Ok(())
}
