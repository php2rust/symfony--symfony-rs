//! Port of Symfony\Contracts\Service\ShutdownInterface.php: resets an
//! object and optionally releases its resources.
//!
//! PHP's interface adds an optional argument to `reset()`. A Rust trait
//! cannot change the parent's method, so [`ShutdownInterface::shutdown`]
//! is `reset(true)`, and [`ResetInterface::reset`] is `reset(false)`.
//!
//! Upstream: symfony/service-contracts ShutdownInterface.php

use crate::reset_interface::ResetInterface;

/// `ShutdownInterface::class`.
pub const SHUTDOWN_INTERFACE: &str = "Symfony\\Contracts\\Service\\ShutdownInterface";

/// `ShutdownInterface`. After [`ResetInterface::reset`], the object must
/// remain usable.
pub trait ShutdownInterface: ResetInterface {
    /// `reset(true)`: the object won't be used again. Implementations can
    /// then close resources and break circular references.
    fn shutdown(&self);
}
