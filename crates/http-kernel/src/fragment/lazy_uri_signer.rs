//! A URI signer that a service may get before the signer exists: the
//! `uri_signer` service is lazy, and a container cannot create it while
//! it creates the service that takes it (`fragment.listener`,
//! `fragment.uri_generator`). PHP's lazy object is created at its first
//! use; a [`LazyUriSigner`] gets the signer there too.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use symfony_http_foundation::uri_signer::UriSigner;

use crate::exception::Throwable;

/// What gives the signer.
type Source = Arc<dyn Fn() -> Result<Arc<UriSigner>, Throwable> + Send + Sync>;

/// A URI signer, or what gives it at its first use.
#[derive(Clone)]
pub struct LazyUriSigner(Source);

impl fmt::Debug for LazyUriSigner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LazyUriSigner")
    }
}

impl LazyUriSigner {
    /// The signer `source` gives when it is used.
    pub fn new(
        source: impl Fn() -> Result<Arc<UriSigner>, Throwable> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(source))
    }

    /// The signer itself.
    pub fn ready(signer: Arc<UriSigner>) -> Self {
        Self::new(move || Ok(Arc::clone(&signer)))
    }

    /// The signer.
    ///
    /// # Errors
    ///
    /// What the creation of the lazy service throws.
    pub fn get(&self) -> Result<Arc<UriSigner>, Throwable> {
        (self.0)()
    }
}
