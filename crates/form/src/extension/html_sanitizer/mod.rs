//! Port of the Symfony\Component\Form\Extension\HtmlSanitizer namespace:
//! the `sanitize_html` option of `TextType`.
//!
//! The extension calls the sanitizers through [`HtmlSanitizerInterface`]
//! and finds them in a [`SanitizerContainer`].
//!
//! Upstream: none

pub mod html_sanitizer_extension;
pub mod types;

use std::sync::Arc;

pub use html_sanitizer_extension::{HtmlSanitizerExtension, html_sanitizer_extension};
pub use types::TextTypeHtmlSanitizerExtension;

use crate::exception::Error;

/// `Symfony\Component\HtmlSanitizer\HtmlSanitizerInterface`: the method
/// the extension calls.
pub trait HtmlSanitizerInterface: Send + Sync {
    /// `sanitize($input)`.
    fn sanitize(&self, input: &str) -> String;
}

/// `Psr\Container\ContainerInterface`, for the sanitizers: the sanitizers
/// by name.
pub trait SanitizerContainer: Send + Sync {
    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// What the container throws when it has no such sanitizer.
    fn get(&self, id: &str) -> Result<Arc<dyn HtmlSanitizerInterface>, Error>;
}
