//! Port of Symfony\Component\Form\ChoiceList\ChoiceList.php.
//!
//! The options come back as PHP objects ([`Value`]), as the choice type
//! passes its options to the factories; the loader comes back as a
//! [`ChoiceLoaderRef`]. `form_type` is the form type or type extension
//! object: its address is its id.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/ChoiceList.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::callable::Callable;
use crate::choice_list::factory::cache::{
    ChoiceAttr, ChoiceFieldName, ChoiceFilter, ChoiceHelp, ChoiceLabel, ChoiceLoader,
    ChoiceTranslationParameters, ChoiceValue, GroupBy, PreferredChoice,
};
use crate::choice_list::loader::{CallbackChoiceLoader, ChoiceLoaderRef};

/// `ChoiceList`: static methods that create cacheable choice list
/// options.
#[derive(Debug)]
pub struct ChoiceList(());

impl ChoiceList {
    /// `ChoiceList::lazy($formType, $choices, $vary)`: a cacheable loader
    /// of what a callable returns.
    pub fn lazy<T: ?Sized>(form_type: &T, choices: Callable, vary: &Value) -> ChoiceLoaderRef {
        Self::loader(
            form_type,
            Arc::new(CallbackChoiceLoader::new(choices)),
            vary,
        )
    }

    /// `ChoiceList::loader($formType, $loader, $vary)`.
    pub fn loader<T: ?Sized>(
        form_type: &T,
        loader: ChoiceLoaderRef,
        vary: &Value,
    ) -> ChoiceLoaderRef {
        Arc::new(ChoiceLoader::new(form_type, loader, vary))
    }

    /// [`ChoiceList::loader`] for the form type with the id
    /// `form_type_id`
    /// ([`object_id`](crate::choice_list::factory::caching_factory_decorator::object_id)):
    /// for an option closure, which cannot keep a reference to the type.
    pub fn loader_for_id(
        form_type_id: i64,
        loader: ChoiceLoaderRef,
        vary: &Value,
    ) -> ChoiceLoaderRef {
        Arc::new(ChoiceLoader::for_id(form_type_id, loader, vary))
    }

    /// [`ChoiceList::lazy`] for the form type with the id `form_type_id`.
    pub fn lazy_for_id(form_type_id: i64, choices: Callable, vary: &Value) -> ChoiceLoaderRef {
        Self::loader_for_id(
            form_type_id,
            Arc::new(CallbackChoiceLoader::new(choices)),
            vary,
        )
    }

    /// `ChoiceList::value($formType, $value, $vary)`: a callable or an
    /// array.
    pub fn value<T: ?Sized>(form_type: &T, value: Value, vary: &Value) -> Value {
        ChoiceValue::new(form_type, value, vary).object()
    }

    /// `ChoiceList::filter($formType, $filter, $vary)`: a callable or an
    /// array.
    pub fn filter<T: ?Sized>(form_type: &T, filter: Value, vary: &Value) -> Value {
        ChoiceFilter::new(form_type, filter, vary).object()
    }

    /// `ChoiceList::label($formType, $label, $vary)`: a callable or
    /// `false`.
    pub fn label<T: ?Sized>(form_type: &T, label: Value, vary: &Value) -> Value {
        ChoiceLabel::new(form_type, label, vary).object()
    }

    /// `ChoiceList::fieldName($formType, $fieldName, $vary)`: a callable
    /// or an array.
    pub fn field_name<T: ?Sized>(form_type: &T, field_name: Value, vary: &Value) -> Value {
        ChoiceFieldName::new(form_type, field_name, vary).object()
    }

    /// `ChoiceList::attr($formType, $attr, $vary)`: a callable or an
    /// array.
    pub fn attr<T: ?Sized>(form_type: &T, attr: Value, vary: &Value) -> Value {
        ChoiceAttr::new(form_type, attr, vary).object()
    }

    /// `ChoiceList::help($formType, $help, $vary)`: a callable or an
    /// array.
    pub fn help<T: ?Sized>(form_type: &T, help: Value, vary: &Value) -> Value {
        ChoiceHelp::new(form_type, help, vary).object()
    }

    /// `ChoiceList::translationParameters($formType, $translationParameters,
    /// $vary)`: a callable or an array.
    pub fn translation_parameters<T: ?Sized>(
        form_type: &T,
        translation_parameters: Value,
        vary: &Value,
    ) -> Value {
        ChoiceTranslationParameters::new(form_type, translation_parameters, vary).object()
    }

    /// `ChoiceList::groupBy($formType, $groupBy, $vary)`: a callable or an
    /// array.
    pub fn group_by<T: ?Sized>(form_type: &T, group_by: Value, vary: &Value) -> Value {
        GroupBy::new(form_type, group_by, vary).object()
    }

    /// `ChoiceList::preferred($formType, $preferred, $vary)`: a callable or
    /// an array.
    pub fn preferred<T: ?Sized>(form_type: &T, preferred: Value, vary: &Value) -> Value {
        PreferredChoice::new(form_type, preferred, vary).object()
    }
}
