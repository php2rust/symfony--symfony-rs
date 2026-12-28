//! Port of Symfony\Component\Form\Extension\Core\Type\ChoiceType.php.
//!
//! The choice list is the `choice_list` config attribute as a PHP value
//! ([`choice_list_value`]); the `choice_loader` option is a
//! [`choice_loader_value`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/ChoiceType.php

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, ops};
use symfony_options_resolver::exception::Error as ResolverError;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};
use symfony_translation_contracts::{TranslatorInterface, strtr};

use super::sorted_choice_views::{
    SharedChoiceListView, SortedChoiceViews, choice_view_names, sort_choice_list_view,
};
use super::{array_option, checkbox_type, option, radio_type, resolver_error};
use crate::callable::Callable;
use crate::choice_list::ChoiceListRef;
use crate::choice_list::factory::cache::{
    ChoiceAttr, ChoiceFieldName, ChoiceFilter, ChoiceHelp, ChoiceLabel, ChoiceLoader,
    ChoiceTranslationParameters, ChoiceValue, GroupBy, PreferredChoice,
};
use crate::choice_list::factory::caching_factory_decorator::CachingFactoryDecorator;
use crate::choice_list::factory::choice_list_factory_interface::{
    ChoiceListFactoryRef, ViewOptions,
};
use crate::choice_list::factory::default_choice_list_factory::DefaultChoiceListFactory;
use crate::choice_list::factory::property_access_decorator::PropertyAccessDecorator;
use crate::choice_list::loader::LazyChoiceLoader;
use crate::choice_list::values::{
    CHOICE_LOADER_INTERFACE, choice_list_of, choice_list_value, choice_loader_of,
    choice_loader_value,
};
use crate::choice_list::view::{ChoiceGroupView, ChoiceListView, ChoiceListViewRef, ChoiceView};
use crate::exception::{Class, Error};
use crate::extension::core::data_mapper::{CheckboxListMapper, RadioListMapper};
use crate::extension::core::data_transformer::{
    ChoiceToValueTransformer, ChoicesToValuesTransformer,
};
use crate::extension::core::event_listener::MergeCollectionListener;
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_error::FormError;
use crate::form_event::listener;
use crate::form_interface::{FormInterface, FormRef, form_object};
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::util::weak_map::WeakMap;
use crate::{form_events, php};

/// `$unknownValuesByForm`: the submitted values that are not choices.
type UnknownValues = WeakMap<dyn FormInterface, PhpArray>;

/// `ChoiceType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\ChoiceType";

/// `PropertyPath::class`.
const PROPERTY_PATH: &str = "Symfony\\Component\\PropertyAccess\\PropertyPath";

/// `ChoiceType`: a choice among a list, as a select tag, radio buttons
/// or checkboxes.
#[derive(Clone)]
pub struct ChoiceType {
    choice_list_factory: ChoiceListFactoryRef,
    translator: Option<Arc<dyn TranslatorInterface>>,
    sorted_choice_views: Arc<SortedChoiceViews>,
}

impl std::fmt::Debug for ChoiceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChoiceType")
            .field("translator", &self.translator.is_some())
            .finish_non_exhaustive()
    }
}

impl Default for ChoiceType {
    fn default() -> Self {
        Self::new(None, None)
    }
}

/// A form error as an options resolver error, for a closure of the
/// options.
fn closure_error(error: &Error) -> ResolverError {
    ResolverError::other(error.class_name(), error.message.clone())
}

/// `$options[$name]` as a bool.
fn bool_option(options: &PhpArray, name: &str) -> bool {
    option(options, name).is_truthy()
}

/// The key of a value in `array_flip()` and `isset($array[$value])`:
/// only strings and integers (`null` is `''` for `isset()`).
fn flip_key(value: &Value) -> Option<Key> {
    match value {
        Value::String(_) | Value::Int(_) => Key::from_value(value),
        _ => None,
    }
}

/// `implode('", "', array_keys($array))`.
fn implode_keys(array: &PhpArray) -> String {
    php::implode_keys(&array.keys().cloned().collect::<Vec<_>>())
}

