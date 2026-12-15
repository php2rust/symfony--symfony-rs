//! Authenticator factories.
//!
//! Upstream: none

pub mod abstract_factory;
pub mod access_token_factory;
pub mod authenticator_factory_interface;
pub mod custom_authenticator_factory;
pub mod form_login_factory;
pub mod http_basic_factory;
pub mod login_link_factory;
pub mod login_throttling_factory;
pub mod remember_me_factory;

pub use abstract_factory::AbstractFactory;
pub use access_token_factory::AccessTokenFactory;
pub use authenticator_factory_interface::{AuthenticatorFactoryInterface, Authenticators};
pub use custom_authenticator_factory::CustomAuthenticatorFactory;
pub use form_login_factory::FormLoginFactory;
pub use http_basic_factory::HttpBasicFactory;
pub use login_link_factory::LoginLinkFactory;
pub use login_throttling_factory::LoginThrottlingFactory;
pub use remember_me_factory::RememberMeFactory;
