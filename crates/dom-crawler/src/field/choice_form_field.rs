//! Port of Symfony\Component\DomCrawler\Field\ChoiceFormField.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Field/ChoiceFormField.php

use php_value::compare::loose_equals;
use php_value::{PhpArray, Value};

use crate::dom::DomNode;
use crate::error::Error;
use crate::field::FormFieldState;

/// An option: its value and whether it is disabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceOption {
    pub value: String,
    pub disabled: bool,
}

/// `ChoiceFormField`: a `<select>`, or checkbox and radio `<input>`s.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's fields: $multiple and $validationDisabled"
)]
pub struct ChoiceFormField {
    pub(crate) state: FormFieldState,
    r#type: String,
    multiple: bool,
    options: Vec<ChoiceOption>,
    validation_disabled: bool,
}

/// `(string) $value` for the messages, `Array` for an array.
fn display(value: &Value) -> String {
    match value {
        Value::Array(_) => "Array".to_owned(),
        v => v
            .to_php_string()
            .map_or_default(|s| String::from_utf8_lossy(s.as_bytes()).into_owned()),
    }
}

impl ChoiceFormField {
    /// `new ChoiceFormField($node)`.
    ///
    /// # Errors
    ///
    /// The node is not a select, checkbox or radio.
    pub fn new(node: DomNode) -> Result<Self, Error> {
        let state = FormFieldState::new(node);
        let name = state.node.node_name();
        if name != "input" && name != "select" {
            return Err(Error::logic(format!(
                "A ChoiceFormField can only be created from an input or select tag ({name} given)."
            )));
        }
        let r#type = state.node.get_attribute("type");
        if name == "input" && !["checkbox", "radio"].contains(&r#type.to_lowercase().as_str()) {
            return Err(Error::logic(format!(
                "A ChoiceFormField can only be created from an input tag with a type of checkbox or radio (given type is \"{type}\")."
            )));
        }
        let mut field = Self {
            state,
            r#type: String::new(),
            multiple: false,
            options: Vec::new(),
            validation_disabled: false,
        };
        field.initialize();
        Ok(field)
    }

    fn initialize(&mut self) {
        self.state.value = Value::Null;
        let node = self.state.node.clone();
        if node.node_name() == "input" {
            self.r#type = node.get_attribute("type").to_lowercase();
            let option = self.build_option_value(&node);
            if node.has_attribute("checked") {
                self.state.value = Value::from(option.value.clone());
            }
            self.options.push(option);
        } else {
            "select".clone_into(&mut self.r#type);
            if node.has_attribute("multiple") {
                self.multiple = true;
                self.state.value = Value::from(PhpArray::new());
                self.state.name = self.state.name.replace("[]", "");
            }
            let mut found = false;
            let options = node
                .owner_document()
                .xpath_query(b"descendant::option", Some(&node), &[])
                .unwrap_or_default();
            for option in options {
                let option_value = self.build_option_value(&option);
                if option.has_attribute("selected") {
                    found = true;
                    self.select_value(&option_value.value);
                }
                self.options.push(option_value);
            }
            // if no option is selected and if it is a simple select box, take the first option as the value
            if !found
                && !self.multiple
                && let Some(first) = self.options.first()
            {
                self.state.value = Value::from(first.value.clone());
            }
        }
    }

    /// `$this->value[] = $value` when multiple, else `$this->value =
    /// $value`.
    fn select_value(&mut self, value: &str) {
        if self.multiple {
            let mut values = match std::mem::take(&mut self.state.value) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let _ = values.push(Value::from(value));
            self.state.value = Value::from(values);
        } else {
            self.state.value = Value::from(value);
        }
    }

    /// `hasValue()`: an unchecked checkbox or radio sends nothing.
    #[must_use]
    pub fn has_value(&self) -> bool {
        // don't send a value for unchecked checkboxes
        !(["checkbox", "radio"].contains(&self.r#type.as_str())
            && matches!(self.state.value, Value::Null))
    }

    /// `isDisabled()`: the field, or its selected option, is disabled.
    #[must_use]
    pub fn is_disabled(&self) -> bool {
        if self.r#type == "checkbox" {
            return self.state.is_disabled();
        }
        if self.state.is_disabled() && self.r#type == "select" {
            return true;
        }
        self.options.iter().any(|option| {
            option.disabled && loose_equals(&Value::from(option.value.as_str()), &self.state.value)
        })
    }

    /// `select()`: as [`Self::set_value`].
    ///
    /// # Errors
    ///
    /// As [`Self::set_value`].
    pub fn select(&mut self, value: &Value) -> Result<(), Error> {
        self.set_value(value)
    }