impl ChoiceType {
    /// `new ChoiceType($choiceListFactory, $translator)`.
    pub fn new(
        choice_list_factory: Option<ChoiceListFactoryRef>,
        translator: Option<Arc<dyn TranslatorInterface>>,
    ) -> Self {
        let choice_list_factory = choice_list_factory.unwrap_or_else(|| {
            Arc::new(CachingFactoryDecorator::new(Arc::new(
                PropertyAccessDecorator::new(Arc::new(DefaultChoiceListFactory), None),
            )))
        });
        Self {
            choice_list_factory,
            translator,
            sorted_choice_views: Arc::default(),
        }
    }

    /// `createChoiceList($options)`.
    fn create_choice_list(&self, options: &PhpArray) -> Result<ChoiceListRef, Error> {
        let choice_loader = option(options, "choice_loader");
        if !matches!(choice_loader, Value::Null) {
            let Some(loader) = choice_loader_of(&choice_loader) else {
                return Err(Error::unexpected_type(
                    &choice_loader,
                    CHOICE_LOADER_INTERFACE,
                ));
            };
            return self.choice_list_factory.create_list_from_loader(
                loader,
                &option(options, "choice_value"),
                &option(options, "choice_filter"),
            );
        }

        // Harden against NULL values (like in EntityType and ModelType)
        let choices = match option(options, "choices") {
            Value::Null => Value::Array(PhpArray::new()),
            choices => choices,
        };

        self.choice_list_factory.create_list_from_choices(
            &choices,
            &option(options, "choice_value"),
            &option(options, "choice_filter"),
        )
    }

    /// `createChoiceListView($choiceList, $options)`.
    fn create_choice_list_view(
        &self,
        choice_list: &ChoiceListRef,
        options: &PhpArray,
    ) -> Result<Arc<ChoiceListView>, Error> {
        self.choice_list_factory.create_view(
            choice_list,
            &ViewOptions {
                preferred_choices: option(options, "preferred_choices"),
                label: option(options, "choice_label"),
                index: option(options, "choice_name"),
                group_by: option(options, "group_by"),
                attr: option(options, "choice_attr"),
                label_translation_parameters: option(options, "choice_translation_parameters"),
                duplicate_preferred_choices: bool_option(options, "duplicate_preferred_choices"),
                help: option(options, "choice_help"),
            },
        )
    }

    /// The preferred choices and the choices of a view, sorted by their
    /// translated label.
    fn sorted_choices(
        &self,
        choice_list_view: &ChoiceListViewRef,
        options: &PhpArray,
        translation_domain: &Value,
    ) -> Result<(PhpArray, PhpArray), Error> {
        let translator_locale = self.translator.as_ref().map(|t| t.get_locale());
        let locale = match option(options, "choice_translation_locale") {
            Value::Null => translator_locale
                .clone()
                .unwrap_or_else(php2rs_compatibility_tools::intl::Locale::get_default),
            locale => php::string_cast(&locale)?.to_string_lossy().into_owned(),
        };
        let domain = match translation_domain {
            Value::String(domain) => Some(domain.clone()),
            Value::Null => None,
            // `false`: no domain has this name
            _ => Some(PhpString::from("\0false")),
        };
        let key = (locale, translator_locale, domain);

        let cached = self
            .sorted_choice_views
            .read(choice_list_view, |views| views.get(&key).cloned())
            .flatten();
        if let Some(sorted) = cached {
            return Ok(sorted);
        }

        let sorted = sort_choice_list_view(
            choice_list_view,
            &key.0,
            self.translator.as_deref(),
            translation_domain,
        )?;
        if !self.sorted_choice_views.contains(choice_list_view) {
            self.sorted_choice_views
                .insert(choice_list_view, HashMap::new());
        }
        self.sorted_choice_views.change(choice_list_view, |views| {
            views.insert(key, sorted.clone());
        });
        Ok(sorted)
    }
}

/// `addSubForms($builder, $choiceViews, $options)`: the sub fields of an
/// expanded choice field.
fn add_sub_forms(
    builder: &dyn FormBuilderInterface,
    choice_views: &PhpArray,
    options: &PhpArray,
) -> Result<(), Error> {
    for (name, choice_view) in choice_views.iter() {
        // Flatten groups
        if let Value::Array(choice_views) = choice_view {
            add_sub_forms(builder, choice_views, options)?;
            continue;
        }

        let Some(object) = choice_view.as_object() else {
            continue;
        };

        if let Some(group) = object.downcast_ref::<ChoiceGroupView>() {
            add_sub_forms(builder, &group.choices, options)?;
            continue;
        }

        if let Some(view) = object.downcast_ref::<ChoiceView>() {
            let name = String::from_utf8_lossy(&name.bytes()).into_owned();
            add_sub_form(builder, &name, view, options)?;
        }
    }
    Ok(())
}

