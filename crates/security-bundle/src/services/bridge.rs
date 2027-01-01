//! The constructors of `SecurityBundle`'s services that other packages'
//! classes make: `password_hasher.php` (the password hasher factory, the
//! user password hasher, the form `PasswordHasherListener` and its two
//! type extensions, with their static `getExtendedTypes()`) and
//! `templating_twig.php` (twig-bridge's `LogoutUrlExtension` and
//! `SecurityExtension`), and `security.impersonate_url_generator`.
//!
//! Upstream: none

#![expect(
    clippy::disallowed_types,
    reason = "services are shared (Arc), as PHP shares objects; twig's environment holds its extensions as Rc"
)]

use std::rc::Rc;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::exception::Result;
use symfony_form::dependency_injection::services::{extended_types, form_type_extension_value};
use symfony_form::extension::core::types::{form_type, password_type};
use symfony_form::extension::password_hasher::{
    FormTypePasswordHasherExtension, PasswordHasherListener, PasswordTypePasswordHasherExtension,
};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_kernel::services::argument;
use symfony_password_hasher::{
    HasherConfig, PasswordHasherFactory, PasswordHasherFactoryInterface, UserPasswordHasher,
    objects,
};
use symfony_property_access::dependency_injection::PropertyAccessorObject;
use symfony_security_core::authorization::AuthorizationChecker;
use symfony_security_core::validator::constraints::{UserPassword, UserPasswordValidator};
use symfony_security_csrf::values::{CSRF_TOKEN_MANAGER_INTERFACE, token_manager_of};
use symfony_security_http::http_utils::UrlGenerator;
use symfony_security_http::impersonate::ImpersonateUrlGenerator;
use symfony_security_http::impersonate::impersonate_url_generator::IMPERSONATE_URL_GENERATOR;
use symfony_security_http::logout::LogoutUrlGenerator;
use symfony_twig_bridge::extension::security_extension::SecurityChecker;
use symfony_twig_bridge::extension::{LogoutUrlExtension, SecurityExtension};
use symfony_twig_bridge::service::ExtensionObject;
use symfony_validator::dependency_injection::services::ConstraintValidatorObject;
use twig::extension::Extension;

use super::object::ServiceObject;
use super::{FIREWALL_MAP, add, optional, required, router, token_storage_of, type_error};
use crate::security::FirewallMap;

/// `PasswordHasherFactory::class`.
const PASSWORD_HASHER_FACTORY: &str =
    "Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactory";

/// `UserPasswordHasher::class`.
const USER_PASSWORD_HASHER: &str = "Symfony\\Component\\PasswordHasher\\Hasher\\UserPasswordHasher";

/// The interfaces of `PasswordHasherFactory`.
const PASSWORD_HASHER_FACTORY_INTERFACES: &[&str] =
    &["Symfony\\Component\\PasswordHasher\\Hasher\\PasswordHasherFactoryInterface"];

/// The interfaces of `UserPasswordHasher`.
const USER_PASSWORD_HASHER_INTERFACES: &[&str] =
    &["Symfony\\Component\\PasswordHasher\\Hasher\\UserPasswordHasherInterface"];

/// `AuthorizationCheckerInterface::class`.
const AUTHORIZATION_CHECKER_INTERFACE: &str =
    "Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface";

/// The `$passwordHashers` argument: option arrays (or hashers, which a
/// container cannot pass) by user class or name.
fn password_hashers(value: &Value) -> Result<Vec<(String, HasherConfig)>> {
    let Value::Array(hashers) = value else {
        return Err(type_error(
            PASSWORD_HASHER_FACTORY,
            0,
            "passwordHashers",
            "array",
            value,
        ));
    };
    hashers
        .iter()
        .map(|(key, config)| {
            let key = String::from_utf8_lossy(&key.bytes()).into_owned();
            match config {
                Value::Array(options) => Ok((
                    key,
                    HasherConfig::Options {
                        instance: None,
                        options: options.clone(),
                    },
                )),
                other => Err(type_error(
                    PASSWORD_HASHER_FACTORY,
                    0,
                    "passwordHashers",
                    "array",
                    other,
                )),
            }
        })
        .collect()
}

