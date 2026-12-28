//! Port of Symfony\Component\Form\ChoiceList\Factory\DefaultChoiceListFactory.php.
//!
//! The view arrays are built as keyed lists of nodes and become PHP view
//! objects at the end; a group's node is the `ChoiceGroupView` that PHP
//! changes through `->choices`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/DefaultChoiceListFactory.php

use std::cmp::Ordering;
use std::sync::Arc;

use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, ops};

use crate::callable::Callable;
use crate::choice_list::factory::choice_list_factory_interface::{
    ChoiceListFactoryInterface, ViewOptions,
};
use crate::choice_list::loader::callback_choice_loader::returning;
use crate::choice_list::loader::{
    CallbackChoiceLoader, ChoiceLoaderRef, FilterChoiceLoaderDecorator,
};
use crate::choice_list::view::{ChoiceGroupView, ChoiceListView, ChoiceListViewRef, ChoiceView};
use crate::choice_list::{ArrayChoiceList, ChoiceListRef, LazyChoiceList};
use crate::exception::{Class, Error};
use crate::php::{array_key, array_search_strict, iterable_to_array, string_cast};

/// The interface a translatable label implements.
const TRANSLATABLE_INTERFACE: &str = "Symfony\\Contracts\\Translation\\TranslatableInterface";

/// The class name, for argument errors.
const CLASS: &str = "Symfony\\Component\\Form\\ChoiceList\\Factory\\DefaultChoiceListFactory";

/// A `TypeError` for an argument of the wrong type.
fn argument_error(method: &str, position: u8, name: &str, types: &str, value: &Value) -> Error {
    Error::php(Thrown::new(
        "TypeError",
        format!(
            "{CLASS}::{method}(): Argument #{position} (${name}) must be of type {types}, {} given",
            value.debug_type()
        ),
        0,
    ))
}

/// A `?callable` argument.
fn optional_callable(
    value: &Value,
    method: &str,
    position: u8,
    name: &str,
) -> Result<Option<Callable>, Error> {
    if matches!(value, Value::Null) {
        return Ok(None);
    }
    Callable::from_value(value)
        .map(Some)
        .ok_or_else(|| argument_error(method, position, name, "?callable", value))
}

/// `callable|false` `$label`.
#[derive(Debug, Clone)]
enum LabelOption {
    False,
    Callable(Callable),
}

/// `array|callable` `$attr` and `$labelTranslationParameters`.
#[derive(Debug, Clone)]
enum MapOption {
    Array(PhpArray),
    Callable(Callable),
}

/// An `array|callable` argument; `null` when `nullable`.
fn map_argument(
    value: &Value,
    position: u8,
    name: &str,
    nullable: bool,
) -> Result<Option<MapOption>, Error> {
    if let Some(callable) = Callable::from_value(value) {
        return Ok(Some(MapOption::Callable(callable)));
    }
    match value {
        Value::Array(array) => Ok(Some(MapOption::Array(array.clone()))),
        Value::Null if nullable => Ok(None),
        _ => Err(argument_error(
            "createView",
            position,
            name,
            if nullable {
                "callable|array|null"
            } else {
                "callable|array"
            },
            value,
        )),
    }
}

/// `DefaultChoiceListFactory`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultChoiceListFactory;

impl DefaultChoiceListFactory {
    /// `new DefaultChoiceListFactory()`.
    pub const fn new() -> Self {
        Self
    }
}

/// A PHP array in building: keys in order, set in place.
#[derive(Debug)]
struct Keyed<T>(Vec<(Key, T)>);

