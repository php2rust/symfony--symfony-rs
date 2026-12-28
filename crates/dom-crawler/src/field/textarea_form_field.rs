//! Port of Symfony\Component\DomCrawler\Field\TextareaFormField.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Field/TextareaFormField.php

use php2rs_compatibility_tools::value::Value;

use crate::dom::DomNode;
use crate::error::Error;
use crate::field::FormFieldState;

/// `TextareaFormField`: a `<textarea>`.
#[derive(Debug, Clone)]
pub struct TextareaFormField {
    pub(crate) state: FormFieldState,
}

impl TextareaFormField {
    /// `new TextareaFormField($node)`.
    ///
    /// # Errors
    ///
    /// The node is not a textarea.
    pub fn new(node: DomNode) -> Result<Self, Error> {
        let mut state = FormFieldState::new(node);
        let name = state.node.node_name();
        if name != "textarea" {
            return Err(Error::logic(format!(
                "A TextareaFormField can only be created from a textarea tag ({name} given)."
            )));
        }
        state.value = Value::from(state.node.text_content());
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
