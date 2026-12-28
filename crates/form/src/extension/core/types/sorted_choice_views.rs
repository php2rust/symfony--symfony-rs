//! What `ChoiceType` does for its `sort_choices` option: the views of a
//! choice list sorted by their translated label.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use symfony_translation_contracts::translatable_object::TranslatableObject;
use symfony_translation_contracts::{TranslatorInterface, TranslatorTrait};

use crate::choice_list::view::{ChoiceGroupView, ChoiceListView, ChoiceListViewRef, ChoiceView};
use crate::exception::Error;
use crate::php;
use crate::util::numeric_collator::NumericCollator;
use crate::util::weak_map::WeakMap;

/// The sorted preferred choices and choices of a choice list view, by the
/// locale, the translator's locale and the translation domain
/// (`$sortedChoiceViews`).
pub(super) type SortedChoiceViews =
    WeakMap<ChoiceListView, HashMap<(String, Option<String>, Option<PhpString>), SortedViews>>;

/// The sorted preferred choices and choices.
pub(super) type SortedViews = (PhpArray, PhpArray);

/// The `choice_list_view` config attribute: a choice list view that keeps
/// its identity.
#[derive(Debug, Clone)]
pub(super) struct SharedChoiceListView(pub ChoiceListViewRef);

impl PhpObject for SharedChoiceListView {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.0.property(name)
    }
}

impl SharedChoiceListView {
    /// The choice list view of an attribute.
    pub(super) fn of(value: &Value) -> Option<ChoiceListViewRef> {
        let object = value.as_object()?;
        object
            .downcast_ref::<Self>()
            .map(|view| Arc::clone(&view.0))
            .or_else(|| {
                object
                    .downcast_ref::<ChoiceListView>()
                    .map(|view| Arc::new(view.clone()))
            })
    }
}

/// `sortChoiceListView($choiceListView, $locale, $translationDomain)`.
pub(super) fn sort_choice_list_view(
    choice_list_view: &ChoiceListView,
    locale: &str,
    translator: Option<&dyn TranslatorInterface>,
    translation_domain: &Value,
) -> Result<SortedViews, Error> {
    let sorter = Sorter {
        collator: NumericCollator::new(locale)?,
        translator,
        translation_domain,
    };
    Ok((
        sorter.sort_choice_views(&choice_list_view.preferred_choices)?,
        sorter.sort_choice_views(&choice_list_view.choices)?,
    ))
}

/// `getChoiceViewNames($choiceViews)`: the names of the choices, also of
/// those in groups.
pub(super) fn choice_view_names(choice_views: &PhpArray, names: &mut Vec<Key>) {
    for (name, choice_view) in choice_views.iter() {
        match group_of(choice_view) {
            Some(group) => choice_view_names(&group.choices, names),
            None => names.push(name.clone()),
        }
    }
}

/// `$choiceView instanceof ChoiceGroupView`.
fn group_of(choice_view: &Value) -> Option<&ChoiceGroupView> {
    choice_view.as_object()?.downcast_ref::<ChoiceGroupView>()
}

/// `$choiceView instanceof ChoiceView`.
fn choice_of(choice_view: &Value) -> Option<&ChoiceView> {
    choice_view.as_object()?.downcast_ref::<ChoiceView>()
}

/// What the choices are sorted with.
struct Sorter<'a> {
    collator: NumericCollator,
    translator: Option<&'a dyn TranslatorInterface>,
    translation_domain: &'a Value,
}

impl Sorter<'_> {
    /// `sortChoiceViews($choiceViews, $collator, $translationDomain)`.
    fn sort_choice_views(&self, choice_views: &PhpArray) -> Result<PhpArray, Error> {
        // The empty choice acts as placeholder and stays on top
        let mut sorted = PhpArray::new();
        let mut labels = Vec::new();
        for (key, choice_view) in choice_views.iter() {
            let entry = if let Some(group) = group_of(choice_view) {
                // Cached views are shared between forms and must not be modified
                let choices = self.sort_choice_views(&group.choices)?;
                (
                    self.translate_label(&group.label, &PhpArray::new())?,
                    (
                        key.clone(),
                        ChoiceGroupView::new(group.label.clone(), choices).object(),
                    ),
                )
            } else if let Some(choice) = choice_of(choice_view) {
                if choice.value.as_bytes().is_empty() {
                    sorted.insert(key.clone(), choice_view.clone());
                    continue;
                }
                (
                    self.translate_label(&choice.label, &choice.label_translation_parameters)?,
                    (key.clone(), choice_view.clone()),
                )
            } else {
                continue;
            };
            labels.push(entry);
        }

        self.collator.asort(&mut labels);

        for (_, (key, choice_view)) in labels {
            sorted.insert(key, choice_view);
        }
        Ok(sorted)
    }

    /// `translateLabel($label, $parameters, $translationDomain)`.
    fn translate_label(&self, label: &Value, parameters: &PhpArray) -> Result<PhpString, Error> {
        if matches!(label, Value::Bool(false)) {
            return Ok(PhpString::from(""));
        }

        if let Some(label) = TranslatableObject::of(label) {
            let identity = TranslatorTrait::new();
            return label
                .trans(self.translator.unwrap_or(&identity), None)
                .map_err(Error::php);
        }

        let label = php::string_cast(label)?;
        let Some(translator) = self
            .translator
            .filter(|_| !matches!(self.translation_domain, Value::Bool(false)))
        else {
            return Ok(label);
        };
        let domain = match self.translation_domain {
            Value::Null => None,
            domain => Some(php::string_cast(domain)?.to_string_lossy().into_owned()),
        };
        translator
            .trans(Some(label.as_bytes()), parameters, domain.as_deref(), None)
            .map_err(Error::php)
    }
}