impl<T> Default for Keyed<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Keyed<T> {
    /// `$array[$key] = $value`.
    fn set(&mut self, key: Key, value: T) {
        if let Some(slot) = self.0.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            self.0.push((key, value));
        }
    }

    fn get(&self, key: &Key) -> Option<&T> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn get_mut(&mut self, key: &Key) -> Option<&mut T> {
        self.0.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A view in building.
#[derive(Debug)]
enum Node {
    /// A `ChoiceView` object.
    View(Value),
    /// A `ChoiceGroupView`: its label and choices.
    Group(Value, Keyed<Self>),
}

/// The views as a PHP array of view objects.
fn into_array(nodes: Keyed<Node>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, node) in nodes.0 {
        let value = match node {
            Node::View(view) => view,
            Node::Group(label, choices) => {
                ChoiceGroupView::new(label, into_array(choices)).object()
            }
        };
        array.insert(key, value);
    }
    array
}

/// An entry of `$preferredViewsOrder`: a preferred key, or the keys of a
/// group's preferred choices.
#[derive(Debug)]
enum Order {
    Value(Value),
    Group(Keyed<Value>),
}

/// `$isPreferred`.
enum IsPreferred {
    /// `array_search($choice, $preferredChoices, true)` over
    /// `array_values()`.
    Array(PhpArray),
    Callable(Callable),
}

/// The arguments `createView()` passes down unchanged, and `$index`.
struct Context<'a> {
    label: Option<&'a LabelOption>,
    keys: &'a PhpArray,
    /// `$index`: an incrementing integer, or a callable.
    counter: i64,
    index: Option<&'a Callable>,
    attr: Option<&'a MapOption>,
    label_translation_parameters: &'a MapOption,
    help: Option<&'a MapOption>,
    is_preferred: Option<IsPreferred>,
    duplicate_preferred_choices: bool,
}

/// The output arrays of `addChoiceView()`.
struct Views<'a> {
    preferred: &'a mut Keyed<Node>,
    order: &'a mut Keyed<Value>,
    other: &'a mut Keyed<Node>,
}

/// A `ChoiceView` constructor argument that must be an array.
fn array_argument(value: Value, position: u8, name: &str) -> Result<PhpArray, Error> {
    match value {
        Value::Array(array) => Ok(array),
        other => Err(Error::php(Thrown::new(
            "TypeError",
            format!(
                "{}::__construct(): Argument #{position} (${name}) must be of type array, {} given",
                ChoiceView::CLASS,
                other.debug_type()
            ),
            0,
        ))),
    }
}

/// `$attr` for a choice: the callable's result, or `$attr[$key] ?? []`.
fn map_option(
    option: Option<&MapOption>,
    arguments: &[Value],
    key: &Value,
) -> Result<Value, Error> {
    match option {
        Some(MapOption::Callable(callable)) => callable.call(arguments),
        Some(MapOption::Array(array)) => Ok(array
            .get(&array_key(key)?)
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
            .unwrap_or_else(|| Value::from(PhpArray::new()))),
        None => Ok(Value::from(PhpArray::new())),
    }
}

/// Whether `value` is a `TranslatableInterface` object.
fn is_translatable(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.instance_of(TRANSLATABLE_INTERFACE))
}

/// The help of a choice: the callable's result, or `$help[$key] ?? null`,
/// as a string unless it is translatable.
fn choice_help(
    option: Option<&MapOption>,
    arguments: &[Value],
    key: &Value,
) -> Result<Value, Error> {
    let help = match option {
        Some(MapOption::Callable(callable)) => callable.call(arguments)?,
        Some(MapOption::Array(array)) => {
            array.get(&array_key(key)?).cloned().unwrap_or(Value::Null)
        }
        None => Value::Null,
    };
    if matches!(help, Value::Null) || is_translatable(&help) {
        return Ok(help);
    }
    Ok(Value::String(string_cast(&help)?))
}

