//! Port of `Symfony\Component\Messenger\Message\DefaultStampsProviderInterface`:
//! a message that gives the stamps to add to its envelope.
//!
//! A message is a [`php2rs_compatibility_tools::value::Object`], so `$message instanceof
//! DefaultStampsProviderInterface` is a lookup: each message type that
//! implements the trait is registered once with
//! [`register_default_stamps_provider`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Message/DefaultStampsProviderInterface.php

use std::sync::{PoisonError, RwLock};

use php2rs_compatibility_tools::value::Object;
use php2rs_compatibility_tools::value::value::PhpObject;

use crate::stamp::Stamp;

/// `DefaultStampsProviderInterface`.
pub trait DefaultStampsProviderInterface: PhpObject {
    /// `getDefaultStamps()`: the stamps to add to the envelope when it
    /// has none of the same class.
    fn get_default_stamps(&self) -> Vec<Stamp>;
}

type Provider = fn(&Object) -> Option<Vec<Stamp>>;

static PROVIDERS: RwLock<Vec<Provider>> = RwLock::new(Vec::new());

fn provider_of<T: DefaultStampsProviderInterface>(message: &Object) -> Option<Vec<Stamp>> {
    message
        .downcast_ref::<T>()
        .map(DefaultStampsProviderInterface::get_default_stamps)
}

/// Makes `T` a `DefaultStampsProviderInterface` for
/// [`default_stamps_of`]. Registering a type twice has no effect.
pub fn register_default_stamps_provider<T: DefaultStampsProviderInterface>() {
    let provider: Provider = provider_of::<T>;
    let mut providers = PROVIDERS.write().unwrap_or_else(PoisonError::into_inner);
    if !providers.iter().any(|p| std::ptr::fn_addr_eq(*p, provider)) {
        providers.push(provider);
    }
}

/// `$message instanceof DefaultStampsProviderInterface ?
/// $message->getDefaultStamps() : null`.
pub fn default_stamps_of(message: &Object) -> Option<Vec<Stamp>> {
    PROVIDERS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find_map(|provider| provider(message))
}