/// `UserPasswordValidator::class`.
const USER_PASSWORD_VALIDATOR: &str = UserPasswordValidator::CLASS;

/// Declares the constructors of these services to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    register_password_hashers(registry);
    register_user_password_validator(registry);
    register_twig(registry);
}

/// `security.validator.user_password` (`security.php`).
fn register_user_password_validator(registry: &mut ClassRegistry) {
    UserPassword::register();
    add(registry, USER_PASSWORD_VALIDATOR, |arguments| {
        let token_storage = required(
            arguments,
            USER_PASSWORD_VALIDATOR,
            0,
            "tokenStorage",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
            token_storage_of,
        )?;
        let hasher_factory = required(
            arguments,
            USER_PASSWORD_VALIDATOR,
            1,
            "hasherFactory",
            PASSWORD_HASHER_FACTORY_INTERFACES[0],
            ServiceObject::<dyn PasswordHasherFactoryInterface>::of,
        )?;
        Ok(ConstraintValidatorObject::value(
            USER_PASSWORD_VALIDATOR,
            Arc::new(UserPasswordValidator::new(token_storage, hasher_factory)),
        ))
    });
}

/// `password_hasher.php`.
fn register_password_hashers(registry: &mut ClassRegistry) {
    add(registry, PASSWORD_HASHER_FACTORY, |arguments| {
        let hashers = password_hashers(&argument(arguments, 0, "passwordHashers"))?;
        Ok(ServiceObject::with_methods(
            PASSWORD_HASHER_FACTORY,
            PASSWORD_HASHER_FACTORY_INTERFACES,
            Arc::new(PasswordHasherFactory::new(hashers))
                as Arc<dyn PasswordHasherFactoryInterface>,
            &[("getPasswordHasher", objects::get_password_hasher)],
        ))
    });
    add(registry, USER_PASSWORD_HASHER, |arguments| {
        let factory = required(
            arguments,
            USER_PASSWORD_HASHER,
            0,
            "hasherFactory",
            PASSWORD_HASHER_FACTORY_INTERFACES[0],
            ServiceObject::<dyn PasswordHasherFactoryInterface>::of,
        )?;
        Ok(ServiceObject::with_methods(
            USER_PASSWORD_HASHER,
            USER_PASSWORD_HASHER_INTERFACES,
            Arc::new(UserPasswordHasher::new(factory)),
            &[
                ("hashPassword", objects::hash_password),
                ("isPasswordValid", objects::is_password_valid),
                ("needsRehash", objects::needs_rehash),
            ],
        ))
    });
    add(registry, PasswordHasherListener::CLASS, |arguments| {
        let hasher = required(
            arguments,
            PasswordHasherListener::CLASS,
            0,
            "passwordHasher",
            USER_PASSWORD_HASHER_INTERFACES[0],
            ServiceObject::<UserPasswordHasher>::of,
        )?;
        let accessor = optional(
            arguments,
            PasswordHasherListener::CLASS,
            1,
            "propertyAccessor",
            "Symfony\\Component\\PropertyAccess\\PropertyAccessorInterface",
            PropertyAccessorObject::of,
        )?;
        Ok(ServiceObject::with_methods(
            PasswordHasherListener::CLASS,
            &[],
            Arc::new(PasswordHasherListener::new(
                hasher,
                accessor.map(|accessor| accessor as _),
            )),
            &[("reset", |listener, _| {
                listener.reset();
                Ok(Value::Null)
            })],
        ))
    });
    for (class, extended) in [
        (FormTypePasswordHasherExtension::CLASS, form_type::CLASS),
        (
            PasswordTypePasswordHasherExtension::CLASS,
            password_type::CLASS,
        ),
    ] {
        extended_types(registry, class, &[extended.to_owned()]);
        add(registry, class, move |arguments| {
            let listener = required(
                arguments,
                class,
                0,
                "passwordHasherListener",
                PasswordHasherListener::CLASS,
                ServiceObject::<PasswordHasherListener>::of,
            )?;
            Ok(form_type_extension_value(
                if class == FormTypePasswordHasherExtension::CLASS {
                    Arc::new(FormTypePasswordHasherExtension::new(listener))
                } else {
                    Arc::new(PasswordTypePasswordHasherExtension::new(listener))
                },
            ))
        });
    }
}