/// `addChoiceView()`.
fn add_choice_view(
    context: &mut Context<'_>,
    choice: &Value,
    value: &PhpString,
    views: &mut Views<'_>,
) -> Result<(), Error> {
    // $value may be an integer or a string, since it's stored in the array
    // keys. We want to guarantee it's a string though.
    let key = context
        .keys
        .get(&Key::from_bytes(value.as_bytes()))
        .cloned()
        .unwrap_or(Value::Null);
    let arguments = [choice.clone(), key.clone(), Value::String(value.clone())];
    let next_index = if let Some(index) = context.index {
        array_key(&index.call(&arguments)?)?
    } else {
        let next = Key::Int(context.counter);
        context.counter += 1;
        next
    };

    // BC normalize label to accept a false value
    let label = match context.label {
        // If the labels are null, use the original choice key by default
        None => Value::String(string_cast(&key)?),
        // If "choice_label" is set to false and "expanded" is true, the value false
        // should be passed on to the "label" option of the checkboxes/radio buttons
        Some(LabelOption::False) => Value::Bool(false),
        Some(LabelOption::Callable(label)) => {
            let dynamic_label = label.call(&arguments)?;
            match &dynamic_label {
                Value::Bool(false) => dynamic_label,
                label if is_translatable(label) => dynamic_label,
                _ => Value::String(string_cast(&dynamic_label)?),
            }
        }
    };

    let help = choice_help(context.help, &arguments, &key)?;

    let view = ChoiceView::new(
        choice.clone(),
        value.clone(),
        label,
        // The attributes may be a callable or a mapping from choice indices
        // to nested arrays
        array_argument(map_option(context.attr, &arguments, &key)?, 4, "attr")?,
        // The label translation parameters may be a callable or a mapping from choice indices
        // to nested arrays
        array_argument(
            map_option(Some(context.label_translation_parameters), &arguments, &key)?,
            5,
            "labelTranslationParameters",
        )?,
    )
    .with_help(help)
    .object();

    // $isPreferred may be null if no choices are preferred
    let preferred_key = match &context.is_preferred {
        None => None,
        Some(IsPreferred::Array(preferred)) => {
            array_search_strict(choice, preferred).map(|key| key.to_value())
        }
        Some(IsPreferred::Callable(callable)) => {
            Some(callable.call(&arguments)?).filter(|v| !matches!(v, Value::Bool(false)))
        }
    };
    if let Some(preferred_key) = preferred_key {
        views
            .preferred
            .set(next_index.clone(), Node::View(view.clone()));
        views.order.set(next_index.clone(), preferred_key);
        if context.duplicate_preferred_choices {
            views.other.set(next_index, Node::View(view));
        }
    } else {
        views.other.set(next_index, Node::View(view));
    }
    Ok(())
}

/// `addChoiceViewsFromStructuredValues()`.
fn add_choice_views_from_structured_values(
    context: &mut Context<'_>,
    values: &PhpArray,
    choices: &PhpArray,
    preferred_views: &mut Keyed<Node>,
    preferred_views_order: &mut Keyed<Value>,
    other_views: &mut Keyed<Node>,
) -> Result<(), Error> {
    for (key, value) in values.iter() {
        match value {
            Value::Null => {}
            // Add the contents of groups to new ChoiceGroupView instances
            Value::Array(group) => {
                let mut preferred_views_for_group = Keyed::default();
                let mut other_views_for_group = Keyed::default();
                add_choice_views_from_structured_values(
                    context,
                    group,
                    choices,
                    &mut preferred_views_for_group,
                    preferred_views_order,
                    &mut other_views_for_group,
                )?;

                let label = Value::String(PhpString::from(key.bytes().into_owned()));
                if !preferred_views_for_group.is_empty() {
                    preferred_views.set(
                        key.clone(),
                        Node::Group(label.clone(), preferred_views_for_group),
                    );
                }
                if !other_views_for_group.is_empty() {
                    other_views.set(key.clone(), Node::Group(label, other_views_for_group));
                }
            }
            // Add ungrouped items directly
            _ => {
                let value = string_cast(value)?;
                let choice = choices
                    .get(&Key::from_bytes(value.as_bytes()))
                    .cloned()
                    .unwrap_or(Value::Null);
                add_choice_view(
                    context,
                    &choice,
                    &value,
                    &mut Views {
                        preferred: preferred_views,
                        order: preferred_views_order,
                        other: other_views,
                    },
                )?;
            }
        }
    }
    Ok(())
}

