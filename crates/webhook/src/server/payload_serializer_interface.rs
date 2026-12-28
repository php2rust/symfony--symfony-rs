//! `PayloadSerializerInterface`.
//!
//! Upstream: symfony/webhook Server/PayloadSerializerInterface.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString};

use crate::exception::Result;

/// `PayloadSerializerInterface`.
pub trait PayloadSerializerInterface: Send + Sync {
    /// `serialize($payload)`.
    ///
    /// # Errors
    ///
    /// What the serializer throws.
    fn serialize(&self, payload: &PhpArray) -> Result<PhpString>;
}
