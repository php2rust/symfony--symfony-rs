//! Port of Symfony\Component\Form\Extension\Core\EventListener\ResizeFormListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/EventListener/ResizeFormListener.php

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use symfony_event_dispatcher::{
    Callable as DispatcherCallable, EventDispatcherInterface, EventObject, EventSubscriber,
    Subscription, Throwable, UndefinedMethod,
};
use symfony_property_access::{
    PropertyAccess, PropertyAccessorInterface, PropertyPath, PropertyPathInterface,
};

use crate::callable::Callable;
use crate::entry_type_provider_interface::EntryTypeProviderRef;
use crate::exception::{Class, Error};
use crate::form::Form;
use crate::form_config_builder::FormConfigBuilder;
use crate::form_event::FormEvent;
use crate::form_interface::{Child, FormInterface, FormRef};
use crate::util::weak_map::WeakMap;
use crate::{form_events, php};

/// `ResizeFormListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Form\\Extension\\Core\\EventListener\\ResizeFormListener";

/// The expected type of the collection data.
const COLLECTION_TYPE: &str = "array or (\\Traversable and \\ArrayAccess)";

/// `$deleteEmpty`: `bool` or a callable that tells if an entry's data is
/// empty.
#[derive(Debug, Clone)]
pub enum DeleteEmpty {
    /// `true` or `false`.
    Bool(bool),
    /// A callable that takes the entry's data.
    Callback(Callable),
}

impl DeleteEmpty {
    /// The `delete_empty` option: a callable, or else its truth value.
    pub fn from_value(value: &Value) -> Self {
        Callable::from_value(value).map_or_else(|| Self::Bool(value.is_truthy()), Self::Callback)
    }

    /// `(bool) $this->deleteEmpty`.
    const fn is_set(&self) -> bool {
        match self {
            Self::Bool(delete_empty) => *delete_empty,
            Self::Callback(_) => true,
        }
    }
}

impl From<bool> for DeleteEmpty {
    fn from(delete_empty: bool) -> Self {
        Self::Bool(delete_empty)
    }
}

/// `InvalidOptionsException::class`.
pub(crate) const INVALID_OPTIONS_EXCEPTION: &str =
    "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException";

/// `$type`: a type, or one type per entry name when the provider picks the
/// name to use for an entry's data.
enum EntryType {
    One(String),
    ByName(PhpArray, EntryTypeProviderRef),
}

/// The shape of the data an entry type provider is asked with.
#[derive(Debug, Clone, Copy)]
enum Shape {
    /// `forModelData()`.
    Model,
    /// `forSubmittedData()`.
    Submitted,
}

/// `$entryName`: names the form of each entry from the entry itself
/// instead of its key.
#[derive(Debug, Clone)]
pub enum EntryName {
    /// A property path read from the entry.
    Path(PropertyPath),
    /// A callable taking the entry and its key.
    Callback(Callable),
}

impl EntryName {
    /// The `entry_name` option: `string|PropertyPathInterface|callable|null`.
    ///
    /// # Errors
    ///
    /// `InvalidPropertyPathException` for a string that is no property
    /// path.
    pub fn from_value(value: &Value) -> Result<Option<Self>, Error> {
        if let Value::String(path) = value {
            return PropertyPath::new(&path.to_string_lossy())
                .map(|path| Some(Self::Path(path)))
                .map_err(|e| Error::php(e.to_thrown()));
        }
        if let Some(path) = value
            .as_object()
            .and_then(|object| object.downcast_ref::<PropertyPath>())
        {
            return Ok(Some(Self::Path(path.clone())));
        }
        Ok(Callable::from_value(value).map(Self::Callback))
    }