/// A view or order array entry that PHP would use as a group but is not
/// one: refused.
fn not_a_group(key: &Key) -> Error {
    Error::new(
        Class::Logic,
        format!(
            "The group \"{}\" has the key of a choice view; this is not supported.",
            String::from_utf8_lossy(&key.bytes())
        ),
    )
}

/// `getGroupKey($groupLabel, $views)`: the key of a group's view.
///
/// Translatable group labels cannot be used as array keys. An opaque key
/// is generated for them instead, reusing the one of an equivalent label
/// so that choices sharing the same group label end up in the same group
/// view.
fn group_key(group_label: &Value, views: &Keyed<Node>) -> Key {
    if let Value::String(label) = group_label {
        return Key::from_bytes(label.as_bytes());
    }
    for (key, view) in &views.0 {
        if let Node::Group(label, _) = view
            && is_translatable(label)
            && loose_equals(label, group_label)
        {
            return key.clone();
        }
    }

    // Prefixing with a NUL byte avoids clashing with the integer keys of ungrouped choices
    let mut i = views.0.len();
    loop {
        let key = Key::from_bytes(format!("\0{i}").as_bytes());
        if views.get(&key).is_none() {
            return key;
        }
        i += 1;
    }
}

/// `addChoiceViewsGroupedByCallable()`.
#[expect(
    clippy::too_many_arguments,
    reason = "the output arrays of PHP's by-reference parameters"
)]
fn add_choice_views_grouped_by_callable(
    context: &mut Context<'_>,
    group_by: &Callable,
    choice: &Value,
    value: &PhpString,
    preferred_views: &mut Keyed<Node>,
    preferred_views_order: &mut Keyed<Order>,
    other_views: &mut Keyed<Node>,
    flat_order: &mut Keyed<Value>,
) -> Result<(), Error> {
    let key = context
        .keys
        .get(&Key::from_bytes(value.as_bytes()))
        .cloned()
        .unwrap_or(Value::Null);
    let group_labels = group_by.call(&[choice.clone(), key, Value::String(value.clone())])?;

    if matches!(group_labels, Value::Null) {
        // If the callable returns null, don't group the choice
        add_choice_view(
            context,
            choice,
            value,
            &mut Views {
                preferred: preferred_views,
                order: flat_order,
                other: other_views,
            },
        )?;
        for (key, order) in std::mem::take(&mut flat_order.0) {
            preferred_views_order.set(key, Order::Value(order));
        }
        return Ok(());
    }

    let group_labels = match group_labels {
        Value::Array(labels) => labels.values().cloned().collect(),
        label => vec![label],
    };
    for group_label in group_labels {
        let group_label = if is_translatable(&group_label) {
            group_label
        } else {
            Value::String(string_cast(&group_label)?)
        };
        let group_key = group_key(&group_label, preferred_views);
        // Initialize the group views if necessary. Unnecessarily built group
        // views will be cleaned up at the end of createView()
        if preferred_views.get(&group_key).is_none() {
            preferred_views.set(
                group_key.clone(),
                Node::Group(group_label.clone(), Keyed::default()),
            );
            other_views.set(
                group_key.clone(),
                Node::Group(group_label, Keyed::default()),
            );
        }
        if preferred_views_order.get(&group_key).is_none() {
            preferred_views_order.set(group_key.clone(), Order::Group(Keyed::default()));
        }

        let (Some(Node::Group(_, preferred)), Some(Order::Group(order))) = (
            preferred_views.get_mut(&group_key),
            preferred_views_order.get_mut(&group_key),
        ) else {
            return Err(not_a_group(&group_key));
        };
        let mut other_group = match other_views.get_mut(&group_key) {
            Some(Node::Group(_, other)) => std::mem::take(other),
            _ => return Err(not_a_group(&group_key)),
        };
        let result = add_choice_view(
            context,
            choice,
            value,
            &mut Views {
                preferred,
                order,
                other: &mut other_group,
            },
        );
        if let Some(Node::Group(_, other)) = other_views.get_mut(&group_key) {
            *other = other_group;
        }
        result?;
    }
    Ok(())
}

