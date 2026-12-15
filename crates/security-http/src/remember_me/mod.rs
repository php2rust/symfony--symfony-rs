//! Remember-me: the cookie's details, the signature and persistent
//! handlers, and the listener that sends the cookie.
//!
//! Upstream: none

pub mod abstract_remember_me_handler;
pub mod persistent_remember_me_handler;
pub mod remember_me_details;
pub mod remember_me_handler_interface;
pub mod response_listener;
pub mod signature_remember_me_handler;

pub use abstract_remember_me_handler::{AbstractRememberMeHandler, RememberMeOptions};
pub use persistent_remember_me_handler::PersistentRememberMeHandler;
pub use remember_me_details::RememberMeDetails;
pub use remember_me_handler_interface::RememberMeHandlerInterface;
pub use response_listener::ResponseListener;
pub use signature_remember_me_handler::SignatureRememberMeHandler;
