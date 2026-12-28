//! Port of Symfony\Contracts\Service\ServiceMethodsSubscriberTrait.php:
//! its `getSubscribedServices()` over class metadata.
//!
//! PHP reflects the class that uses the trait. Here the
//! [`ClassRegistry`] gives its methods and properties. Two adaptations:
//! a method is never a generator or internal (the metadata has no such
//! flags, and a user class's method with no body is neither), and a
//! property has no get hook (the metadata has no hooks), so
//! `#[SubscribedService]` on a property always throws, as PHP does for a
//! property without a hook.
//!
//! Upstream: symfony/service-contracts ServiceMethodsSubscriberTrait.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_service_contracts::attribute::SubscribedService;

use crate::class_metadata::{ClassMetadata, ClassRegistry};
use crate::compiler::SUBSCRIBED_SERVICE;
use crate::{Error, Result};

/// `ServiceMethodsSubscriberTrait::class`.
pub const SERVICE_METHODS_SUBSCRIBER_TRAIT: &str =
    "Symfony\\Contracts\\Service\\ServiceMethodsSubscriberTrait";

/// `$class::getSubscribedServices()` when `$class` or a parent uses the
/// trait: `None` when the first class up the chain that declares the
/// method does not use the trait (its method is PHP code).
pub fn subscribed_services(registry: &ClassRegistry, class: &str) -> Option<Result<PhpArray>> {
    let mut current = registry.class(class);
    while let Some(c) = current {
        if uses_trait(&c, SERVICE_METHODS_SUBSCRIBER_TRAIT) {
            return Some(trait_services(registry, &c, true));
        }
        if uses_trait(&c, crate::service_subscriber::SERVICE_SUBSCRIBER_TRAIT) {
            crate::service_subscriber::trigger_deprecation_once();
            return Some(trait_services(registry, &c, false));
        }
        if c.declared_method("getSubscribedServices").is_some() {
            return None;
        }
        current = c.parent.as_deref().and_then(|p| registry.class(p));
    }
    None
}

fn uses_trait(class: &ClassMetadata, trait_: &str) -> bool {
    class
        .traits
        .iter()
        .any(|t| t.trim_start_matches('\\') == trait_)
}

/// The trait's method, `self::class` being `class`. The deprecated
/// `ServiceSubscriberTrait` reads only methods (`with_properties` is
/// `false`); `ServiceMethodsSubscriberTrait` reads properties too.
pub(crate) fn trait_services(
    registry: &ClassRegistry,
    class: &ClassMetadata,
    with_properties: bool,
) -> Result<PhpArray> {
    let this = class.name.as_str();
    // `method_exists(get_parent_class(self::class) ?: '', __FUNCTION__) ? parent::getSubscribedServices() : []`
    let mut services = match class.parent.as_deref() {
        None => PhpArray::new(),
        Some(parent) => match subscribed_services(registry, parent) {
            Some(services) => services?,
            None => match registry
                .class(parent)
                .and_then(|p| registry.find_method(&p, "getSubscribedServices"))
            {
                None => PhpArray::new(),
                Some((_, method)) => match method.returns {
                    Some(Value::Array(services)) => services,
                    _ => {
                        return Err(Error::logic(format!(
                            "Calling \"{parent}::getSubscribedServices()\" needs PHP code to run, which this build-time port does not do; the class metadata must give its return value."
                        )));
                    }
                },
            },
        },
    };

    let methods = class.methods.iter().map(|m| (true, &m.name, &m.attributes));
    let properties = class
        .properties
        .iter()
        .filter(|_| with_properties)
        .map(|p| (false, &p.name, &p.attributes));
    for (is_method, name, attributes) in methods.chain(properties) {
        let Some(attribute) = attributes
            .iter()
            .find(|a| a.class.trim_start_matches('\\') == SUBSCRIBED_SERVICE)
        else {
            continue;
        };

        let (autowire_type, default_key) = if is_method {
            let method = class.declared_method(name).cloned().unwrap_or_default();
            let required = method
                .parameters
                .iter()
                .filter(|p| !p.is_optional && !p.is_variadic)
                .count();
            if method.is_static || method.is_abstract || required > 0 {
                return Err(Error::logic(format!(
                    "Cannot use \"{SUBSCRIBED_SERVICE}\" on method \"{this}::{name}()\" (can only be used on non-static, non-abstract methods with no parameters)."
                )));
            }
            let Some(autowire_type) = method.return_type else {
                return Err(Error::logic(format!(
                    "Cannot use \"{SUBSCRIBED_SERVICE}\" on methods without a return type in \"{name}::{this}()\"."
                )));
            };
            (autowire_type, format!("{this}::{name}"))
        } else {
            return Err(Error::logic(format!(
                "Cannot use \"{SUBSCRIBED_SERVICE}\" on property \"{this}::${name}\" (can only be used on properties with a get hook)."
            )));
        };

        let attribute = SubscribedService::from_arguments(&attribute.arguments);
        let (type_name, allows_null) = type_name_and_null(&autowire_type);
        let key = attribute.key.unwrap_or(default_key);
        let type_ = attribute.type_.unwrap_or(type_name);
        let nullable = attribute.nullable || allows_null;

        if attribute.attributes.is_empty() {
            let prefix = if nullable { "?" } else { "" };
            services.insert(key.as_str(), Value::from(format!("{prefix}{type_}")));
        } else {
            let _ = services.push(
                SubscribedService {
                    key: Some(key),
                    type_: Some(type_),
                    nullable,
                    attributes: attribute.attributes,
                }
                .to_value(),
            );
        }
    }

    Ok(services)
}

/// `$autowireType instanceof \ReflectionNamedType ? $autowireType->getName() : (string) $autowireType`
/// and `$autowireType->allowsNull()`, from the type's declaration.
fn type_name_and_null(declared: &str) -> (String, bool) {
    let declared = declared.trim();
    if let Some(name) = declared.strip_prefix('?') {
        return (name.to_string(), true);
    }
    let parts: Vec<&str> = declared
        .split(['|', '&', '(', ')'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let allows_null = parts
        .iter()
        .any(|p| p.eq_ignore_ascii_case("null") || p.eq_ignore_ascii_case("mixed"));
    (declared.to_string(), allows_null)
}
