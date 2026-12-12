//! Port of Symfony\Component\Security\Http\Firewall\FirewallListenerInterface.php
//! and AbstractListener.php: a listener a firewall calls on the main
//! request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Firewall/FirewallListenerInterface.php Firewall/AbstractListener.php

use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;

/// `interface FirewallListenerInterface`; `getPriority()` defaults to
/// `AbstractListener`'s `0`.
pub trait FirewallListenerInterface: Send + Sync {
    /// `supports($request)`: whether the listener applies to the request;
    /// `None` when it can only tell lazily (it then runs).
    fn supports(&self, request: &RequestHandle) -> Result<Option<bool>, Throwable>;

    /// `authenticate($event)`: does whatever is required to authenticate
    /// the request, typically calling `$event->setResponse()` internally.
    fn authenticate(&self, event: &mut RequestEvent) -> Result<(), Throwable>;

    /// `static getPriority()`: the higher, the earlier the listener runs.
    fn get_priority(&self) -> i64 {
        0
    }
}
