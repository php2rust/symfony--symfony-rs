//! Port of Symfony\Component\DomCrawler\Field\ChoiceFormField.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Field/ChoiceFormField.php

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::crawler::normalize;
use crate::dom::{DomNode, NodeType};
use crate::error::Error;
use crate::field::FormFieldState;
use crate::field::form_field::is_in_disabled_fieldset;

/// An option: its value, its normalized text and whether it is disabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceOption {
    pub value: String,
    /// The text of an `<option>`, with ASCII whitespace stripped and
    /// collapsed.
    pub text: String,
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
    selected_option: Option<usize>,
    selected_options: Vec<(Key, usize)>,
    checked_radio: Option<usize>,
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

/// `/^[\t\n\f\r ]*\+?([0-9]+)/`: whether a select's size is above 1, so
/// that none of its options is selected by default.
fn is_listbox(size: &str) -> bool {
    let size = size.trim_start_matches(['\t', '\n', '\x0C', '\r', ' ']);
    let size = size.strip_prefix('+').unwrap_or(size);
    let digits = &size[..size.bytes().take_while(u8::is_ascii_digit).count()];
    !matches!(digits.trim_start_matches('0'), "" | "1")
}

/// The text of an option, without the text of its HTML and SVG scripts.
fn text_without_scripts(node: &DomNode) -> String {
    const SCRIPTS: [&str; 2] = ["http://www.w3.org/1999/xhtml", "http://www.w3.org/2000/svg"];
    let is_script = |node: &DomNode| {
        node.local_name().is_some_and(|(name, namespace)| {
            name == "script" && namespace.is_none_or(|uri| SCRIPTS.contains(&uri.as_str()))
        })
    };
    let mut text = String::new();
    let mut stack = vec![node.clone()];
    while let Some(node) = stack.pop() {
        match node.node_type() {
            NodeType::Element if !is_script(&node) => {
                stack.extend(node.child_nodes().into_iter().rev());
            }
            NodeType::Text | NodeType::CdataSection => {
                text.push_str(&node.node_value().unwrap_or_default());
            }
            _ => {}
        }
    }
    text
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
            selected_option: None,
            selected_options: Vec::new(),
            checked_radio: None,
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
                self.checked_radio = (self.r#type == "radio").then_some(0);
            }
            self.options.push(option);
        } else {
            "select".clone_into(&mut self.r#type);
            if node.has_attribute("multiple") {
                self.multiple = true;
                self.state.value = Value::from(PhpArray::new());
                if let Some(name) = self.state.name.strip_suffix("[]") {
                    self.state.name = name.to_owned();
                }
            }
            let mut found = false;
            let options = node
                .owner_document()
                .xpath_query(b"descendant::option", Some(&node), &[])
                .unwrap_or_default();
            for option in options {
                let option_value = self.build_option_value(&option);
                let value = option_value.value.clone();
                self.options.push(option_value);
                if option.has_attribute("selected") {
                    found = true;
                    self.select_last_option(&value);
                }
            }
            // if no option is selected and if it is a simple select box, take the first option as the value
            if !found
                && !self.multiple
                && !is_listbox(&node.get_attribute("size"))
                && let Some(first) = self
                    .options
                    .iter()
                    .position(|option| !option.disabled)
                    .or_else(|| (!self.options.is_empty()).then_some(0))
            {
                self.state.value = Value::from(self.options[first].value.clone());
                self.selected_option = Some(first);
            }
        }
    }

    /// `$this->value[] = $value` when multiple, else `$this->value =
    /// $value`, for the last option.
    fn select_last_option(&mut self, value: &str) {
        let option = self.options.len().checked_sub(1);
        if self.multiple {
            let mut values = match std::mem::take(&mut self.state.value) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let _ = values.push(Value::from(value));
            if let (Some((key, _)), Some(option)) = (values.last(), option) {
                self.selected_options.push((key.clone(), option));
            }
            self.state.value = Value::from(values);
        } else {
            self.state.value = Value::from(value);
            if self.r#type == "radio" {
                self.checked_radio = option;
            } else {
                self.selected_option = option;
            }
        }
    }

    /// `getSubmittedValue()`: the value to submit, without the values of
    /// the selected options that are disabled.
    #[must_use]
    pub fn get_submitted_value(&self) -> Value {
        let Value::Array(values) = &self.state.value else {
            return self.state.value.clone();
        };
        let kept = values.iter().filter(|(key, _)| {
            !self
                .selected_options
                .iter()
                .any(|(k, i)| k == *key && self.options[*i].disabled)
        });
        Value::from(if values.is_list() {
            PhpArray::list(kept.map(|(_, value)| value.clone()))
        } else {
            kept.map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
    }

    /// `hasValue()`: an unchecked checkbox or radio, or a list box without
    /// a selected option, sends nothing.
    #[must_use]
    pub fn has_value(&self) -> bool {
        !(["checkbox", "radio", "select"].contains(&self.r#type.as_str())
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
        // radios may share their value, so look at the checked one only
        if self.r#type == "radio" {
            return self.checked_radio.is_some_and(|i| self.options[i].disabled);
        }
        if self.r#type == "select" && !self.multiple {
            return self
                .selected_option
                .is_some_and(|i| self.options[i].disabled);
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

    /// `selectByText()`: selects the first option (or, with an array, the
    /// options) of this visible text. ASCII whitespace is collapsed in both
    /// texts, the match is case-sensitive, and disabled options can be
    /// selected.
    ///
    /// # Errors
    ///
    /// The field is not a select, no option has the text, or as
    /// [`Self::set_value`].
    pub fn select_by_text(&mut self, text: &Value) -> Result<(), Error> {
        if self.r#type != "select" {
            return Err(Error::logic(format!(
                "You cannot call selectByText() on \"{}\" as it is not a select ({}).",
                self.state.name, self.r#type
            )));
        }
        let needles = match text {
            Value::Array(texts) => texts.values().map(display).collect(),
            text => vec![display(text)],
        };
        let selected = needles
            .iter()
            .map(|needle| self.resolve_text_to_option(needle))
            .collect::<Result<Vec<_>, _>>()?;
        let mut values = selected
            .iter()
            .map(|&i| Value::from(self.options[i].value.as_str()));
        let value = match text {
            Value::Array(_) => Value::from(PhpArray::list(values)),
            _ => values.next().unwrap_or_default(),
        };
        self.set_value(&value)?;
        if self.multiple {
            self.selected_options = (0_i64..).map(Key::Int).zip(selected).collect();
        } else {
            self.selected_option = selected.last().copied();
        }
        Ok(())
    }

    /// `resolveTextToOption()`.
    fn resolve_text_to_option(&self, text: &str) -> Result<usize, Error> {
        let needle = normalize(text);
        self.options
            .iter()
            .position(|option| option.text == needle)
            .ok_or_else(|| {
                let texts: Vec<&str> = self.options.iter().map(|o| o.text.as_str()).collect();
                Error::invalid(format!(
                    "Input \"{}\" has no option with text \"{text}\" (possible texts: \"{}\").",
                    self.state.name,
                    texts.join("\", \"")
                ))
            })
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
            if let Value::Array(values) = &value {
                self.selected_options.clear();
                for (key, v) in values.iter() {
                    if let Some(option) = self.find_option(&display(v), &self.selected_options) {
                        self.selected_options.push((key.clone(), option));
                    }
                }
                self.state.value = value;
            } else {
                self.state.set_value(&value, "FormField")?;
                if self.r#type == "radio" {
                    self.checked_radio = self.radio_to_check(&display(&self.state.value));
                } else if self.r#type == "select" {
                    self.selected_option = self.find_option(&display(&self.state.value), &[]);
                }
            }
        }
        Ok(())
    }

    /// The options that have a value (`==`), and whether it is exactly the
    /// same value.
    fn options_with_value<'a>(
        &'a self,
        value: &'a str,
    ) -> impl Iterator<Item = (usize, bool)> + 'a {
        let loose = Value::from(value);
        self.options
            .iter()
            .enumerate()
            .filter(move |(_, option)| loose_equals(&Value::from(option.value.as_str()), &loose))
            .map(move |(i, option)| (i, option.value == value))
    }

    /// `findOption()`: the first option with the value that is not
    /// selected, or the first one with an equal value (`==`).
    fn find_option(&self, value: &str, selected: &[(Key, usize)]) -> Option<usize> {
        let options = || {
            self.options_with_value(value)
                .filter(|(i, _)| !selected.iter().any(|(_, s)| s == i))
        };
        let same = options().find(|(_, is_same)| *is_same);
        same.or_else(|| options().next()).map(|(i, _)| i)
    }

    /// `checkRadio()`: the first enabled radio with the value, or the first
    /// one with that value if all are disabled; or else the same for the
    /// radios with an equal value (`==`).
    fn radio_to_check(&self, value: &str) -> Option<usize> {
        let first = |same: bool| {
            let radios = || {
                self.options_with_value(value)
                    .filter(move |(_, is_same)| *is_same == same)
                    .map(|(i, _)| i)
            };
            radios()
                .find(|&i| !self.options[i].disabled)
                .or_else(|| radios().next())
        };
        first(true).or_else(|| first(false))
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
            self.select_last_option(&value);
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
        let is_option = node.node_name() == "option";
        let text = if is_option {
            text_without_scripts(node)
        } else {
            node.node_value().unwrap_or_default()
        };
        // like browsers, use the option text with ASCII whitespace stripped and collapsed
        let text = normalize(&text);
        let default_value = if text.is_empty() {
            default_default_value.to_owned()
        } else {
            text.clone()
        };
        ChoiceOption {
            value: if node.has_attribute("value") {
                node.get_attribute("value")
            } else {
                default_value
            },
            text,
            disabled: node.has_attribute("disabled")
                || is_option
                    && node.parent_node().is_some_and(|parent| {
                        parent.node_name() == "optgroup" && parent.has_attribute("disabled")
                    })
                || node.node_name() == "input" && is_in_disabled_fieldset(node),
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
