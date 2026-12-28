//! Port of Symfony\Bundle\FrameworkBundle\Resources\config\security_csrf.php: the
//! service definitions `FrameworkExtension` loads from it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Resources/config/security_csrf.php

#![expect(
    clippy::doc_markdown,
    reason = "the Upstream line names files as scripts/sources.sh reads them"
)]

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, abstract_arg, service,
};
use symfony_dependency_injection::{InvalidBehavior, Result};

/// `return static function (ContainerConfigurator $container) { ... }`.
pub(super) fn configure(container: &ContainerConfigurator) -> Result<()> {
    let services = container.services()?;
    services.set(
        Some("security.csrf.token_generator"),
        Some("Symfony\\Component\\Security\\Csrf\\TokenGenerator\\UriSafeTokenGenerator"),
    )?;
    services.alias(
        "Symfony\\Component\\Security\\Csrf\\TokenGenerator\\TokenGeneratorInterface",
        "security.csrf.token_generator",
    )?;
    services
        .set(
            Some("security.csrf.token_storage"),
            Some("Symfony\\Component\\Security\\Csrf\\TokenStorage\\SessionTokenStorage"),
        )?
        .args(php_array![service("request_stack")])?;
    services.alias(
        "Symfony\\Component\\Security\\Csrf\\TokenStorage\\TokenStorageInterface",
        "security.csrf.token_storage",
    )?;
    services
        .set(
            Some("security.csrf.token_manager"),
            Some("Symfony\\Component\\Security\\Csrf\\CsrfTokenManager"),
        )?
        .args(php_array![
            service("security.csrf.token_generator"),
            service("security.csrf.token_storage"),
            service("request_stack").ignore_on_invalid(),
        ])?;
    services.alias(
        "Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
        "security.csrf.token_manager",
    )?;
    services
        .set(
            Some("twig.runtime.security_csrf"),
            Some("Symfony\\Bridge\\Twig\\Extension\\CsrfRuntime"),
        )?
        .args(php_array![service("security.csrf.token_manager")])?
        .tag("twig.runtime", PhpArray::new())?;
    services
        .set(
            Some("twig.extension.security_csrf"),
            Some("Symfony\\Bridge\\Twig\\Extension\\CsrfExtension"),
        )?
        .tag("twig.extension", PhpArray::new())?;
    services
        .set(
            Some("security.csrf.same_origin_token_manager"),
            Some("Symfony\\Component\\Security\\Csrf\\SameOriginCsrfTokenManager"),
        )?
        .decorate(
            Some("security.csrf.token_manager"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .args(php_array![
            service("request_stack"),
            service("logger").null_on_invalid(),
            service(".inner"),
            abstract_arg("framework.csrf_protection.stateless_token_ids"),
            abstract_arg("framework.csrf_protection.check_header"),
            abstract_arg("framework.csrf_protection.cookie_name"),
        ])?
        .tag("monolog.logger", php_array!["channel" => "request"])?;
    services
        .set(
            Some("security.csrf.same_origin_listener"),
            Some("Symfony\\Component\\Security\\Csrf\\SameOriginCsrfListener"),
        )?
        .args(php_array![abstract_arg(
            "framework.csrf_protection.cookie_name"
        ),])?
        .tag(
            "kernel.event_listener",
            php_array![
                "event" => "kernel.response",
                "method" => "onKernelResponse",
            ],
        )?;

    Ok(())
}