/// `min($array)`: the first of the smallest values.
fn min(values: &Keyed<Value>) -> Value {
    let mut result: Option<&Value> = None;
    for (_, value) in &values.0 {
        if result.is_none_or(|min| ops::compare(value, min) == Ordering::Less) {
            result = Some(value);
        }
    }
    result.cloned().unwrap_or(Value::Bool(false))
}

/// `uksort()` with a comparison that is not always a total order: a
/// stable insertion sort.
fn uksort(nodes: &mut Keyed<Node>, compare: impl Fn(&Key, &Key) -> Ordering) {
    let entries = std::mem::take(&mut nodes.0);
    let mut sorted: Vec<(Key, Node)> = Vec::with_capacity(entries.len());
    for entry in entries {
        let mut position = sorted.len();
        while position > 0 && compare(&sorted[position - 1].0, &entry.0) == Ordering::Greater {
            position -= 1;
        }
        sorted.insert(position, entry);
    }
    nodes.0 = sorted;
}

/// The `createView()` arguments, checked.
struct Arguments {
    is_preferred: Option<IsPreferred>,
    label: Option<LabelOption>,
    index: Option<Callable>,
    group_by: Option<Callable>,
    attr: Option<MapOption>,
    label_translation_parameters: MapOption,
    help: Option<MapOption>,
}

impl Arguments {
    /// The arguments' PHP type checks, and `$preferredChoices` as a test.
    fn parse(options: &ViewOptions) -> Result<Self, Error> {
        let preferred_callable = Callable::from_value(&options.preferred_choices);
        let is_preferred = match (&preferred_callable, &options.preferred_choices) {
            (Some(callable), _) => Some(IsPreferred::Callable(callable.clone())),
            (None, Value::Null) => None,
            (None, Value::Array(preferred)) if preferred.is_empty() => None,
            // make sure we have keys that reflect order
            (None, Value::Array(preferred)) => Some(IsPreferred::Array(PhpArray::list(
                preferred.values().cloned(),
            ))),
            (None, other) => {
                return Err(argument_error(
                    "createView",
                    2,
                    "preferredChoices",
                    "callable|array|null",
                    other,
                ));
            }
        };
        let label = match &options.label {
            Value::Null => None,
            Value::Bool(false) => Some(LabelOption::False),
            other => Some(LabelOption::Callable(
                Callable::from_value(other).ok_or_else(|| {
                    argument_error("createView", 3, "label", "callable|false|null", other)
                })?,
            )),
        };
        let index = optional_callable(&options.index, "createView", 4, "index")?;
        let group_by = optional_callable(&options.group_by, "createView", 5, "groupBy")?;
        let attr = map_argument(&options.attr, 6, "attr", true)?;
        let label_translation_parameters = map_argument(
            &options.label_translation_parameters,
            7,
            "labelTranslationParameters",
            false,
        )?
        .unwrap_or(MapOption::Array(PhpArray::new()));
        let help = map_argument(&options.help, 9, "help", true)?;

        Ok(Self {
            is_preferred,
            label,
            index,
            group_by,
            attr,
            label_translation_parameters,
            help,
        })
    }
}

impl ChoiceListFactoryInterface for DefaultChoiceListFactory {
    fn create_list_from_choices(
        &self,
        choices: &Value,
        value: &Value,
        filter: &Value,
    ) -> Result<ChoiceListRef, Error> {
        let value = optional_callable(value, "createListFromChoices", 2, "value")?;
        if let Some(filter) = optional_callable(filter, "createListFromChoices", 3, "filter")? {
            // filter the choice list lazily
            return self.create_list_from_loader(
                Arc::new(FilterChoiceLoaderDecorator::new(
                    Arc::new(CallbackChoiceLoader::new(returning(choices.clone()))),
                    filter,
                )),
                &value.map_or(Value::Null, |value| value.to_value()),
                &Value::Null,
            );
        }

        Ok(Arc::new(ArrayChoiceList::new(
            &iterable_to_array(choices)?,
            value,
        )?))
    }

