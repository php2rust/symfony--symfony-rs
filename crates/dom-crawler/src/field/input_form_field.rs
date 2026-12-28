//! Port of Symfony\Component\DomCrawler\Field\InputFormField.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Field/InputFormField.php

use php2rs_compatibility_tools::value::Value;

use crate::dom::DomNode;
use crate::error::Error;
use crate::field::FormFieldState;

/// `InputFormField`: an `<input>` (not a checkbox, radio or file) or a
/// `<button>`.
#[derive(Debug, Clone)]
pub struct InputFormField {
    pub(crate) state: FormFieldState,
}

impl InputFormField {
    /// `new InputFormField($node)`.
    ///
    /// # Errors
    ///
    /// The node is not an input or button, or is a checkbox or file
    /// input.
    pub fn new(node: DomNode) -> Result<Self, Error> {
        let mut state = FormFieldState::new(node);
        let name = state.node.node_name();
        if name != "input" && name != "button" {
            return Err(Error::logic(format!(
                "An InputFormField can only be created from an input or button tag ({name} given)."
            )));
        }
        let r#type = state.node.get_attribute("type").to_lowercase();
        if r#type == "checkbox" {
            return Err(Error::logic(
                "Checkboxes should be instances of ChoiceFormField.",
            ));
        }
        if r#type == "file" {
            return Err(Error::logic(
                "File inputs should be instances of FileFormField.",
            ));
        }
        state.value = Value::from(state.node.get_attribute("value"));
        Ok(Self { state })
    }

    /// `setValue()`.
    ///
    /// # Errors
    ///
    /// The value is an array.
    pub fn set_value(&mut self, value: &Value) -> Result<(), Error> {
        self.state.set_value(value, "FormField")
    }
}
