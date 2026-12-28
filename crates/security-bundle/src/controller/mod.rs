//! The bundle's controllers (`Controller/`).
//!
//! Upstream: none

#[cfg(feature = "oidc")]
pub mod oidc_login_back_channel_logout_controller;
pub mod oidc_login_start_controller;
pub mod protected_resource_metadata_controller;

#[cfg(feature = "oidc")]
pub use oidc_login_back_channel_logout_controller::OidcLoginBackChannelLogoutController;
pub use oidc_login_start_controller::OidcLoginStartController;
pub use protected_resource_metadata_controller::ProtectedResourceMetadataController;

/// `throw new NotFoundHttpException($message)`.
fn not_found(message: String) -> symfony_http_kernel::exception::Throwable {
    use symfony_http_kernel::exception::{HttpArgs, HttpException};

    HttpException::not_found(HttpArgs::message(message)).throwable()
}

/// An error as the kernel passes it on.
fn boxed(
    error: impl std::error::Error + Send + Sync + 'static,
) -> symfony_http_kernel::exception::Throwable {
    std::sync::Arc::new(error)
}
