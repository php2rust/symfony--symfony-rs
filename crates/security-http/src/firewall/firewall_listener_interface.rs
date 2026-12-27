//! Port of Symfony\Component\Security\Http\Firewall\FirewallListenerInterface.php
//! and AbstractListener.php: a listener a firewall calls on the main
//! request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/FirewallListenerInterface.php Firewall/AbstractListener.php

use std::any::Any;
use std::sync::Arc;

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;

use crate::attribute::FirewallListenerOrder;

/// `interface FirewallListenerInterface`; `getPriority()` defaults to
/// `AbstractListener`'s `0`.
pub trait FirewallListenerInterface: Any + Send + Sync {
    /// The listener's class, as `$listener::class` gives it.
    fn class(&self) -> &'static str;

    /// `supports($request)`: whether the listener applies to the request;
    /// `None` when it can only tell lazily (it then runs).
    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable>;

    /// `authenticate($event)`: does whatever is required to authenticate
    /// the request, typically calling `$event->setResponse()` internally.
    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable>;

    /// The `#[FirewallListenerOrder]` attribute of the class.
    fn order(&self) -> FirewallListenerOrder {
        FirewallListenerOrder::default()
    }

    /// `static getPriority()`: the higher, the earlier the listener runs.
    fn get_priority(&self) -> i64 {
        0
    }
}

impl dyn FirewallListenerInterface {
    /// `$listener instanceof T`, as the listener itself.
    pub fn downcast_ref<T: FirewallListenerInterface>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref()
    }
}

/// `$listener instanceof T`, as a shared `T`.
pub fn downcast<T: FirewallListenerInterface>(
    listener: &Arc<dyn FirewallListenerInterface>,
) -> Option<Arc<T>> {
    let any: Arc<dyn Any + Send + Sync> = Arc::clone(listener) as Arc<dyn Any + Send + Sync>;
    any.downcast::<T>().ok()
}