    fn create_list_from_loader(
        &self,
        loader: ChoiceLoaderRef,
        value: &Value,
        filter: &Value,
    ) -> Result<ChoiceListRef, Error> {
        let value = optional_callable(value, "createListFromLoader", 2, "value")?;
        let filter = optional_callable(filter, "createListFromLoader", 3, "filter")?;
        let loader: ChoiceLoaderRef = match filter {
            Some(filter) => Arc::new(FilterChoiceLoaderDecorator::new(loader, filter)),
            None => loader,
        };

        Ok(Arc::new(LazyChoiceList::new(loader, value)))
    }

    fn create_view(
        &self,
        list: &ChoiceListRef,
        options: &ViewOptions,
    ) -> Result<ChoiceListViewRef, Error> {
        let mut preferred_views = Keyed::default();
        let mut other_views = Keyed::default();
        let choices = list.get_choices()?;
        let keys = list.get_original_keys()?;

        let Arguments {
            is_preferred,
            label,
            index,
            group_by,
            attr,
            label_translation_parameters,
            help,
        } = Arguments::parse(options)?;

        // The names are generated from an incrementing integer by default
        let mut context = Context {
            label: label.as_ref(),
            keys: &keys,
            counter: 0,
            index: index.as_ref(),
            attr: attr.as_ref(),
            label_translation_parameters: &label_translation_parameters,
            help: help.as_ref(),
            is_preferred,
            duplicate_preferred_choices: options.duplicate_preferred_choices,
        };

        // The order of the preferred views, by their keys.

        // If $groupBy is a callable returning a string
        // choices are added to the group with the name returned by the callable.
        // If $groupBy is a callable returning an array
        // choices are added to the groups with names returned by the callable
        // If the callable returns null, the choice is not added to any group
        let order = if let Some(group_by) = &group_by {
            let mut preferred_views_order = Keyed::default();
            for (value, choice) in choices.iter() {
                add_choice_views_grouped_by_callable(
                    &mut context,
                    group_by,
                    choice,
                    &PhpString::from(value.bytes().into_owned()),
                    &mut preferred_views,
                    &mut preferred_views_order,
                    &mut other_views,
                    &mut Keyed::default(),
                )?;
            }

            // Remove empty group views that may have been created by
            // addChoiceViewsGroupedByCallable()
            preferred_views
                .0
                .retain(|(_, view)| !matches!(view, Node::Group(_, choices) if choices.is_empty()));
            other_views
                .0
                .retain(|(_, view)| !matches!(view, Node::Group(_, choices) if choices.is_empty()));

            let mut normalized = Keyed::default();
            for (key, group_views_order) in preferred_views_order.0 {
                match group_views_order {
                    Order::Group(orders) if !orders.is_empty() => {
                        normalized.set(key, min(&orders));
                    }
                    Order::Group(_) => {}
                    Order::Value(value) if !value.is_truthy() => {}
                    Order::Value(value) => {
                        return Err(Error::php(Thrown::new(
                            "TypeError",
                            format!(
                                "min(): Argument #1 ($value) must be of type array, {} given",
                                value.debug_type()
                            ),
                            0,
                        )));
                    }
                }
            }
            normalized
        } else {
            // Otherwise use the original structure of the choices
            let mut preferred_views_order = Keyed::default();
            add_choice_views_from_structured_values(
                &mut context,
                &list.get_structured_values()?,
                &choices,
                &mut preferred_views,
                &mut preferred_views_order,
                &mut other_views,
            )?;
            preferred_views_order
        };

        uksort(&mut preferred_views, |a, b| {
            match (order.get(a), order.get(b)) {
                (Some(x), Some(y)) if !matches!(x, Value::Null) && !matches!(y, Value::Null) => {
                    ops::compare(x, y)
                }
                _ => Ordering::Equal,
            }
        });

        Ok(Arc::new(ChoiceListView::new(
            into_array(other_views),
            into_array(preferred_views),
        )))
    }
}
