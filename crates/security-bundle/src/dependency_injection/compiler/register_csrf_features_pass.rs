//! Port of Symfony\Bundle\SecurityBundle\DependencyInjection\Compiler\RegisterCsrfFeaturesPass.php:
//! registers the CSRF protection listeners when CSRF is enabled.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-bundle DependencyInjection/Compiler/RegisterCsrfFeaturesPass.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{
    ContainerBuilder, InvalidBehavior, Parameter, Reference, Result,
};

use super::pass;
use crate::dependency_injection::security_extension::{ref_value, string};

/// `CsrfProtectionListener::class`.
const CSRF_PROTECTION_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\CsrfProtectionListener";
/// `IsCsrfTokenValidAttributeListener::class`.
const IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\IsCsrfTokenValidAttributeListener";
/// `ClearableTokenStorageInterface::class`.
const CLEARABLE_TOKEN_STORAGE_INTERFACE: &str =
    "Symfony\\Component\\Security\\Csrf\\TokenStorage\\ClearableTokenStorageInterface";
/// `CsrfTokenClearingLogoutListener::class`.
const CSRF_TOKEN_CLEARING_LOGOUT_LISTENER: &str =
    "Symfony\\Component\\Security\\Http\\EventListener\\CsrfTokenClearingLogoutListener";

pass!(
    /// `class RegisterCsrfFeaturesPass implements CompilerPassInterface`.
    RegisterCsrfFeaturesPass,
    "Symfony\\Bundle\\SecurityBundle\\DependencyInjection\\Compiler\\RegisterCsrfFeaturesPass"
);

impl CompilerPassInterface for RegisterCsrfFeaturesPass {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn process(&mut self, container: &mut ContainerBuilder) -> Result<()> {
        register_csrf_protection_listener(container)?;
        register_logout_handler(container)?;
        configure_csrf_field_attr(container)
    }
}

/// `registerCsrfProtectionListener()`.
fn register_csrf_protection_listener(container: &mut ContainerBuilder) -> Result<()> {
    if !container.has("security.authenticator.manager")
        || !container.has("security.csrf.token_manager")
    {
        return Ok(());
    }

    container
        .register(
            "security.listener.csrf_protection",
            Some(CSRF_PROTECTION_LISTENER),
        )?
        .add_argument(ref_value("security.csrf.token_manager"))
        .add_tag("kernel.event_subscriber", PhpArray::new());

    container
        .register(
            "controller.is_csrf_token_valid_attribute_listener",
            Some(IS_CSRF_TOKEN_VALID_ATTRIBUTE_LISTENER),
        )?
        .add_argument(ref_value("security.csrf.token_manager"))
        .add_argument(Value::from(Reference::with_behavior(
            "security.is_csrf_token_valid_attribute_expression_language",
            InvalidBehavior::Null,
        )))
        .add_tag("kernel.event_subscriber", PhpArray::new());
    Ok(())
}

/// `registerLogoutHandler()`.
fn register_logout_handler(container: &mut ContainerBuilder) -> Result<()> {
    if !container.has("security.logout_listener") || !container.has("security.csrf.token_storage") {
        return Ok(());
    }

    let csrf_token_storage = container.find_definition("security.csrf.token_storage")?;
    let class = csrf_token_storage
        .class()
        .map_or(Value::Null, |c| Value::from(c.as_str()));
    let class = string(&container.get_parameter_bag().resolve_value(&class, &[])?);

    // is_subclass_of(): an implementation, not the interface itself.
    if class == CLEARABLE_TOKEN_STORAGE_INTERFACE
        || !container
            .class_registry()
            .is_a(&class, CLEARABLE_TOKEN_STORAGE_INTERFACE)
    {
        return Ok(());
    }

    container
        .register(
            "security.logout.listener.csrf_token_clearing",
            Some(CSRF_TOKEN_CLEARING_LOGOUT_LISTENER),
        )?
        .add_argument(ref_value("security.csrf.token_storage"))
        .add_tag("kernel.event_subscriber", PhpArray::new());
    Ok(())
}

/// `configureCsrfFieldAttr()`: the logout and impersonation buttons, also in
/// the web debug toolbar, render their CSRF field with the same attributes
/// as forms.
fn configure_csrf_field_attr(container: &mut ContainerBuilder) -> Result<()> {
    if !container.has_parameter("form.type_extension.csrf.field_attr") {
        return Ok(());
    }

    for (id, index) in [
        ("twig.extension.logout_url", 1),
        ("twig.extension.security", 2),
        ("data_collector.security", 9),
    ] {
        if container.has_definition(id) {
            container.get_definition(id)?.replace_argument(
                index,
                Value::from(Parameter::new("form.type_extension.csrf.field_attr")),
            )?;
        }
    }
    Ok(())
}
