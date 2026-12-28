//! Port of Symfony\Component\Form\Extension\Core\Type\ColorType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/ColorType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::OptionsResolver;
use symfony_translation_contracts::TranslatorInterface;

use super::{option, resolver_error, text_type};
use crate::exception::Error;
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_error::FormError;
use crate::form_event::{FormEvent, listener};
use crate::form_events;
use crate::form_type_interface::FormTypeInterface;

/// `ColorType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\ColorType";

/// `ColorType::HTML5_PATTERN`.
/// @see <https://www.w3.org/TR/html52/sec-forms.html#color-state-typecolor>
const HTML5_PATTERN: &[u8] = b"/^#[0-9a-f]{6}$/i";

/// `ColorType`: a color input; with `html5`, a submitted value that is
/// not an HTML5 color (`#rrggbb`) is an error.
#[derive(Clone, Default)]
pub struct ColorType {
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl std::fmt::Debug for ColorType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColorType")
            .field("translator", &self.translator.is_some())
            .finish()
    }
}

impl ColorType {
    /// `new ColorType($translator)`.
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        Self { translator }
    }
}

/// `\is_scalar($value) ? (string) $value : \gettype($value)`.
fn value_parameter(value: &Value) -> Value {
    match value {
        Value::Array(_) => Value::from("array"),
        Value::Object(_) => Value::from("object"),
        Value::Null => Value::from("NULL"),
        scalar => scalar
            .to_php_string()
            .map_or_else(|| Value::from(""), Value::String),
    }
}

/// The `PRE_SUBMIT` listener of the `html5` option.
fn pre_submit(
    translator: Option<&Arc<dyn TranslatorInterface>>,
    event: &mut FormEvent,
    allow_array_submission: bool,
) -> Result<(), Error> {
    let value = event.get_data();
    match value {
        Value::Array(_) if allow_array_submission => return Ok(()),
        Value::Null => return Ok(()),
        Value::String(string) if string.as_bytes().is_empty() => return Ok(()),
        Value::String(string) => {
            let pattern = Pcre::new(HTML5_PATTERN).map_err(|e| {
                Error::php(php2rs_compatibility_tools::value::Thrown::new(
                    "Error",
                    e.to_string(),
                    0,
                ))
            })?;
            if pattern.is_match(string.as_bytes()).unwrap_or(false) {
                return Ok(());
            }
        }
        _ => {}
    }

    let message_template = "This value is not a valid HTML5 color.";
    let mut message_parameters = PhpArray::new();
    message_parameters.insert(Key::from("{{ value }}"), value_parameter(value));
    let message = match translator {
        Some(translator) => translator
            .trans(
                Some(message_template.as_bytes()),
                &message_parameters,
                Some("validators"),
                None,
            )
            .map_err(Error::php)?
            .to_string_lossy()
            .into_owned(),
        None => message_template.to_owned(),
    };

    event.get_form().add_error(FormError::new(
        message,
        Some(message_template),
        message_parameters,
        None,
        Value::Null,
    ))
}

impl FormTypeInterface for ColorType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if !option(options, "html5").is_truthy() {
            return Ok(());
        }

        let translator = self.translator.clone();
        let allow_array_submission = option(options, "allow_array_submission").is_truthy();
        builder.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(move |event| pre_submit(translator.as_ref(), event, allow_array_submission)),
            0,
        )
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        resolver
            .set_defaults([
                ("html5", Value::from(false)),
                (
                    "invalid_message",
                    Value::from("Please select a valid color."),
                ),
            ])
            .map_err(|e| resolver_error(&e))?;

        resolver
            .set_allowed_types("html5", "bool")
            .map(drop)
            .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(text_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "color".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
