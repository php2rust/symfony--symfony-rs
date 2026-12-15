//! Port of Symfony\Component\Form\Extension\HtmlSanitizer\HtmlSanitizerExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/HtmlSanitizer/HtmlSanitizerExtension.php

use std::sync::Arc;

use crate::abstract_extension::{AbstractExtension, ExtensionLoader};
use crate::exception::Error;
use crate::extension::html_sanitizer::SanitizerContainer;
use crate::extension::html_sanitizer::types::TextTypeHtmlSanitizerExtension;
use crate::form_type_extension_interface::FormTypeExtensionRef;

/// `HtmlSanitizerExtension`: an [`AbstractExtension`] over
/// [`HtmlSanitizerLoader`]. Integrates the `HtmlSanitizer` component with
/// the Form library.
pub type HtmlSanitizerExtension = AbstractExtension<HtmlSanitizerLoader>;

/// The type extensions of `HtmlSanitizerExtension`.
pub struct HtmlSanitizerLoader {
    sanitizers: Arc<dyn SanitizerContainer>,
    default_sanitizer: String,
}

impl std::fmt::Debug for HtmlSanitizerLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HtmlSanitizerLoader")
            .field("default_sanitizer", &self.default_sanitizer)
            .finish_non_exhaustive()
    }
}

impl ExtensionLoader for HtmlSanitizerLoader {
    fn load_type_extensions(&self) -> Result<Vec<FormTypeExtensionRef>, Error> {
        Ok(vec![Arc::new(TextTypeHtmlSanitizerExtension::new(
            Arc::clone(&self.sanitizers),
            &self.default_sanitizer,
        ))])
    }
}

/// `new HtmlSanitizerExtension($sanitizers, $defaultSanitizer)`; the
/// default sanitizer of upstream is `'default'`.
pub fn html_sanitizer_extension(
    sanitizers: Arc<dyn SanitizerContainer>,
    default_sanitizer: &str,
) -> HtmlSanitizerExtension {
    AbstractExtension::new(HtmlSanitizerLoader {
        sanitizers,
        default_sanitizer: default_sanitizer.to_owned(),
    })
}
