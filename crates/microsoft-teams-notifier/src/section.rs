//! Port of the `Section` namespace of symfony/microsoft-teams-notifier:
//! `SectionInterface`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier Section/SectionInterface.php

use php2rs_compatibility_tools::value::PhpArray;

pub mod field;
#[expect(clippy::module_inception, reason = "upstream's Section\\Section class")]
pub mod section;

pub use section::Section;

/// `interface SectionInterface`.
pub trait SectionInterface {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}
