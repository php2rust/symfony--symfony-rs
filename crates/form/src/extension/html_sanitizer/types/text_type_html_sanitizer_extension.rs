//! Port of Symfony\Component\Form\Extension\HtmlSanitizer\Type\TextTypeHtmlSanitizerExtension.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/HtmlSanitizer/Type/TextTypeHtmlSanitizerExtension.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use crate::exception::Error;
use crate::extension::core::types::{resolver_error, text_type};
use crate::extension::html_sanitizer::SanitizerContainer;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_event::listener;
use crate::form_events;
use crate::form_type_extension_interface::FormTypeExtensionInterface;

/// `TextTypeHtmlSanitizerExtension`: the `sanitize_html` and `sanitizer`
/// options of `TextType`.
pub struct TextTypeHtmlSanitizerExtension {
    sanitizers: Arc<dyn SanitizerContainer>,
    default_sanitizer: String,
}

impl std::fmt::Debug for TextTypeHtmlSanitizerExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextTypeHtmlSanitizerExtension")
            .field("default_sanitizer", &self.default_sanitizer)
            .finish_non_exhaustive()
    }
}

impl TextTypeHtmlSanitizerExtension {
    /// `TextTypeHtmlSanitizerExtension::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Form\\Extension\\HtmlSanitizer\\Type\\TextTypeHtmlSanitizerExtension";

    /// `new TextTypeHtmlSanitizerExtension($sanitizers, $defaultSanitizer)`.
    pub fn new(sanitizers: Arc<dyn SanitizerContainer>, default_sanitizer: &str) -> Self {
        Self {
            sanitizers,
            default_sanitizer: default_sanitizer.to_owned(),
        }
    }
}

impl FormTypeExtensionInterface for TextTypeHtmlSanitizerExtension {
    fn get_extended_types(&self) -> Vec<String> {
        vec![text_type::CLASS.to_owned()]
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([
                ("sanitize_html", DefaultValue::from(Value::Bool(false))),
                ("sanitizer", DefaultValue::from(Value::Null)),
            ])?;
            resolver.set_allowed_types("sanitize_html", ["bool"])?;
            resolver.set_allowed_types("sanitizer", ["string", "null"])?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if !options
            .get(&Key::from("sanitize_html"))
            .is_some_and(Value::is_truthy)
        {
            return Ok(());
        }

        let sanitizers = Arc::clone(&self.sanitizers);
        let sanitizer = match options.get(&Key::from("sanitizer")) {
            Some(Value::String(name)) => name.to_string_lossy().into_owned(),
            _ => self.default_sanitizer.clone(),
        };

        builder.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(move |event| {
                let data = event.get_data();
                if !matches!(
                    data,
                    Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
                ) {
                    return Ok(());
                }
                let Some(data) = data.to_php_string() else {
                    return Ok(());
                };
                if php2rs_compatibility_tools::value::string::trim(data.as_bytes()).is_empty() {
                    return Ok(());
                }
                let clean = sanitizers
                    .get(&sanitizer)?
                    .sanitize(&data.to_string_lossy());
                event.set_data(Value::from(clean))
            }),
            // as soon as possible
            10000,
        )?;
        Ok(())
    }

    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