    /// `nameOf($entry, $key)`.
    fn name_of(&self, entry: &Value, key: &Key) -> Result<Key, Error> {
        let name = match self {
            Self::Path(path) => PropertyAccess::create_property_accessor()
                .get_value(entry, symfony_property_access::PathArg::Path(path))
                .map_err(|e| Error::php(e.to_thrown()))?,
            Self::Callback(callback) => callback.call(&[entry.clone(), key.to_value()])?,
        };
        let stringable = match &name {
            Value::Object(_) => name.to_php_string_or_stringable(),
            _ => None,
        };
        match (&name, stringable) {
            (_, Some(name)) => Ok(Key::from_bytes(name.as_bytes())),
            (Value::Int(name), _) => Ok(Key::Int(*name)),
            (Value::String(name), _) => Ok(Key::from_bytes(name.as_bytes())),
            _ => Err(Error::new(
                Class::Runtime,
                format!(
                    "The \"entry_name\" option must return an int or a string for each entry, but it returned \"{}\" for the entry at key \"{}\".",
                    name.debug_type(),
                    name_of(key)
                ),
            )),
        }
    }
}

/// `ResizeFormListener`: resizes a collection form element based on the
/// data sent from the client.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the properties of the PHP class"
)]
pub struct ResizeFormListener {
    entry_type: EntryType,
    options: PhpArray,
    allow_add: bool,
    allow_delete: bool,
    delete_empty: DeleteEmpty,
    prototype_options: PhpArray,
    keep_as_list: bool,
    entry_name: Option<EntryName>,
    /// `$preSetDataChildrenStack`.
    pre_set_data_children_stack: Mutex<Vec<Vec<(String, FormRef)>>>,
    /// `$initialKeys`: the keys of a form's data before it is submitted,
    /// and whether their entries are not `null`.
    initial_keys: WeakMap<dyn FormInterface, HashMap<Key, bool>>,
}

impl std::fmt::Debug for ResizeFormListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResizeFormListener")
            .field("allow_add", &self.allow_add)
            .field("allow_delete", &self.allow_delete)
            .field("keep_as_list", &self.keep_as_list)
            .finish_non_exhaustive()
    }
}

