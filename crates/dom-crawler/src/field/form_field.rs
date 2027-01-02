//! Port of Symfony\Component\DomCrawler\Field\FormField.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Field/FormField.php
//!
//! The abstract class's state and its concrete methods; the subclasses
//! hold a [`FormFieldState`].

use php2rs_compatibility_tools::value::Value;

use crate::crawler::Crawler;
use crate::dom::DomNode;
use crate::error::Error;
use crate::field::FormField;

/// What a `FormField` holds.
#[derive(Debug, Clone)]
pub struct FormFieldState {
    pub(crate) node: DomNode,
    pub(crate) name: String,
    pub(crate) value: Value,
    /// The field of the same name that this one replaced in the form
    /// (`Form::$previousFields`).
    pub(crate) previous: Option<Box<FormField>>,
}

impl FormFieldState {
    /// The constructor, before `initialize()`.
    pub(crate) fn new(node: DomNode) -> Self {
        let name = node.get_attribute("name");
        Self {
            node,
            name,
            value: Value::Null,
            previous: None,
        }
    }

    /// `getLabel()`: the label of the field, by `for` or as an ancestor.
    #[must_use]
    pub fn get_label(&self) -> Option<DomNode> {
        let document = self.node.owner_document();
        if self.node.has_attribute("id") {
            let query = format!(
                "descendant::label[@for={}]",
                Crawler::xpath_literal(&self.node.get_attribute("id"))
            );
            if let Some(label) = document
                .xpath_query(query.as_bytes(), None, &[])
                .and_then(|labels| labels.into_iter().next())
            {
                return Some(label);
            }
        }
        document
            .xpath_query(b"ancestor::label[1]", Some(&self.node), &[])
            .and_then(|labels| labels.into_iter().next())
    }

    /// `FormField::setValue()`: the value as a string (`''` for `null`).
    pub(crate) fn set_value(&mut self, value: &Value, class: &str) -> Result<(), Error> {
        let string = to_string(value, class, "?string")?;
        self.value = Value::from(string.unwrap_or_default());
        Ok(())
    }

    /// `isDisabled()`.
    #[must_use]
    pub fn is_disabled(&self) -> bool {
        self.node.has_attribute("disabled") || is_in_disabled_fieldset(&self.node)
    }
}

/// `isInDisabledFieldset()`: whether the node is inside a disabled
/// fieldset, outside of that fieldset's first legend.
pub(crate) fn is_in_disabled_fieldset(node: &DomNode) -> bool {
    let mut child = node.clone();
    while let Some(parent) = child.parent_node().filter(DomNode::is_element) {
        if parent.node_name() == "fieldset"
            && parent.has_attribute("disabled")
            && first_legend(&parent).as_ref() != Some(&child)
        {
            return true;
        }
        child = parent;
    }
    false
}

/// `getFirstLegend()`.
fn first_legend(fieldset: &DomNode) -> Option<DomNode> {
    fieldset
        .child_nodes()
        .into_iter()
        .find(|child| child.is_element() && child.node_name() == "legend")
}

/// A `?string` parameter: `None` for `null`, a scalar coerced as PHP
/// does, and PHP's `TypeError` for an array.
pub(crate) fn to_string(value: &Value, class: &str, r#type: &str) -> Result<Option<String>, Error> {
    if matches!(value, Value::Null) {
        return Ok(None);
    }
    value
        .to_php_string()
        .map(|s| Some(String::from_utf8_lossy(s.as_bytes()).into_owned()))
        .ok_or_else(|| {
            Error::Type(format!(
                "Symfony\\Component\\DomCrawler\\Field\\{class}::setValue(): Argument #1 ($value) must be of type {type}, {} given",
                if matches!(value, Value::Array(_)) { "array" } else { "object" },
                type = r#type,
            ))
        })
}
