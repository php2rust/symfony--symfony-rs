//! Port of Symfony\Component\Form\Extension\Core\EventListener\MergeCollectionListener.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/EventListener/MergeCollectionListener.php

use php2rs_compatibility_tools::value::{Key, Thrown, Value};
use symfony_event_dispatcher::{
    Callable as DispatcherCallable, EventDispatcherInterface, EventObject, EventSubscriber,
    Subscription, Throwable, UndefinedMethod,
};

use super::resize_form_listener::{entries, is_collection, isset, set, unset};
use crate::exception::Error;
use crate::form_event::FormEvent;
use crate::form_events;

/// `MergeCollectionListener::class`.
pub const CLASS: &str =
    "Symfony\\Component\\Form\\Extension\\Core\\EventListener\\MergeCollectionListener";

/// The expected type of the collection data.
const COLLECTION_TYPE: &str = "array or (\\Traversable and \\ArrayAccess)";

/// `MergeCollectionListener`: merges the submitted collection into the
/// original one, so that an object collection stays the same object.
#[derive(Debug, Default, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $allowAdd and $allowDelete"
)]
pub struct MergeCollectionListener {
    /// Whether values might be added to the collection.
    allow_add: bool,
    /// Whether values might be removed from the collection.
    allow_delete: bool,
}

/// `$data[] = $item`.
fn append(data: &mut Value, item: Value) -> Result<(), Error> {
    match data {
        Value::Array(array) => array.push(item).map(drop).map_err(|_| {
            Error::php(Thrown::new(
                "Error",
                "Cannot add element to the array as the next element is already occupied",
                0,
            ))
        }),
        Value::Object(object) => match object.offset_set(None, item) {
            Some(result) => result.map_err(Error::php),
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

impl MergeCollectionListener {
    /// `new MergeCollectionListener($allowAdd, $allowDelete)`.
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's constructor")]
    pub const fn new(allow_add: bool, allow_delete: bool) -> Self {
        Self {
            allow_add,
            allow_delete,
        }
    }

    /// `onSubmit($event)`.
    ///
    /// # Errors
    ///
    /// `UnexpectedTypeException` when the submitted or the original data
    /// is not an array or a `Traversable` + `ArrayAccess` object.
    pub fn on_submit(&self, event: &mut FormEvent) -> Result<(), Error> {
        let mut data_to_merge_into = event.get_form().get_norm_data()?;
        let data = match event.get_data() {
            Value::Null => Value::Array(php2rs_compatibility_tools::value::PhpArray::new()),
            data => data.clone(),
        };

        if !is_collection(&data) {
            return Err(Error::unexpected_type(&data, COLLECTION_TYPE));
        }

        if !matches!(data_to_merge_into, Value::Null) && !is_collection(&data_to_merge_into) {
            return Err(Error::unexpected_type(&data_to_merge_into, COLLECTION_TYPE));
        }

        // If we are not allowed to change anything, return immediately
        if data.identical(&data_to_merge_into) || (!self.allow_add && !self.allow_delete) {
            return event.set_data(data_to_merge_into);
        }

        if matches!(data_to_merge_into, Value::Null) {
            // No original data was set. Set it if allowed
            if self.allow_add {
                data_to_merge_into = data;
            }
        } else {
            // Calculate delta
            // `clone $data` is only iterated and unset below, so the
            // entries of an object stand for its clone: a deep copy would
            // copy the elements, which must stay the same objects.
            let mut items_to_add = match &data {
                Value::Object(_) => Value::Array(entries(&data)?.into_iter().collect()),
                _ => data.clone(),
            };
            let mut items_to_delete: Vec<Key> = Vec::new();
            let after = entries(&data)?;

            'before: for (before_key, before_item) in entries(&data_to_merge_into)? {
                for (after_key, after_item) in &after {
                    if after_item.identical(&before_item) {
                        // Item found, next original item
                        unset(&mut items_to_add, after_key)?;
                        continue 'before;
                    }
                }

                // Item not found, remember for deletion
                items_to_delete.push(before_key);
            }

            // Remove deleted items before adding to free keys that are to be
            // replaced
            if self.allow_delete {
                for key in &items_to_delete {
                    unset(&mut data_to_merge_into, key)?;
                }
            }

            // Add remaining items
            if self.allow_add {
                for (key, item) in entries(&items_to_add)? {
                    if isset(&data_to_merge_into, &key)? {
                        append(&mut data_to_merge_into, item)?;
                    } else {
                        set(&mut data_to_merge_into, key, item)?;
                    }
                }
            }
        }

        event.set_data(data_to_merge_into)
    }
}

impl DispatcherCallable for MergeCollectionListener {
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
        match method {
            "onSubmit" => self.on_submit(event).map_err(|e| Box::new(e) as Throwable),
            _ => Err(UndefinedMethod::error(self.class(), method)),
        }
    }
}

impl EventSubscriber for MergeCollectionListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(form_events::SUBMIT, Subscription::Method("onSubmit"))]
    }
}
