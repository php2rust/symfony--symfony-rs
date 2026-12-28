//! Port of Symfony\Component\Form\ChoiceList\View\ChoiceGroupView.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/View/ChoiceGroupView.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// `ChoiceGroupView`: a group of choice views (and groups).
#[derive(Debug, Clone)]
pub struct ChoiceGroupView {
    /// `$label`: a string or a `TranslatableInterface` object.
    pub label: Value,
    /// `$choices`: [`super::ChoiceView`] and `ChoiceGroupView` objects.
    pub choices: PhpArray,
}

impl ChoiceGroupView {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\ChoiceList\\View\\ChoiceGroupView";

    /// `new ChoiceGroupView($label, $choices)`.
    pub fn new(label: impl Into<Value>, choices: PhpArray) -> Self {
        Self {
            label: label.into(),
            choices,
        }
    }

    /// The view as a PHP object value.
    pub fn object(self) -> Value {
        Value::new_object(self)
    }
}

impl PhpObject for ChoiceGroupView {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(Self::CLASS)
            || class.eq_ignore_ascii_case("IteratorAggregate")
            || class.eq_ignore_ascii_case("Traversable")
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("label", self.label.clone());
        properties.insert("choices", Value::from(self.choices.clone()));
        properties
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.properties()
            .get(&php2rs_compatibility_tools::value::Key::from_bytes(name))
            .cloned()
    }

    /// `getIterator()`: the choices.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self
            .choices
            .iter()
            .map(|(key, value)| (key.to_value(), value.clone()))
            .collect()))
    }
}
