//! Port of Symfony\Bridge\Twig\Extension\HtmlSanitizerExtension.php: the
//! `sanitize_html` filter, which sanitizes HTML with a sanitizer of a
//! container (the default one, or the one named).
//!
//! The sanitizers and their container are symfony-form's [`HtmlSanitizerInterface`] and
//! [`SanitizerContainer`] (what the form's `sanitize_html` option uses).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bridge Extension/HtmlSanitizerExtension.php

pub mod definition;

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
pub use symfony_form::extension::html_sanitizer::{HtmlSanitizerInterface, SanitizerContainer};
use twig::error::Error;
use twig::extension::Extension;
use twig::extension::attribute::ClassMetadata;
use twig::interpreter::functions::NamedFunction;
use twig::runtime::{Call, R};
use twig::{TwigCallable, named_functions};

use self::definition::SANITIZE;
use super::attribute_declarations::{Declaration, class_metadata};
use crate::php;

/// `final class HtmlSanitizerExtension extends AbstractExtension`.
pub struct HtmlSanitizerExtension {
    sanitizers: Arc<dyn SanitizerContainer>,
    default_sanitizer: String,
}

impl fmt::Debug for HtmlSanitizerExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HtmlSanitizerExtension")
            .field("default_sanitizer", &self.default_sanitizer)
            .finish_non_exhaustive()
    }
}

impl HtmlSanitizerExtension {
    /// `HtmlSanitizerExtension::class`.
    pub const CLASS: &str = definition::CLASS;

    /// The Rust functions of the callables
    /// ([`Extension::named_functions`]).
    #[must_use]
    pub fn rust_functions() -> &'static [NamedFunction] {
        named_functions!(
            "::symfony_twig_bridge::extension::html_sanitizer_extension",
            crate::extension::html_sanitizer_extension,
            [sanitize_html]
        )
    }

    /// What the attributes of the class declare: `new
    /// AttributeExtension(HtmlSanitizerExtension::class)`.
    #[must_use]
    pub fn attributes() -> ClassMetadata {
        class_metadata(
            Self::CLASS,
            &definition::filters(),
            &[("sanitize", Declaration::HtmlFilter("sanitize_html"))],
        )
    }

    /// `new HtmlSanitizerExtension($sanitizers, $defaultSanitizer)`
    /// (`'default'` when `None`).
    #[must_use]
    pub fn new(sanitizers: Arc<dyn SanitizerContainer>, default_sanitizer: Option<&str>) -> Self {
        Self {
            sanitizers,
            default_sanitizer: default_sanitizer.unwrap_or("default").to_owned(),
        }
    }

    /// `sanitize($html, $sanitizer)`.
    ///
    /// # Errors
    ///
    /// What the container throws for an unknown sanitizer.
    pub fn sanitize(&self, html: &str, sanitizer: Option<&str>) -> Result<String, Error> {
        let sanitizer = self
            .sanitizers
            .get(sanitizer.unwrap_or(&self.default_sanitizer))
            .map_err(|e| {
                let thrown = e.to_thrown();
                Error::from(thrown)
            })?;
        Ok(sanitizer.sanitize(html))
    }
}

impl Extension for HtmlSanitizerExtension {
    fn name(&self) -> &str {
        Self::CLASS
    }

    fn named_functions(&self) -> &'static [NamedFunction] {
        Self::rust_functions()
    }

    fn filters(&self) -> Vec<TwigCallable> {
        definition::filters()
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The `sanitize_html` filter.
///
/// # Errors
///
/// A `TypeError` for arguments that are not strings, what the container
/// throws, and a `LogicException` when the environment's extension is not
/// this port's.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature compiled templates call"
)]
pub fn sanitize_html(call: &Call<'_>, arguments: Vec<Value>) -> R {
    let html = php::string(
        arguments.first().unwrap_or(&Value::Null),
        SANITIZE,
        1,
        "html",
    )?;
    let sanitizer_name = match arguments.get(1) {
        None | Some(Value::Null) => None,
        Some(value) => Some(php::string(value, SANITIZE, 2, "sanitizer")?),
    };
    let extension = crate::service::extension_of::<HtmlSanitizerExtension>(
        call.env,
        HtmlSanitizerExtension::CLASS,
    )?;
    let extension = &*extension;
    let sanitized = extension.sanitize(
        &html.to_string_lossy(),
        sanitizer_name
            .map(|s| s.to_string_lossy().into_owned())
            .as_deref(),
    )?;
    Ok(Value::from(sanitized))
}
