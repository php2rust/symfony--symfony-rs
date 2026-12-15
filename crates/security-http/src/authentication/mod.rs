//! Authentication helpers.
//!
//! Upstream: none

pub mod authentication_handlers;
pub mod authentication_utils;
pub mod authenticator_manager;
pub mod custom_authentication_failure_handler;
pub mod custom_authentication_success_handler;
pub mod default_authentication_failure_handler;
pub mod default_authentication_success_handler;
pub mod expose_security_level;

pub use authentication_handlers::{
    AuthenticationFailureHandlerInterface, AuthenticationSuccessHandlerInterface,
};
pub use authentication_utils::AuthenticationUtils;
pub use authenticator_manager::{
    AuthenticatorInterface, AuthenticatorManager, AuthenticatorManagerInterface,
    AuthenticatorObject, UserAuthenticatorInterface, undecorated,
};
pub use custom_authentication_failure_handler::CustomAuthenticationFailureHandler;
pub use custom_authentication_success_handler::CustomAuthenticationSuccessHandler;
pub use default_authentication_failure_handler::DefaultAuthenticationFailureHandler;
pub use default_authentication_success_handler::DefaultAuthenticationSuccessHandler;
pub use expose_security_level::ExposeSecurityLevel;