/// Expanded choices are rendered from the children, which were added in the
/// unsorted order: the children follow the sorted choices of the view.
fn sort_children(view: &FormViewRef) {
    let mut names = vec![Key::from("placeholder")];
    for choices in ["preferred_choices", "choices"] {
        if let Value::Array(choice_views) = view.var(choices) {
            choice_view_names(&choice_views, &mut names);
        }
    }

    let mut children = view.children();
    let mut sorted = Vec::with_capacity(children.len());
    for name in names {
        if let Some(at) = children
            .iter()
            .position(|(child, _)| child.as_bytes() == &*name.bytes())
        {
            sorted.push(children.remove(at));
        }
    }
    sorted.append(&mut children);
    view.set_children(sorted);
}

/// `addSubForm($builder, $name, $choiceView, $options)`.
fn add_sub_form(
    builder: &dyn FormBuilderInterface,
    name: &str,
    choice_view: &ChoiceView,
    options: &PhpArray,
) -> Result<(), Error> {
    let mut choice_opts = PhpArray::new();
    choice_opts.insert(Key::from("value"), Value::String(choice_view.value.clone()));
    choice_opts.insert(Key::from("label"), choice_view.label.clone());
    choice_opts.insert(Key::from("label_html"), option(options, "label_html"));
    choice_opts.insert(Key::from("help"), choice_view.help.clone());
    choice_opts.insert(Key::from("help_html"), option(options, "help_html"));
    choice_opts.insert(Key::from("attr"), Value::Array(choice_view.attr.clone()));
    choice_opts.insert(
        Key::from("label_translation_parameters"),
        Value::Array(choice_view.label_translation_parameters.clone()),
    );
    choice_opts.insert(
        Key::from("translation_domain"),
        if name == "placeholder" {
            option(options, "translation_domain")
        } else {
            option(options, "choice_translation_domain")
        },
    );
    choice_opts.insert(Key::from("block_name"), Value::from("entry"));

    let choice_type = if bool_option(options, "multiple") {
        // The user can check 0 or more checkboxes. If required
        // is true, they are required to check all of them.
        choice_opts.insert(Key::from("required"), Value::Bool(false));
        checkbox_type::CLASS
    } else {
        radio_type::CLASS
    };

    builder.add(BuilderChild::from(name), Some(choice_type), choice_opts)?;
    Ok(())
}

