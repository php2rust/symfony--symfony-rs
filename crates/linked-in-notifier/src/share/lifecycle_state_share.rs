//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\Share\LifecycleStateShare.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier Share/LifecycleStateShare.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_notifier::{Error, Result};

use super::{AbstractLinkedInShare, implode};

/// `final class LifecycleStateShare extends AbstractLinkedInShare`.
#[derive(Debug, Clone)]
pub struct LifecycleStateShare {
    lifecycle_state: String,
}

impl LifecycleStateShare {
    /// `LifecycleStateShare::DRAFT`.
    pub const DRAFT: &'static str = "DRAFT";
    /// `LifecycleStateShare::PUBLISHED`.
    pub const PUBLISHED: &'static str = "PUBLISHED";
    /// `LifecycleStateShare::PROCESSING`.
    pub const PROCESSING: &'static str = "PROCESSING";
    /// `LifecycleStateShare::PROCESSING_FAILED`.
    pub const PROCESSING_FAILED: &'static str = "PROCESSING_FAILED";
    /// `LifecycleStateShare::DELETED`.
    pub const DELETED: &'static str = "DELETED";
    /// `LifecycleStateShare::PUBLISHED_EDITED`.
    pub const PUBLISHED_EDITED: &'static str = "PUBLISHED_EDITED";

    /// Upstream's list (it has `PROCESSING_FAILED` twice and no
    /// `PROCESSING`).
    const AVAILABLE_LIFECYCLE: [&'static str; 6] = [
        Self::DRAFT,
        Self::PUBLISHED,
        Self::PROCESSING_FAILED,
        Self::DELETED,
        Self::PROCESSING_FAILED,
        Self::PUBLISHED_EDITED,
    ];

    /// `new LifecycleStateShare($lifecycleState)` (`PUBLISHED` by
    /// default).
    ///
    /// # Errors
    ///
    /// A `LogicException` for a state that is not in the list.
    pub fn new(lifecycle_state: &str) -> Result<Self> {
        if !Self::AVAILABLE_LIFECYCLE.contains(&lifecycle_state) {
            return Err(Error::logic(format!(
                "\"{lifecycle_state}\" is not a valid value, available lifecycle are \"{}\".",
                implode(&Self::AVAILABLE_LIFECYCLE)
            )));
        }

        Ok(Self {
            lifecycle_state: lifecycle_state.to_owned(),
        })
    }

    /// `lifecycleState()`.
    #[must_use]
    pub fn lifecycle_state(&self) -> &str {
        &self.lifecycle_state
    }
}

impl Default for LifecycleStateShare {
    /// `new LifecycleStateShare()`.
    fn default() -> Self {
        Self {
            lifecycle_state: Self::PUBLISHED.to_owned(),
        }
    }
}

impl AbstractLinkedInShare for LifecycleStateShare {
    fn to_array(&self) -> PhpArray {
        PhpArray::new()
    }
}
