//! Port of Symfony\Component\Workflow\MarkingStore\MarkingStoreInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow MarkingStore/MarkingStoreInterface.php

use std::fmt;

use php2rs_compatibility_tools::value::{Object, PhpArray};

use crate::exception::Result;
use crate::marking::Marking;

/// Reads and writes the marking of a subject.
pub trait MarkingStoreInterface: Send + Sync + fmt::Debug {
    /// `getMarking($subject)`.
    fn get_marking(&self, subject: &Object) -> Result<Marking>;

    /// `setMarking($subject, $marking, $context)`.
    fn set_marking(&self, subject: &Object, marking: &Marking, context: &PhpArray) -> Result<()>;
}