/// The `PRE_SUBMIT` listener of an expanded or multiple choice field:
/// scalar submitted values become arrays that can be submitted to the
/// checkboxes and radio buttons.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the `multiple` and `expanded` options the closure uses"
)]
fn pre_submit(
    event: &mut crate::form_event::FormEvent,
    choice_list: &ChoiceListRef,
    multiple: bool,
    expanded: bool,
    unknown_values_by_form: &UnknownValues,
) -> Result<(), Error> {
    let form = Arc::clone(event.get_form());
    let mut data = event.get_data().clone();

    // Since the type always use mapper an empty array will not be
    // considered as empty in Form::submit(), we need to evaluate
    // empty data here so its value is submitted to sub forms
    if matches!(data, Value::Null) {
        let empty_data = form.get_config().get_empty_data();
        data = match Callable::from_value(&empty_data) {
            Some(empty_data) => empty_data.call(&[form_object(&form), data])?,
            None => empty_data,
        };
    }

    // Convert the submitted data to a string, if scalar, before
    // casting it to an array
    let data = match data {
        Value::Array(data) => data,
        data => {
            if multiple {
                return Err(Error::transformation_failed("Expected an array."));
            }

            PhpArray::list([Value::String(php::string_cast(&data)?)])
        }
    };

    // A map from submitted values to integers
    // The value of an unchecked checkbox is `null`
    let mut value_map = PhpArray::new();
    for (key, value) in data.iter() {
        if matches!(value, Value::Null) {
            continue;
        }
        // array_flip() skips the values that are not strings or ints
        if let Some(value) = flip_key(value) {
            value_map.insert(value, key.to_value());
        }
    }

    // Make a copy of the value map to determine whether any unknown
    // values were submitted
    let mut unknown = value_map.clone();

    // Reconstruct the data as mapping from child names to values
    let mut known_values = PhpArray::new();

    if expanded {
        for (name, child) in form.all() {
            let value = child.get_config().get_option("value", Value::Null);
            let key = match &value {
                Value::Null => Some(Key::from("")),
                value => php::array_key(value).ok(),
            };

            // Add the value to $data with the child's name as key
            if let Some(key) = key.filter(|key| value_map.contains_key(key)) {
                known_values.insert(Key::from(name.as_str()), value);
                unknown.remove(&key);
                continue;
            }

            known_values.insert(Key::from(name.as_str()), Value::Null);
        }
    } else {
        let mut values = Vec::new();
        for (key, _choice) in choice_list.get_choices_for_values(&data)?.iter() {
            let value = data.get(key).cloned().unwrap_or(Value::Null);
            if let Some(value_key) = flip_key(&value) {
                unknown.remove(&value_key);
            }
            values.push(value);
        }
        known_values = PhpArray::list(values);
    }

    // The empty value is always known, independent of whether a
    // field exists for it or not
    unknown.remove(&Key::from(""));

    // Throw exception if unknown values were submitted (multiple choices will be handled in a different event listener below)
    if !unknown.is_empty() && !multiple {
        return Err(Error::transformation_failed(format!(
            "The choices \"{}\" do not exist in the choice list.",
            implode_keys(&unknown)
        )));
    }

    if !unknown.is_empty() {
        unknown_values_by_form.insert(&form, unknown);
    }

    event.set_data(Value::Array(known_values))
}

/// `gettype($value)` for the values that are not scalars or arrays.
const fn gettype(value: &Value) -> &'static str {
    match value {
        Value::Null => "NULL",
        Value::Object(_) => "object",
        Value::Array(_) => "array",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        Value::String(_) => "string",
        Value::Resource(_) => "resource",
    }
}

