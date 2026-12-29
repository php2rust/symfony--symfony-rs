//! `Symfony\Bridge\Twig\Mime`: e-mails rendered from Twig templates.
//!
//! A `TemplatedEmail` is a `symfony_mime::Email` whose subclass state is a
//! [`TemplatedEmail`]; the [`TemplatedEmailExt`] methods are its PHP
//! methods. [`BodyRenderer`] renders it with an environment that a
//! [`TwigEnvironment`] gives on the rendering thread (php2rust's Twig is
//! not `Send`).
//!
//! Upstream: none

pub mod body_renderer;
#[cfg(feature = "email-templates")]
pub mod email_templates;
pub mod notification_email;
pub mod templated_email;
pub mod wrapped_templated_email;

pub use body_renderer::{BodyRenderer, EnvironmentFn, TwigEnvironment};
pub use notification_email::{NotificationEmail, NotificationEmailExt};
use php2rs_compatibility_tools::value::{Key, PhpArray};
pub use templated_email::{TemplatedEmail, TemplatedEmailExt, register};
pub use wrapped_templated_email::WrappedTemplatedEmail;

/// `array_merge(...$arrays)`: string keys are replaced, integer keys are
/// numbered again.
pub(crate) fn array_merge(arrays: &[&PhpArray]) -> PhpArray {
    let mut merged = PhpArray::new();
    for array in arrays {
        for (key, value) in array.iter() {
            match key {
                Key::Int(_) => {
                    let index = merged.next_index().unwrap_or_default();
                    merged.insert(index, value.clone());
                }
                Key::Str(_) => merged.insert(key.clone(), value.clone()),
            }
        }
    }
    merged
}
