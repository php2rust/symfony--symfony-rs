//! Port of Symfony\Component\Form\Extension\Core\EventListener\ResizeFormListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/EventListener/ResizeFormListener.php

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_event_dispatcher::{
    Callable as DispatcherCallable, EventDispatcherInterface, EventObject, EventSubscriber,
    Subscription, Throwable, UndefinedMethod,
};
use symfony_property_access::PropertyPath;

use crate::callable::Callable;
use crate::exception::Error;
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

/// `ResizeFormListener`: resizes a collection form element based on the
/// data sent from the client.
#[expect(
    clippy::struct_excessive_bools,
    reason = "the properties of the PHP class"
)]
pub struct ResizeFormListener {
    type_: String,
    options: PhpArray,
    allow_add: bool,
    allow_delete: bool,
    delete_empty: DeleteEmpty,
    prototype_options: PhpArray,
    keep_as_list: bool,
    /// `$preSetDataChildrenStack`.
    pre_set_data_children_stack: Mutex<Vec<Vec<(String, FormRef)>>>,
    /// `$initialKeys`: the keys of a form's data before it is submitted
    /// that are not `null`.
    initial_keys: WeakMap<dyn FormInterface, HashSet<Key>>,
}

impl std::fmt::Debug for ResizeFormListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResizeFormListener")
            .field("type", &self.type_)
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

/// `array_replace(['property_path' => '['.$name.']'], $options)`.
fn entry_options(name: &str, options: &PhpArray) -> PhpArray {
    let mut entry = PhpArray::new();
    entry.insert(Key::from("property_path"), Value::from(format!("[{name}]")));
    php::array_replace(&entry, &[options])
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
            type_: type_.to_owned(),
            prototype_options: prototype_options.unwrap_or_else(|| options.clone()),
            options,
            allow_add,
            allow_delete,
            delete_empty,
            keep_as_list,
            pre_set_data_children_stack: Mutex::default(),
            initial_keys: WeakMap::default(),
        }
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
    /// `UnexpectedTypeException` when the data is not a collection; what
    /// changing the form throws.
    pub fn post_set_data(&self, event: &FormEvent) -> Result<(), Error> {
        let form = Arc::clone(event.get_form());
        let data = match event.get_data() {
            Value::Null => Value::Array(PhpArray::new()),
            data => data.clone(),
        };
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
        for (key, _value) in entries(&data)? {
            let name = name_of(&key);
            if form.has(&name) {
                continue;
            }

            form.add(
                Child::Name(name.clone()),
                Some(&self.type_),
                &entry_options(&name, &self.options),
            )?;
        }
        Ok(())
    }

    /// `preSubmit($event)`.
    ///
    /// # Errors
    ///
    /// What changing the form throws.
    pub fn pre_submit(&self, event: &FormEvent) -> Result<(), Error> {
        let form = Arc::clone(event.get_form());
        if self.delete_empty.is_set() {
            let previous_data = form.get_data()?;
            let mut keys = HashSet::new();
            for (key, _value) in entries(&previous_data)? {
                if isset(&previous_data, &key)? {
                    keys.insert(key);
                }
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
            for key in data.keys() {
                let name = name_of(key);
                if !form.has(&name)
                    && !name.is_empty()
                    && FormConfigBuilder::is_valid_name(Some(&name))
                {
                    form.add(
                        Child::Name(name.clone()),
                        Some(&self.type_),
                        &entry_options(&name, &self.prototype_options),
                    )?;
                }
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
        let mut data = match event.get_data() {
            Value::Null => Value::Array(PhpArray::new()),
            data => data.clone(),
        };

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

                let key = Key::from(name.as_str());
                let was_set = self.initial_keys.read(&form, |keys| keys.contains(&key));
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
            let to_delete: Vec<Key> = entries(&data)?
                .into_iter()
                .map(|(key, _child)| key)
                .filter(|key| !form.has(&name_of(key)))
                .collect();

            for key in &to_delete {
                unset(&mut data, key)?;
            }
        }

        if self.keep_as_list {
            let data_keys: Vec<Key> = entries(&data)?.into_iter().map(|(key, _)| key).collect();
            for key in &data_keys {
                unset(&mut data, key)?;
            }
            let mut form_reindex: Vec<(i64, FormRef)> = Vec::new();
            for (index, (_name, child)) in (0_i64..).zip(form.all()) {
                set(&mut data, Key::Int(index), child.get_data()?)?;
                // only the entries from the first misplaced entry are renumbered, the previous entries are left untouched
                if !form_reindex.is_empty() || child.get_name() != index.to_string() {
                    form_reindex.push((index, child));
                }
            }
            for (_, child) in &form_reindex {
                form.remove(&child.get_name())?;
            }
            for (index, child) in form_reindex {
                let name = index.to_string();
                // the entry is renamed rather than replaced by a new form, which would be neither submitted nor validated
                let renamed = match Form::of(&form) {
                    Some(form) => form.add_renamed(&child, &name, index_path(&name)?)?,
                    None => false,
                };
                if renamed {
                    continue;
                }

                let mut options = entry_options(&name, &self.options);
                options.insert(Key::from("data"), child.get_data()?);
                form.add(Child::Name(name), Some(&self.type_), &options)?;
            }
        }

        event.set_data(data)
    }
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
