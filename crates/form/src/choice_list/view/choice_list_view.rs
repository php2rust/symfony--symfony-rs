//! Port of Symfony\Component\Form\ChoiceList\View\ChoiceListView.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/View/ChoiceListView.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

use crate::choice_list::view::ChoiceView;

/// A shared choice list view: PHP returns views as objects, so two
/// results can be the same view (`assertSame()`).
pub type ChoiceListViewRef = Arc<ChoiceListView>;

/// `ChoiceListView`: the views of a choice list's choices and preferred
/// choices.
#[derive(Debug, Clone, Default)]
pub struct ChoiceListView {
    /// `$choices`.
    pub choices: PhpArray,
    /// `$preferredChoices`.
    pub preferred_choices: PhpArray,
}

impl ChoiceListView {
    /// The class name.
    pub const CLASS: &'static str = "Symfony\\Component\\Form\\ChoiceList\\View\\ChoiceListView";

    /// `new ChoiceListView($choices, $preferredChoices)`.
    pub const fn new(choices: PhpArray, preferred_choices: PhpArray) -> Self {
        Self {
            choices,
            preferred_choices,
        }
    }

    /// `hasPlaceholder()`: whether the first choice (preferred, if any)
    /// is a choice view with the value `''`.
    pub fn has_placeholder(&self) -> bool {
        let views = if self.preferred_choices.is_empty() {
            &self.choices
        } else {
            &self.preferred_choices
        };
        views.first().is_some_and(|(_, first)| {
            first
                .as_object()
                .and_then(|o| o.downcast_ref::<ChoiceView>())
                .is_some_and(|view| view.value.as_bytes().is_empty())
        })
    }
}

impl PhpObject for ChoiceListView {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert("choices", Value::from(self.choices.clone()));
        properties.insert(
            "preferredChoices",
            Value::from(self.preferred_choices.clone()),
        );
        properties
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.properties()
            .get(&php2rs_compatibility_tools::value::Key::from_bytes(name))
            .cloned()
    }
}
