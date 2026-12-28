//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\Share\AbstractLinkedInShare.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier Share/AbstractLinkedInShare.php

mod author_share;
mod lifecycle_state_share;
mod share_content_share;
mod share_media_share;
mod visibility_share;

pub use author_share::AuthorShare;
pub use lifecycle_state_share::LifecycleStateShare;
use php2rs_compatibility_tools::value::PhpArray;
pub use share_content_share::ShareContentShare;
pub use share_media_share::ShareMediaShare;
pub use visibility_share::VisibilityShare;

/// `abstract class AbstractLinkedInShare`: a share is a PHP array.
pub trait AbstractLinkedInShare {
    /// `toArray()`.
    fn to_array(&self) -> PhpArray;
}

/// `implode(', ', $values)`.
fn implode(values: &[&str]) -> String {
    values.join(", ")
}