impl FormTypeInterface for ChoiceType {
    fn class(&self) -> &'static str {
        CLASS
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in one piece"
    )]
    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let unknown_values_by_form: Arc<UnknownValues> = Arc::default();
        let choice_list = self.create_choice_list(options)?;
        builder.set_attribute("choice_list", choice_list_value(Arc::clone(&choice_list)))?;

        let multiple = bool_option(options, "multiple");
        let expanded = bool_option(options, "expanded");

        if expanded {
            builder.set_data_mapper(Some(if multiple {
                Arc::new(CheckboxListMapper)
            } else {
                Arc::new(RadioListMapper)
            }))?;

            // Initialize all choices before doing the index check below.
            // This helps in cases where index checks are optimized for non
            // initialized choice lists. For example, when using an SQL driver,
            // the index check would read in one SQL query and the initialization
            // requires another SQL query. When the initialization is done first,
            // one SQL query is sufficient.

            let choice_list_view = self.create_choice_list_view(&choice_list, options)?;
            builder.set_attribute(
                "choice_list_view",
                Value::new_object(SharedChoiceListView(Arc::clone(&choice_list_view))),
            )?;

            // Check if the choices already contain the empty value
            // Only add the placeholder option if this is not the case
            let placeholder = option(options, "placeholder");
            if !matches!(placeholder, Value::Null)
                && choice_list
                    .get_choices_for_values(&PhpArray::list([Value::from("")]))?
                    .is_empty()
            {
                let placeholder_view = ChoiceView::new(
                    Value::Null,
                    "",
                    placeholder,
                    array_option(options, "placeholder_attr"),
                    PhpArray::new(),
                );

                // "placeholder" is a reserved name
                add_sub_form(builder, "placeholder", &placeholder_view, options)?;
            }

            add_sub_forms(builder, &choice_list_view.preferred_choices, options)?;
            add_sub_forms(builder, &choice_list_view.choices, options)?;
        }

        if expanded || multiple {
            // Make sure that scalar, submitted values are converted to arrays
            // which can be submitted to the checkboxes/radio buttons
            let choice_list = Arc::clone(&choice_list);
            let unknown_values_by_form = Arc::clone(&unknown_values_by_form);
            builder.add_event_listener(
                form_events::PRE_SUBMIT,
                listener(move |event| {
                    pre_submit(
                        event,
                        &choice_list,
                        multiple,
                        expanded,
                        &unknown_values_by_form,
                    )
                }),
                0,
            )?;
        }

        if multiple {
            let message_template = match option(options, "invalid_message") {
                Value::Null => Value::from("The value {{ value }} is not valid."),
                message => message,
            };
            let message_template = php::string_cast(&message_template)?;
            let translator = self.translator.clone();

            builder.add_event_listener(
                form_events::POST_SUBMIT,
                listener(move |event| {
                    let form = event.get_form();
                    // Throw exception if unknown values were submitted
                    let Some(unknown) = unknown_values_by_form.take(form) else {
                        return Ok(());
                    };
                    let view_data = form.get_view_data()?;

                    let client_data_as_string = match &view_data {
                        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => {
                            php::string_cast(&view_data)?.to_string_lossy().into_owned()
                        }
                        Value::Array(_) => implode_keys(&unknown),
                        value => gettype(value).to_owned(),
                    };

                    let mut parameters = PhpArray::new();
                    parameters.insert(
                        Key::from("{{ value }}"),
                        Value::from(client_data_as_string.as_str()),
                    );
                    let message = match &translator {
                        Some(translator) => translator
                            .trans(
                                Some(message_template.as_bytes()),
                                &parameters,
                                Some("validators"),
                                None,
                            )
                            .map_err(Error::php)?,
                        None => {
                            strtr(message_template.as_bytes(), &parameters).map_err(Error::php)?
                        }
                    };

                    let cause = Error::transformation_failed(format!(
                        "The choices \"{client_data_as_string}\" do not exist in the choice list."
                    ));
                    form.add_error(FormError::new(
                        message.to_string_lossy().into_owned(),
                        Some(&message_template.to_string_lossy()),
                        parameters,
                        None,
                        cause.to_value(),
                    ))
                }),
                0,
            )?;

            // <select> tag with "multiple" option or list of checkbox inputs
            builder.add_view_transformer(
                Arc::new(ChoicesToValuesTransformer::new(Arc::clone(&choice_list))),
                false,
            )?;
        } else {
            // <select> tag without "multiple" option or list of radio inputs
            builder.add_view_transformer(
                Arc::new(ChoiceToValueTransformer::new(Arc::clone(&choice_list))),
                false,
            )?;
        }

        if multiple && bool_option(options, "by_reference") {
            // Make sure the collection created during the client->norm
            // transformation is merged back into the original collection
            builder.add_event_subscriber(Arc::new(MergeCollectionListener::new(true, true)))?;
        }

        // To avoid issues when the submitted choices are arrays (i.e. array to string conversions),
        // we have to ensure that all elements of the submitted choice data are NULL, strings or ints.
        builder.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(|event| {
                let Value::Array(data) = event.get_data() else {
                    return Ok(());
                };

                if data
                    .values()
                    .any(|v| !matches!(v, Value::Null | Value::String(_) | Value::Int(_)))
                {
                    return Err(Error::transformation_failed(
                        "All choices submitted must be NULL, strings or ints.",
                    ));
                }
                Ok(())
            }),
            256,
        )
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in one piece"
    )]
    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let mut choice_translation_domain = option(options, "choice_translation_domain");
        if view.parent().is_some() && matches!(choice_translation_domain, Value::Null) {
            choice_translation_domain = view.var("translation_domain");
        }

        let config = form.get_config();
        let choice_list_attribute = config.get_attribute("choice_list", Value::Null);
        let Some(choice_list) = choice_list_of(&choice_list_attribute) else {
            return Err(Error::unexpected_type(
                &choice_list_attribute,
                crate::choice_list::values::CHOICE_LIST_INTERFACE,
            ));
        };

        let stored_view = config
            .has_attribute("choice_list_view")
            .then(|| config.get_attribute("choice_list_view", Value::Null))
            .and_then(|value| SharedChoiceListView::of(&value));
        let choice_list_view = match stored_view {
            Some(view) => view,
            None => self.create_choice_list_view(&choice_list, options)?,
        };

        let multiple = bool_option(options, "multiple");
        let expanded = bool_option(options, "expanded");

        // The decision, whether a choice is selected, is potentially done
        // thousand of times during the rendering of a template. Provide a
        // closure here that is optimized for the value of the form, to
        // avoid making the type check inside the closure.
        let is_selected = if multiple {
            Callable::new(|arguments| {
                let choice = arguments.first().cloned().unwrap_or(Value::Null);
                Ok(Value::Bool(match arguments.get(1) {
                    Some(Value::Array(values)) => {
                        values.values().any(|value| value.identical(&choice))
                    }
                    _ => false,
                }))
            })
        } else {
            Callable::new(|arguments| {
                let choice = arguments.first().cloned().unwrap_or(Value::Null);
                let value = arguments.get(1).cloned().unwrap_or(Value::Null);
                Ok(Value::Bool(choice.identical(&value)))
            })
        };

        // Check if the choices already contain the empty value
        let placeholder_in_choices = choice_list_view.has_placeholder();

        let placeholder = option(options, "placeholder");
        let placeholder_attr = array_option(options, "placeholder_attr");
        let mut hidden = PhpArray::new();
        hidden.insert(Key::from("hidden"), Value::Bool(true));
        let optional_parent_shows_placeholder = bool_option(options, "required")
            && !form.is_required()
            && Value::Array(hidden).identical(&Value::Array(placeholder_attr.clone()));

        // Labels are sorted once translated, which is only possible here: the translation domain may be inherited from the parent view
        let (preferred_choices, choices) = if bool_option(options, "sort_choices") {
            self.sorted_choices(&choice_list_view, options, &choice_translation_domain)?
        } else {
            (
                choice_list_view.preferred_choices.clone(),
                choice_list_view.choices.clone(),
            )
        };

        view.with_vars(|vars| {
            vars.insert(Key::from("multiple"), Value::Bool(multiple));
            vars.insert(Key::from("expanded"), Value::Bool(expanded));
            vars.insert(
                Key::from("preferred_choices"),
                Value::Array(preferred_choices),
            );
            vars.insert(Key::from("choices"), Value::Array(choices));
            vars.insert(Key::from("separator"), option(options, "separator"));
            vars.insert(
                Key::from("separator_html"),
                option(options, "separator_html"),
            );
            vars.insert(Key::from("placeholder"), Value::Null);
            vars.insert(Key::from("placeholder_attr"), Value::Array(PhpArray::new()));
            vars.insert(
                Key::from("choice_translation_domain"),
                choice_translation_domain,
            );
            vars.insert(
                Key::from("choice_translation_parameters"),
                option(options, "choice_translation_parameters"),
            );
            vars.insert(Key::from("is_selected"), is_selected.to_value());
            vars.insert(
                Key::from("placeholder_in_choices"),
                Value::Bool(placeholder_in_choices),
            );

            // Only add the empty value option if this is not the case
            if !matches!(placeholder, Value::Null) && !placeholder_in_choices {
                vars.insert(Key::from("placeholder"), placeholder);
                vars.insert(
                    Key::from("placeholder_attr"),
                    Value::Array(placeholder_attr),
                );

                // The default hides the placeholder of required fields, but an optional parent makes the field optional too
                if optional_parent_shows_placeholder {
                    vars.insert(Key::from("placeholder_attr"), Value::Array(PhpArray::new()));
                }
            }
        });

        if multiple && !expanded {
            // Add "[]" to the name in case a select tag with multiple options is
            // displayed. Otherwise only one of the selected options is sent in the
            // POST request.
            let full_name = php::string_cast(&view.var("full_name"))?;
            let mut full_name = full_name.as_bytes().to_vec();
            full_name.extend_from_slice(b"[]");
            view.with_vars(|vars| {
                vars.insert(
                    Key::from("full_name"),
                    Value::String(php2rs_compatibility_tools::value::PhpString::from(
                        full_name,
                    )),
                );
            });
        }
        Ok(())
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = form;
        view.with_vars(|vars| {
            vars.insert(
                Key::from("duplicate_preferred_choices"),
                option(options, "duplicate_preferred_choices"),
            );
        });

        if bool_option(options, "expanded") {
            // Radio buttons should have the same name as the parent
            let mut child_name = php::string_cast(&view.var("full_name"))?
                .as_bytes()
                .to_vec();

            // Checkboxes should append "[]" to allow multiple selection
            if bool_option(options, "multiple") {
                child_name.extend_from_slice(b"[]");
            }

            let child_name = Value::String(php2rs_compatibility_tools::value::PhpString::from(
                child_name,
            ));
            for (_, child_view) in view.children() {
                child_view.with_vars(|vars| {
                    vars.insert(Key::from("full_name"), child_name.clone());
                });
            }

            if bool_option(options, "sort_choices") {
                sort_children(view);
            }
        }
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in one piece"
    )]
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let empty_data = DefaultValue::lazy(|options| {
            let expanded = options.offset_get("expanded")?.is_truthy();
            let multiple = options.offset_get("multiple")?.is_truthy();
            Ok(if expanded && !multiple {
                Value::Null
            } else if multiple {
                Value::Array(PhpArray::new())
            } else {
                Value::from("")
            })
        });

        let placeholder_default = DefaultValue::lazy(|options| {
            Ok(if options.offset_get("required")?.is_truthy() {
                Value::Null
            } else {
                Value::from("")
            })
        });

        let placeholder_normalizer = OptionClosure::new(|options, placeholder| {
            let required = options.offset_get("required")?.is_truthy();
            let expanded = options.offset_get("expanded")?.is_truthy();
            let size_over_one = match options.offset_get("attr")? {
                Value::Array(attr) => attr.get(&Key::from("size")).is_some_and(|size| {
                    !matches!(size, Value::Null) && ops::less(&Value::Int(1), size)
                }),
                _ => false,
            };
            Ok(if options.offset_get("multiple")?.is_truthy() {
                // never use an empty value for this case
                Value::Null
            } else if required && (expanded || size_over_one) {
                // placeholder for required radio buttons or a select with size > 1 does not make sense
                Value::Null
            } else if matches!(placeholder, Value::Bool(false)) {
                // an empty value should be added but the user decided otherwise
                Value::Null
            } else if expanded && placeholder.identical(&Value::from("")) {
                // never use an empty label for radio buttons
                Value::from("None")
            } else {
                // empty value has been set explicitly
                placeholder
            })
        });

        let compound = DefaultValue::lazy(|options| options.offset_get("expanded"));

        let choice_translation_domain_normalizer =
            OptionClosure::new(|options, choice_translation_domain| {
                if matches!(choice_translation_domain, Value::Bool(true)) {
                    return options.offset_get("translation_domain");
                }

                Ok(choice_translation_domain)
            })
            .declared(php::closure_declaration(
                CLASS,
                "Extension/Core/Type/ChoiceType.php",
                (378, 384),
                &[(php::OPTIONS, "options"), ("", "choiceTranslationDomain")],
            ));

        let choice_loader_normalizer = OptionClosure::new(|options, choice_loader| {
            if !options.offset_get("choice_lazy")?.is_truthy() {
                return Ok(choice_loader);
            }

            let Some(loader) = choice_loader_of(&choice_loader) else {
                return Err(closure_error(&Error::new(
                    Class::Logic,
                    "The \"choice_lazy\" option can only be used if the \"choice_loader\" option is set.",
                )));
            };

            Ok(choice_loader_value(Arc::new(LazyChoiceLoader::new(loader))))
        });

        let placeholder_attr = DefaultValue::lazy(|options| {
            let mut attr = PhpArray::new();
            if options.offset_get("required")?.is_truthy() {
                attr.insert(Key::from("hidden"), Value::Bool(true));
            }
            Ok(Value::Array(attr))
        });

        (|| {
            resolver.set_defaults([
                ("multiple", DefaultValue::from(false)),
                ("expanded", DefaultValue::from(false)),
                ("choices", DefaultValue::from(PhpArray::new())),
                ("choice_filter", DefaultValue::from(Value::Null)),
                ("choice_lazy", DefaultValue::from(false)),
                ("choice_loader", DefaultValue::from(Value::Null)),
                ("choice_label", DefaultValue::from(Value::Null)),
                ("choice_name", DefaultValue::from(Value::Null)),
                ("choice_value", DefaultValue::from(Value::Null)),
                ("choice_attr", DefaultValue::from(Value::Null)),
                ("choice_help", DefaultValue::from(Value::Null)),
                (
                    "choice_translation_parameters",
                    DefaultValue::from(PhpArray::new()),
                ),
                ("preferred_choices", DefaultValue::from(PhpArray::new())),
                ("separator", DefaultValue::from("-------------------")),
                ("separator_html", DefaultValue::from(false)),
                ("duplicate_preferred_choices", DefaultValue::from(true)),
                ("group_by", DefaultValue::from(Value::Null)),
                ("sort_choices", DefaultValue::from(false)),
                ("empty_data", empty_data),
                ("placeholder", placeholder_default),
                ("placeholder_attr", placeholder_attr),
                ("error_bubbling", DefaultValue::from(false)),
                ("compound", compound),
                // The view data is always a string or an array of strings,
                // even if the "data" option is manually set to an object.
                // See https://github.com/symfony/symfony/pull/5582
                ("data_class", DefaultValue::from(Value::Null)),
                ("choice_translation_domain", DefaultValue::from(true)),
                ("trim", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("The selected choice is invalid."),
                ),
            ])?;

            resolver.set_normalizer("placeholder", placeholder_normalizer)?;
            resolver.set_normalizer(
                "choice_translation_domain",
                choice_translation_domain_normalizer,
            )?;
            resolver.set_normalizer("choice_loader", choice_loader_normalizer)?;
            // The intl extension the option needs is always there
            resolver.set_normalizer(
                "sort_choices",
                OptionClosure::new(|_, sort_choices| Ok(sort_choices)),
            )?;

            resolver.set_allowed_types("choices", ["null", "array", "Traversable"])?;
            resolver.set_allowed_types("choice_translation_domain", ["null", "bool", "string"])?;
            resolver.set_allowed_types("choice_lazy", "bool")?;
            resolver.set_allowed_types(
                "choice_loader",
                ["null", CHOICE_LOADER_INTERFACE, ChoiceLoader::CLASS],
            )?;
            resolver.set_allowed_types(
                "choice_filter",
                ["null", "callable", "string", PROPERTY_PATH, ChoiceFilter::CLASS],
            )?;
            resolver.set_allowed_types(
                "choice_label",
                ["null", "bool", "callable", "string", PROPERTY_PATH, ChoiceLabel::CLASS],
            )?;
            resolver.set_allowed_types(
                "choice_name",
                ["null", "callable", "string", PROPERTY_PATH, ChoiceFieldName::CLASS],
            )?;
            resolver.set_allowed_types(
                "choice_value",
                ["null", "callable", "string", PROPERTY_PATH, ChoiceValue::CLASS],
            )?;
            resolver.set_allowed_types(
                "choice_attr",
                ["null", "array", "callable", "string", PROPERTY_PATH, ChoiceAttr::CLASS],
            )?;
            resolver.set_allowed_types(
                "choice_help",
                ["null", "array", "callable", "string", PROPERTY_PATH, ChoiceHelp::CLASS],
            )?;
            resolver.set_allowed_types(
                "choice_translation_parameters",
                ["null", "array", "callable", ChoiceTranslationParameters::CLASS],
            )?;
            resolver.set_allowed_types("placeholder_attr", ["array"])?;
            resolver.set_allowed_types(
                "preferred_choices",
                ["array", "Traversable", "callable", "string", PROPERTY_PATH, PreferredChoice::CLASS],
            )?;
            resolver.set_allowed_types("separator", ["string"])?;
            resolver.set_allowed_types("separator_html", ["bool"])?;
            resolver.set_allowed_types("duplicate_preferred_choices", "bool")?;
            resolver.set_allowed_types(
                "group_by",
                ["null", "callable", "string", PROPERTY_PATH, GroupBy::CLASS],
            )?;

            resolver.set_allowed_types("sort_choices", "bool")?;

            resolver.set_info(
                "sort_choices",
                "Sort the choices by their translated label, in the alphabetical order of the locale.",
            )?;
            resolver.set_info(
                "choice_lazy",
                "Load choices on demand. When set to true, only the selected choices are loaded and rendered.",
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "choice".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