/// The form child name of a data key.
fn name_of(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

/// `\is_array($data) || ($data instanceof \Traversable && $data instanceof \ArrayAccess)`.
pub(super) fn is_collection(data: &Value) -> bool {
    match data {
        Value::Array(_) => true,
        Value::Object(object) => {
            object.instance_of("Traversable") && object.instance_of("ArrayAccess")
        }
        _ => false,
    }
}

/// `foreach ($data as $key => $value)`.
pub(super) fn entries(data: &Value) -> Result<Vec<(Key, Value)>, Error> {
    match data {
        Value::Array(array) => Ok(array
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()),
        Value::Object(object) => match object.traverse() {
            Some(pairs) => pairs
                .map_err(Error::php)?
                .into_iter()
                .map(|(key, value)| Ok((php::array_key(&key)?, value)))
                .collect(),
            None => Ok(Vec::new()),
        },
        _ => Ok(Vec::new()),
    }
}

/// `isset($data[$key])`.
pub(super) fn isset(data: &Value, key: &Key) -> Result<bool, Error> {
    match data {
        Value::Object(object) => match object.offset_exists(&key.to_value()) {
            Some(exists) => exists.map_err(Error::php),
            None => Ok(false),
        },
        _ => Ok(php::isset_offset(data, key).is_some()),
    }
}

/// `unset($data[$key])`.
pub(super) fn unset(data: &mut Value, key: &Key) -> Result<(), Error> {
    match data {
        Value::Array(array) => {
            array.remove(key);
            Ok(())
        }
        Value::Object(object) => match object.offset_unset(&key.to_value()) {
            Some(result) => result.map_err(Error::php),
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

/// `$data[$key] = $value`.
pub(super) fn set(data: &mut Value, key: Key, value: Value) -> Result<(), Error> {
    match data {
        Value::Array(array) => {
            array.insert(key, value);
            Ok(())
        }
        Value::Object(object) => match object.offset_set(Some(&key.to_value()), value) {
            Some(result) => result.map_err(Error::php),
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

/// `new PropertyPath('['.$name.']')`.
fn index_path(name: &str) -> Result<PropertyPath, Error> {
    PropertyPath::new(&format!("[{name}]")).map_err(|e| Error::php(e.to_thrown()))
}

impl ResizeFormListener {
    /// `new ResizeFormListener($type, $options, $allowAdd, $allowDelete,
    /// $deleteEmpty, $prototypeOptions, $keepAsList)`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of the PHP constructor"
    )]
    pub fn new(
        type_: &str,
        options: PhpArray,
        allow_add: bool,
        allow_delete: bool,
        delete_empty: DeleteEmpty,
        prototype_options: Option<PhpArray>,
        keep_as_list: bool,
    ) -> Self {
        Self {
            entry_type: EntryType::One(type_.to_owned()),
            prototype_options: prototype_options.unwrap_or_else(|| options.clone()),
            options,
            allow_add,
            allow_delete,
            delete_empty,
            keep_as_list,
            entry_name: None,
            pre_set_data_children_stack: Mutex::default(),
            initial_keys: WeakMap::default(),
        }
    }

    /// `new ResizeFormListener($types, ..., $entryTypeProvider)`: one type
    /// per entry name, which the provider picks for the data of an entry.
    /// `$options` and `$prototypeOptions` are given per entry name too.
    #[must_use]
    pub fn with_entry_types(mut self, types: PhpArray, provider: EntryTypeProviderRef) -> Self {
        self.entry_type = EntryType::ByName(types, provider);
        self
    }

    /// `new ResizeFormListener(..., $entryName)`: names the form of each
    /// entry from the entry itself instead of its key.
    #[must_use]
    pub fn with_entry_name(mut self, entry_name: Option<EntryName>) -> Self {
        self.entry_name = entry_name;
        self
    }

    fn stack(&self) -> std::sync::MutexGuard<'_, Vec<Vec<(String, FormRef)>>> {
        self.pre_set_data_children_stack
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `preSetData($event)`.
    pub fn pre_set_data(&self, event: &FormEvent) {
        let children = event.get_form().all();
        self.stack().push(children);
    }

    /// `postSetData($event)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedTypeException` when the data is not a collection;
    /// `RuntimeException` when `entry_name` gives a name twice; what
    /// changing the form throws.
    pub fn post_set_data(&self, event: &FormEvent) -> Result<(), Error> {
        let form = Arc::clone(event.get_form());
        let data = or_empty_array(form.get_view_data()?);
        let children_to_remove = self.stack().pop();

        if !is_collection(&data) {
            return Err(Error::unexpected_type(&data, COLLECTION_TYPE));
        }

        match children_to_remove {
            // First remove all rows
            None => {
                for (name, _child) in form.all() {
                    form.remove(&name)?;
                }
            }
            // First remove all rows that existed before PRE_SET_DATA
            // listeners were called
            Some(children) => {
                for (name, child) in children {
                    if form.has(&name) && Arc::ptr_eq(&form.get(&name)?, &child) {
                        form.remove(&name)?;
                    }
                }
            }
        }

        // Then add all rows again in the correct order
        let mut keys = HashMap::new();
        let mut names: HashMap<Key, String> = HashMap::new();
        for (key, value) in entries(&data)? {
            keys.insert(key.clone(), isset(&data, &key)?);
            let key_name = name_of(&key);
            let mut name = key_name.clone();

            if let Some(entry_name) = &self.entry_name {
                let entry = entry_name.name_of(&value, &key)?;
                name = name_of(&entry);

                if let Some(other) = names.get(&entry) {
                    return Err(Error::new(
                        Class::Runtime,
                        format!(
                            "The \"entry_name\" option must return a distinct name for each entry, but it returned \"{name}\" for the entries at keys \"{other}\" and \"{key_name}\"."
                        ),
                    ));
                }

                names.insert(entry, key_name.clone());
            }

            if form.has(&name) {
                continue;
            }

            form.add(
                Child::Name(name),
                Some(&self.type_of(&value, Shape::Model)?),
                &self.with_property_path(
                    &self.options_of(&self.options, &value, Shape::Model)?,
                    &key_name,
                ),
            )?;
        }

        self.initial_keys.insert(&form, keys);
        Ok(())
    }

    /// `preSubmit($event)`.
    ///
    /// # Errors
    ///
    /// What changing the form throws.
    pub fn pre_submit(&self, event: &FormEvent) -> Result<(), Error> {
        let form = Arc::clone(event.get_form());
        if self.initial_keys.read(&form, |_| ()).is_none() {
            let view_data = or_empty_array(form.get_view_data()?);
            let mut keys = HashMap::new();
            for (key, _value) in entries(&view_data)? {
                let is_set = isset(&view_data, &key)?;
                keys.insert(key, is_set);
            }
            self.initial_keys.insert(&form, keys);
        }

        let data = match event.get_data() {
            Value::Array(data) => data.clone(),
            _ => PhpArray::new(),
        };

        // Remove all rows missing from the submitted data
        if self.allow_delete {
            for (name, _child) in form.all() {
                if !data.contains_key(&Key::from(name.as_str())) {
                    form.remove(&name)?;
                }
            }
        }

        // Add all additional rows
        if self.allow_add {
            let mut used_keys: Option<HashSet<Key>> = None;
            for (name_key, value) in data.iter() {
                let name = name_of(name_key);
                if form.has(&name)
                    || name.is_empty()
                    || !FormConfigBuilder::is_valid_name(Some(&name))
                {
                    continue;
                }

                let key = if self.entry_name.is_none() {
                    name.clone()
                } else {
                    // the name comes from the client, the entry is appended after the existing ones
                    let used_keys = match &mut used_keys {
                        Some(used_keys) => used_keys,
                        None => used_keys.insert(self.used_keys(&form)?),
                    };
                    let mut key = i64::try_from(used_keys.len()).unwrap_or(i64::MAX);
                    while !used_keys.insert(Key::Int(key)) {
                        key += 1;
                    }
                    key.to_string()
                };

                form.add(
                    Child::Name(name),
                    Some(&self.type_of(value, Shape::Submitted)?),
                    &self.with_property_path(
                        &self.options_of(&self.prototype_options, value, Shape::Submitted)?,
                        &key,
                    ),
                )?;
            }
        }
        Ok(())
    }

    /// `onSubmit($event)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedTypeException` when the data is not a collection; what
    /// reading or changing the form throws.
    pub fn on_submit(&self, event: &mut FormEvent) -> Result<(), Error> {
        let form = Arc::clone(event.get_form());
        let mut data = event.get_data().clone();

        // the entry forms are named after the keys of the view data, so entries are removed from the view data
        let view_transformers = form.get_config().get_view_transformers();
        for transformer in &view_transformers {
            data = transformer.transform(&data)?;
        }

        let mut data = or_empty_array(data);

        // At this point, $data is an array or an array-like object that already contains the
        // new entries, which were added by the data mapper. The data mapper ignores existing
        // entries, so we need to manually unset removed entries in the collection.

        if !is_collection(&data) {
            return Err(Error::unexpected_type(&data, COLLECTION_TYPE));
        }

        if self.delete_empty.is_set() {
            for (name, child) in form.all() {
                if !child.is_submitted() || !child.is_valid()? || !child.is_synchronized() {
                    continue;
                }

                let key = self.key_of(&child)?;
                let was_set = self
                    .initial_keys
                    .read(&form, |keys| keys.get(&key).copied())
                    .flatten();
                let is_new = was_set != Some(true);
                let is_empty = match &self.delete_empty {
                    DeleteEmpty::Callback(callback) => {
                        callback.call(&[child.get_data()?])?.is_truthy()
                    }
                    DeleteEmpty::Bool(_) => child.is_empty()?,
                };

                if is_empty && (is_new || self.allow_delete) {
                    unset(&mut data, &key)?;
                    form.remove(&name)?;
                }
            }
        }

        // The data mapper only adds, but does not remove items, so do this
        // here
        if self.allow_delete {
            let mut kept_keys = HashSet::new();
            for (_name, child) in form.all() {
                kept_keys.insert(self.key_of(&child)?);
            }

            let to_delete: Vec<Key> = entries(&data)?
                .into_iter()
                .map(|(key, _child)| key)
                .filter(|key| !kept_keys.contains(key))
                .collect();

            for key in &to_delete {
                unset(&mut data, key)?;
            }
        }

        if self.keep_as_list {
            self.reindex(&form, &mut data)?;
        }

        for transformer in view_transformers.iter().rev() {
            data = transformer.reverse_transform(&data)?;
        }

        event.set_data(data)
    }

    /// The `$keepAsList` part of `onSubmit()`: numbers the entries from 0
    /// without gaps.
    fn reindex(&self, form: &FormRef, data: &mut Value) -> Result<(), Error> {
        let data_keys: Vec<Key> = entries(data)?.into_iter().map(|(key, _)| key).collect();
        for key in &data_keys {
            unset(data, key)?;
        }
        let mut form_reindex: Vec<(i64, FormRef)> = Vec::new();
        for (index, (_name, child)) in (0_i64..).zip(form.all()) {
            // only the entries from the first misplaced entry are renumbered, the previous entries are left untouched
            let misplaced =
                !form_reindex.is_empty() || name_of(&self.key_of(&child)?) != index.to_string();
            set(data, Key::Int(index), child.get_data()?)?;
            if misplaced {
                form_reindex.push((index, child));
            }
        }
        for (_, child) in &form_reindex {
            form.remove(&child.get_name())?;
        }
        for (index, child) in form_reindex {
            let index = index.to_string();
            let name = if self.entry_name.is_none() {
                index.clone()
            } else {
                child.get_name()
            };
            // the entry is renamed rather than replaced by a new form, which would be neither submitted nor validated
            let renamed = match Form::of(form) {
                Some(form) => form.add_renamed(&child, &name, index_path(&index)?)?,
                None => false,
            };
            if renamed {
                continue;
            }

            let child_data = child.get_data()?;
            let mut options = self.with_property_path(
                &self.options_of(&self.options, &child_data, Shape::Model)?,
                &index,
            );
            let type_ = self.type_of(&child_data, Shape::Model)?;
            options.insert(Key::from("data"), child_data);
            form.add(Child::Name(name), Some(&type_), &options)?;
        }
        Ok(())
    }

    /// `forModelData($this->type, $data)` and `forSubmittedData($this->type,
    /// $data)`: the form type of an entry.
    fn type_of(&self, data: &Value, shape: Shape) -> Result<String, Error> {
        match &self.entry_type {
            EntryType::One(type_) => Ok(type_.clone()),
            EntryType::ByName(types, provider) => {
                let name = entry_name(types, provider, data, shape)?;
                Ok(match types.get(&name) {
                    Some(entry) => php::string_cast(entry)?.to_string_lossy().into_owned(),
                    None => String::new(),
                })
            }
        }
    }

    /// `forModelData($options, $data)` and `forSubmittedData($options,
    /// $data)`: the options of an entry.
    fn options_of(
        &self,
        options: &PhpArray,
        data: &Value,
        shape: Shape,
    ) -> Result<PhpArray, Error> {
        match &self.entry_type {
            EntryType::One(_) => Ok(options.clone()),
            EntryType::ByName(types, provider) => {
                let name = entry_name(types, provider, data, shape)?;
                Ok(match options.get(&name) {
                    Some(Value::Array(options)) => options.clone(),
                    _ => PhpArray::new(),
                })
            }
        }
    }

    /// `withPropertyPath($options, $key)`.
    fn with_property_path(&self, options: &PhpArray, key: &str) -> PhpArray {
        let mut property_path = PhpArray::new();
        property_path.insert(Key::from("property_path"), Value::from(format!("[{key}]")));

        // an entry form named after its entry finds the entry through this path only
        if self.entry_name.is_none() {
            php::array_replace(&property_path, &[options])
        } else {
            php::array_replace(options, &[&property_path])
        }
    }

    /// `keyOf($child)`: the key of the entry that a child form is mapped
    /// to.
    fn key_of(&self, child: &FormRef) -> Result<Key, Error> {
        if self.entry_name.is_some()
            && let Some(path) = child.get_property_path()
            && let Some(last) = path.get_length().checked_sub(1)
        {
            return path
                .get_element(i64::try_from(last).unwrap_or(i64::MAX))
                .map(|element| Key::from(&*element))
                .map_err(|e| Error::php(e.to_thrown()));
        }
        Ok(Key::from(child.get_name().as_str()))
    }

    /// `usedKeys($form)`.
    fn used_keys(&self, form: &FormRef) -> Result<HashSet<Key>, Error> {
        let mut keys: HashSet<Key> = self
            .initial_keys
            .read(form, |keys| keys.keys().cloned().collect())
            .unwrap_or_default();

        for (_name, child) in form.all() {
            keys.insert(self.key_of(&child)?);
        }

        Ok(keys)
    }
}

/// `$data ?? []`.
fn or_empty_array(data: Value) -> Value {
    match data {
        Value::Null => Value::Array(PhpArray::new()),
        data => data,
    }
}

/// The name the provider gives an entry: a key of `$types` (the check of
/// `entryOf()`).
fn entry_name(
    types: &PhpArray,
    provider: &EntryTypeProviderRef,
    data: &Value,
    shape: Shape,
) -> Result<Key, Error> {
    let name = match shape {
        Shape::Model => provider.for_model_data(data)?,
        Shape::Submitted => provider.for_submitted_data(data)?,
    };
    if !types.contains_key(&name) {
        let allowed: Vec<Key> = types.keys().cloned().collect();
        return Err(Error::php(Thrown::new(
            INVALID_OPTIONS_EXCEPTION,
            format!(
                "The \"{}\" instance given as \"entry_type_provider\" must return a key of the \"entry_types\" option, but it returned \"{}\". Allowed keys are \"{}\".",
                provider.class(),
                name_of(&name),
                php::implode_keys(&allowed)
            ),
            0,
        )));
    }
    Ok(name)
}

impl DispatcherCallable for ResizeFormListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> Result<(), Throwable> {
        let Some(event) = event.downcast_mut::<FormEvent>() else {
            return Ok(());
        };
        let result = match method {
            "preSetData" => {
                self.pre_set_data(event);
                Ok(())
            }
            "postSetData" => self.post_set_data(event),
            "preSubmit" => self.pre_submit(event),
            "onSubmit" => self.on_submit(event),
            _ => return Err(UndefinedMethod::error(self.class(), method)),
        };
        result.map_err(|e| Box::new(e) as Throwable)
    }
}

impl EventSubscriber for ResizeFormListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![
            (
                form_events::PRE_SET_DATA,
                Subscription::Method("preSetData"),
            ),
            // as early as possible
            (
                form_events::POST_SET_DATA,
                Subscription::Prioritized("postSetData", 255),
            ),
            (form_events::PRE_SUBMIT, Subscription::Method("preSubmit")),
            // (MergeCollectionListener, MergeDoctrineCollectionListener)
            (
                form_events::SUBMIT,
                Subscription::Prioritized("onSubmit", 50),
            ),
        ]
    }
}
