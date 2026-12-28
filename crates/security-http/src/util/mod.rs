//! Helpers of the security flow.
//!
//! Upstream: none

pub mod secure_url;
pub mod target_path_trait;
pub mod url_parts;

pub use url_parts::UrlForm;

/// `hash_equals($known, $user)`.
#[cfg(feature = "oidc")]
pub(crate) fn hash_equals(known: &[u8], user: &[u8]) -> bool {
    use subtle::ConstantTimeEq as _;

    known.ct_eq(user).into()
}
