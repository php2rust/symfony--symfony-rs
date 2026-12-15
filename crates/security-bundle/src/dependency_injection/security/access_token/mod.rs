//! The token handler factories of the `access_token` authenticator.
//!
//! Upstream: none

pub mod cas_token_handler_factory;
pub mod o_auth2_token_handler_factory;
pub mod oidc_token_handler_factory;
pub mod oidc_user_info_token_handler_factory;
pub mod service_token_handler_factory;
pub mod token_handler_factory_interface;

pub use cas_token_handler_factory::CasTokenHandlerFactory;
pub use o_auth2_token_handler_factory::OAuth2TokenHandlerFactory;
pub use oidc_token_handler_factory::OidcTokenHandlerFactory;
pub use oidc_user_info_token_handler_factory::OidcUserInfoTokenHandlerFactory;
pub use service_token_handler_factory::ServiceTokenHandlerFactory;
pub use token_handler_factory_interface::{TokenHandlerFactoryInterface, TokenHandlerNodeBuilder};
