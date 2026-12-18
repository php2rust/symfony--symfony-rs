//! Port of Symfony\Contracts\Service\ServiceSubscriberTrait.php, which
//! upstream deprecates for `ServiceMethodsSubscriberTrait`: its
//! `getSubscribedServices()` over class metadata.
//!
//! It is `ServiceMethodsSubscriberTrait` without the properties: only
//! methods with `#[SubscribedService]` subscribe, with the same checks and
//! messages. [`crate::service_methods_subscriber::subscribed_services`]
//! answers for a class that uses either trait. PHP triggers the
//! deprecation when it loads the trait, so once per process; here it is
//! triggered once, the first time a class that uses the trait is read.
//! `setContainer()` is a `#[Required]` method of the class metadata, which
//! `AutowireRequiredMethodsPass` calls.
//!
//! Upstream: symfony/service-contracts ServiceSubscriberTrait.php

use std::sync::Once;

use symfony_deprecation_contracts::trigger_deprecation;

/// `ServiceSubscriberTrait::class`.
pub const SERVICE_SUBSCRIBER_TRAIT: &str = "Symfony\\Contracts\\Service\\ServiceSubscriberTrait";

/// The deprecation PHP triggers when it loads the trait.
pub(crate) fn trigger_deprecation_once() {
    static LOADED: Once = Once::new();
    LOADED.call_once(|| {
        trigger_deprecation(
            b"symfony/contracts",
            b"v3.5",
            format!(
                "\"{SERVICE_SUBSCRIBER_TRAIT}\" is deprecated, use \"ServiceMethodsSubscriberTrait\" instead."
            )
            .as_bytes(),
        );
    });
}
