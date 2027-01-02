//! Port of Symfony\Component\Security\Core\Authentication\Token.
//!
//! Upstream: none

pub mod abstract_token;
pub mod application_token;
pub(crate) mod macros;
pub mod null_token;
pub mod pre_authenticated_token;
pub mod remember_me_token;
pub mod storage;
pub mod switch_user_token;
pub mod token_interface;
pub mod username_password_token;

pub use abstract_token::{AbstractToken, AbstractTokenSubclass};
pub use application_token::ApplicationToken;
pub use null_token::NullToken;
pub use pre_authenticated_token::PreAuthenticatedToken;
pub use remember_me_token::RememberMeToken;
pub use switch_user_token::SwitchUserToken;
pub use token_interface::{TokenInterface, TokenRef};
pub use username_password_token::UsernamePasswordToken;
