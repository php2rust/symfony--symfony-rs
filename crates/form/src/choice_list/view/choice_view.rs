//! Port of Symfony\Component\Form\ChoiceList\View\ChoiceView.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/View/ChoiceView.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Value};

/// `ChoiceView`: one choice as a template sees it.
#[derive(Debug, Clone)]
pub struct ChoiceView {
    /// `$data`: the choice.
    pub data: Value,
    /// `$value`.
    pub value: PhpString,
    /// `$label`: a string, a `TranslatableInterface` object or `false`.
    pub label: Value,
    /// `$attr`.
    pub attr: PhpArray,
    /// `$labelTranslationParameters`.
    pub label_translation_parameters: PhpArray,
    /// `$help`: a string, a `TranslatableInterface` object or `null`.
    pub help: Value,
}

impl ChoiceView {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\ChoiceList\\View\\ChoiceView";

    /// `new ChoiceView($data, $value, $label, $attr, $labelTranslationParameters)`;
    /// [`Self::with_help`] sets `$help`.
    pub fn new(
        data: Value,
        value: impl Into<PhpString>,
        label: Value,
        attr: PhpArray,
        label_translation_parameters: PhpArray,
    ) -> Self {
        Self {
            data,
            value: value.into(),
            label,
            attr,
            label_translation_parameters,
            help: Value::Null,
        }
    }

    /// The view with a `$help`.
    #[must_use]
    pub fn with_help(mut self, help: Value) -> Self {
        self.help = help;
        self
    }

    /// The view as a PHP object value.
    pub fn object(self) -> Value {
        Value::new_object(self)
    }
}

impl PhpObject for ChoiceView {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("data", self.data.clone());
        properties.insert("value", Value::String(self.value.clone()));
        properties.insert("label", self.label.clone());
        properties.insert("attr", Value::from(self.attr.clone()));
        properties.insert(
            "labelTranslationParameters",
            Value::from(self.label_translation_parameters.clone()),
        );
        properties.insert("help", self.help.clone());
        properties
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.properties()
            .get(&php2rs_compatibility_tools::value::Key::from_bytes(name))
            .cloned()
    }
}
