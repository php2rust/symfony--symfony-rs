//! `PayloadConverterInterface`.
//!
//! Upstream: symfony/remote-event PayloadConverterInterface.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::exception::Result;
use crate::remote_event::Event;

/// `PayloadConverterInterface`: a provider's payload as a remote event.
pub trait PayloadConverterInterface: Send + Sync {
    /// `convert($payload)`.
    ///
    /// # Errors
    ///
    /// `ParseException` for a payload the converter cannot read.
    fn convert(&self, payload: &PhpArray) -> Result<Event>;
}