/// `security.impersonate_url_generator` and `templating_twig.php`.
#[expect(
    clippy::too_many_lines,
    reason = "one constructor per class, as the service files list them"
)]
fn register_twig(registry: &mut ClassRegistry) {
    add(registry, IMPERSONATE_URL_GENERATOR, |arguments| {
        let request_stack_value = argument(arguments, 0, "requestStack");
        let request_stack = RequestStackObject::stack(&request_stack_value).ok_or_else(|| {
            type_error(
                IMPERSONATE_URL_GENERATOR,
                0,
                "requestStack",
                "Symfony\\Component\\HttpFoundation\\RequestStack",
                &request_stack_value,
            )
        })?;
        let map = required(
            arguments,
            IMPERSONATE_URL_GENERATOR,
            1,
            "firewallMap",
            FIREWALL_MAP,
            ServiceObject::<FirewallMap>::of,
        )?;
        let token_storage = required(
            arguments,
            IMPERSONATE_URL_GENERATOR,
            2,
            "tokenStorage",
            "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
            token_storage_of,
        )?;
        let csrf_token_manager = optional(
            arguments,
            IMPERSONATE_URL_GENERATOR,
            4,
            "csrfTokenManager",
            CSRF_TOKEN_MANAGER_INTERFACE,
            token_manager_of,
        )?;
        Ok(ServiceObject::value(
            IMPERSONATE_URL_GENERATOR,
            &[],
            Arc::new(
                ImpersonateUrlGenerator::new(request_stack, map, token_storage)
                    .with_url_generator(
                        router(arguments, 3, "urlGenerator")
                            .map(|router| router as Arc<dyn UrlGenerator>),
                    )
                    .with_csrf_token_manager(csrf_token_manager),
            ),
        ))
    });
    add(registry, LogoutUrlExtension::CLASS, |arguments| {
        let generator = required(
            arguments,
            LogoutUrlExtension::CLASS,
            0,
            "generator",
            "Symfony\\Component\\Security\\Http\\Logout\\LogoutUrlGenerator",
            ServiceObject::<LogoutUrlGenerator>::of,
        )?;
        let csrf_field_attr = array(arguments, LogoutUrlExtension::CLASS, 1, "csrfFieldAttr")?;
        Ok(ExtensionObject::value(
            LogoutUrlExtension::CLASS,
            move || {
                let extension: Rc<dyn Extension> = Rc::new(
                    LogoutUrlExtension::new(Arc::clone(&generator))
                        .with_csrf_field_attr(csrf_field_attr.clone()),
                );
                Ok(extension)
            },
        ))
    });
    add(registry, SecurityExtension::CLASS, |arguments| {
        let checker = optional(
            arguments,
            SecurityExtension::CLASS,
            0,
            "securityChecker",
            AUTHORIZATION_CHECKER_INTERFACE,
            ServiceObject::<AuthorizationChecker>::of,
        )?;
        let generator = optional(
            arguments,
            SecurityExtension::CLASS,
            1,
            "impersonateUrlGenerator",
            "Symfony\\Component\\Security\\Http\\Impersonate\\ImpersonateUrlGenerator",
            ServiceObject::<ImpersonateUrlGenerator>::of,
        )?;
        let csrf_field_attr = array(arguments, SecurityExtension::CLASS, 2, "csrfFieldAttr")?;
        Ok(ExtensionObject::value(
            SecurityExtension::CLASS,
            move || {
                let extension: Rc<dyn Extension> = Rc::new(
                    SecurityExtension::new(
                        checker.clone().map(SecurityChecker::with_guest_checker),
                        generator.clone(),
                    )
                    .with_csrf_field_attr(csrf_field_attr.clone()),
                );
                Ok(extension)
            },
        ))
    });
}

/// An `array` argument that is `[]` by default.
fn array(arguments: &PhpArray, class: &str, position: i64, name: &str) -> Result<PhpArray> {
    match argument(arguments, position, name) {
        Value::Null => Ok(PhpArray::new()),
        Value::Array(array) => Ok(array),
        given => Err(type_error(class, position, name, "array", &given)),
    }
}
