//! Login links: links that log a user in once, signed with the user's
//! properties.
//!
//! Upstream: none

pub mod exception;
pub mod login_link_details;
pub mod login_link_handler;
#[cfg(feature = "notifier")]
pub mod login_link_notification;

pub use login_link_details::LoginLinkDetails;
pub use login_link_handler::{
    LoginLinkHandler, LoginLinkHandlerInterface, LoginLinkOptions, LoginLinkUrlGenerator,
};
