//! Port of Symfony\Component\Asset\Context\NullContext.php: no request.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset Context/NullContext.php

use super::ContextInterface;
use crate::exception::Result;

/// `class NullContext`: an empty base path, not secure.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NullContext;

impl ContextInterface for NullContext {
    fn get_base_path(&self) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn is_secure(&self) -> Result<bool> {
        Ok(false)
    }
}
