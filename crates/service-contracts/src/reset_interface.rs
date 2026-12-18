//! Port of Symfony\Contracts\Service\ResetInterface.php: puts an object
//! back to its initial state.
//!
//! When `reset()` is called on an object, it should be put back to its
//! initial state: its internal buffers are cleared and the call is passed
//! on to its internal dependencies. A service container calls it to
//! recycle services between requests in the same process loop.
//!
//! Upstream: symfony/service-contracts ResetInterface.php

/// `ResetInterface::class`.
pub const RESET_INTERFACE: &str = "Symfony\\Contracts\\Service\\ResetInterface";

/// `ResetInterface`. A service that a container shares changes its
/// state through interior mutability, so `reset()` takes `&self`.
pub trait ResetInterface {
    /// `reset()`.
    fn reset(&self);
}
