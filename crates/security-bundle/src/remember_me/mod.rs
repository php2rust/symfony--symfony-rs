//! RememberMe/: the remember-me handler of the current firewall.
//!
//! Upstream: none

pub mod decorated_remember_me_handler;
pub mod firewall_aware_remember_me_handler;

pub use decorated_remember_me_handler::DecoratedRememberMeHandler;
pub use firewall_aware_remember_me_handler::FirewallAwareRememberMeHandler;
