//! Port of Symfony\Component\Asset\Context\ContextInterface.php: the base
//! path and the scheme of the current request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset Context/ContextInterface.php

use crate::exception::Result;

/// `interface ContextInterface`. A request's answers may throw (an
/// untrusted host header, for example), so both return a [`Result`].
pub trait ContextInterface: Send + Sync {
    /// `getBasePath()`: the base path to use for relative URLs.
    fn get_base_path(&self) -> Result<Vec<u8>>;

    /// `isSecure()`: whether the request uses HTTPS.
    fn is_secure(&self) -> Result<bool>;
}