    /// `tick()`: checks a checkbox.
    ///
    /// # Errors
    ///
    /// The field is not a checkbox.
    pub fn tick(&mut self) -> Result<(), Error> {
        if self.r#type != "checkbox" {
            return Err(Error::logic(format!(
                "You cannot tick \"{}\" as it is not a checkbox ({}).",
                self.state.name, self.r#type
            )));
        }
        self.set_value(&Value::Bool(true))
    }

    /// `untick()`: unchecks a checkbox.
    ///
    /// # Errors
    ///
    /// The field is not a checkbox.
    pub fn untick(&mut self) -> Result<(), Error> {
        if self.r#type != "checkbox" {
            return Err(Error::logic(format!(
                "You cannot untick \"{}\" as it is not a checkbox ({}).",
                self.state.name, self.r#type
            )));
        }
        self.set_value(&Value::Bool(false))
    }

    /// `setValue()`: `false`/`true` uncheck and check a checkbox; another
    /// value must be one of the options (an array, only for a multiple
    /// select).
    ///
    /// # Errors
    ///
    /// The value is not one of the options, or an array for a field that
    /// is not multiple.
    pub fn set_value(&mut self, value: &Value) -> Result<(), Error> {
        if self.r#type == "checkbox" && matches!(value, Value::Bool(false)) {
            // uncheck
            self.state.value = Value::Null;
        } else if self.r#type == "checkbox" && matches!(value, Value::Bool(true)) {
            // check
            if let Some(first) = self.options.first() {
                self.state.value = Value::from(first.value.clone());
            }
        } else {
            if let Value::Array(values) = value {
                if !self.multiple {
                    return Err(Error::invalid(format!(
                        "The value for \"{}\" cannot be an array.",
                        self.state.name
                    )));
                }
                for v in values.values() {
                    if !self.contains_option(&display(v), &self.options) {
                        return Err(self.not_an_option(v));
                    }
                }
            } else if !self.contains_option(&display(value), &self.options) {
                return Err(self.not_an_option(value));
            }
            let value = match value {
                Value::Array(_) => value.clone(),
                v if self.multiple => Value::from(PhpArray::list([v.clone()])),
                v => v.clone(),
            };
            if matches!(value, Value::Array(_)) {
                self.state.value = value;
            } else {
                self.state.set_value(&value, "FormField")?;
            }
        }
        Ok(())
    }

    fn not_an_option(&self, value: &Value) -> Error {
        Error::invalid(format!(
            "Input \"{}\" cannot take \"{}\" as a value (possible values: \"{}\").",
            self.state.name,
            display(value),
            self.available_option_values().join("\", \"")
        ))
    }

    /// `addChoice()`: adds a radio button, or an option.
    ///
    /// # Errors
    ///
    /// The field takes no more choices, or the node is not the expected
    /// tag.
    pub fn add_choice(&mut self, node: &DomNode) -> Result<(), Error> {
        if !self.multiple && !["radio", "select"].contains(&self.r#type.as_str()) {
            return Err(Error::logic(format!(
                "Unable to add a choice for \"{}\" as it is neither multiple, a radio button nor a select field (type is \"{}\").",
                self.state.name, self.r#type
            )));
        }
        let expected_tag = if self.r#type == "select" {
            "option"
        } else {
            "input"
        };
        let name = node.node_name();
        if expected_tag != name {
            return Err(Error::logic(format!(
                "Unable to add a choice for \"{}\": expected an \"{expected_tag}\" tag, got \"{name}\".",
                self.state.name
            )));
        }
        let option = self.build_option_value(node);
        let value = option.value.clone();
        self.options.push(option);
        if node.has_attribute(if self.r#type == "select" {
            "selected"
        } else {
            "checked"
        }) {
            self.select_value(&value);
        }
        Ok(())
    }

    /// `getType()`: `checkbox`, `radio` or `select`.
    #[must_use]
    pub fn get_type(&self) -> &str {
        &self.r#type
    }

    /// `isMultiple()`.
    #[must_use]
    pub const fn is_multiple(&self) -> bool {
        self.multiple
    }

    /// `getName()`.
    #[must_use]
    pub fn get_name(&self) -> &str {
        &self.state.name
    }

    /// `getValue()`.
    #[must_use]
    pub const fn get_value(&self) -> &Value {
        &self.state.value
    }

    fn build_option_value(&self, node: &DomNode) -> ChoiceOption {
        let default_default_value = if self.state.node.node_name() == "select" {
            ""
        } else {
            "on"
        };
        let node_value = node.node_value().unwrap_or_default();
        let default_value = if !node_value.is_empty() && node_value != "0" {
            node_value
        } else {
            default_default_value.to_owned()
        };
        ChoiceOption {
            value: if node.has_attribute("value") {
                node.get_attribute("value")
            } else {
                default_value
            },
            disabled: node.has_attribute("disabled"),
        }
    }

    /// `containsOption()`: whether a value is one of the options (`==`).
    #[must_use]
    pub fn contains_option(&self, option_value: &str, options: &[ChoiceOption]) -> bool {
        if self.validation_disabled {
            return true;
        }
        options.iter().any(|option| {
            loose_equals(
                &Value::from(option.value.as_str()),
                &Value::from(option_value),
            )
        })
    }

    /// `availableOptionValues()`.
    #[must_use]
    pub fn available_option_values(&self) -> Vec<String> {
        self.options.iter().map(|o| o.value.clone()).collect()
    }

    /// `disableValidation()`: any value is accepted.
    pub const fn disable_validation(&mut self) -> &mut Self {
        self.validation_disabled = true;
        self
    }
}
