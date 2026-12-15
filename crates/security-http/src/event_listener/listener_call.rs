//! What the security listeners share when the event dispatcher calls
//! them: the event as its own type, and the error a listener throws.
//!
//! Upstream: none

use symfony_event_dispatcher::{EventObject, Throwable};
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_security_core::Error;

/// A security-core error as the dispatcher's throwable: the authenticator
/// manager finds an `AuthenticationException` in it.
pub fn thrown(e: Error) -> Throwable {
    Box::new(e)
}

/// The event as `T`, or the `TypeError` PHP throws for another event.
///
/// # Errors
///
/// The `TypeError`.
pub fn event_as<'a, T: EventObject>(
    event: &'a mut dyn EventObject,
    listener: &str,
    method: &str,
    class: &str,
) -> Result<&'a mut T, Throwable> {
    let given = event.class();
    event.downcast_mut::<T>().ok_or_else(|| {
        Box::new(PhpException::new(
            PhpClass::TypeError,
            format!(
                "{listener}::{method}(): Argument #1 ($event) must be of type {class}, {given} given"
            ),
        )) as Throwable
    })
}
