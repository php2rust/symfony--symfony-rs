//! Port of Symfony\Component\Form\ChoiceList\Factory\CachingFactoryDecorator.php.
//!
//! PHP keys the caches by `spl_object_id()`; here an object's id is its
//! address ([`object_id`]), which is also only unique while the object
//! lives.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form ChoiceList/Factory/CachingFactoryDecorator.php

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use sha2::{Digest, Sha256};

use crate::choice_list::factory::cache::{
    self, ChoiceAttr, ChoiceFieldName, ChoiceFilter, ChoiceHelp, ChoiceLabel, ChoiceLoader,
    ChoiceTranslationParameters, ChoiceValue, GroupBy, PreferredChoice,
};
use crate::choice_list::factory::choice_list_factory_interface::{
    ChoiceListFactoryInterface, ChoiceListFactoryRef, ViewOptions,
};
use crate::choice_list::loader::ChoiceLoaderRef;
use crate::choice_list::view::ChoiceListViewRef;
use crate::choice_list::{ChoiceListInterface, ChoiceListRef};
use crate::exception::Error;
use crate::php::iterable_to_array;
use crate::util::weak_map::WeakMap;

/// `spl_object_id()` of what `object` points to: its address.
pub fn object_id<T: ?Sized>(object: &T) -> i64 {
    i64::try_from(std::ptr::from_ref(object).cast::<()>().addr()).unwrap_or(i64::MAX)
}

/// `$value` with every object, also in nested arrays, replaced by its id
/// (`array_walk_recursive()`).
fn replace_objects(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Int(object_id::<dyn PhpObject>(object.as_ref())),
        Value::Array(array) => {
            let mut replaced = PhpArray::new();
            for (key, value) in array.iter() {
                replaced.insert(key.clone(), replace_objects(value));
            }
            Value::from(replaced)
        }
        value => value.clone(),
    }
}

/// `CachingFactoryDecorator`: caches the choice lists and views that the
/// decorated factory creates. Only options wrapped in a
/// [`cache`] option (`ChoiceList::value()` and the like) are cached.
pub struct CachingFactoryDecorator {
    decorated_factory: ChoiceListFactoryRef,
    lists: Mutex<HashMap<String, ChoiceListRef>>,
    views: WeakMap<dyn ChoiceListInterface, HashMap<String, ChoiceListViewRef>>,
}

impl std::fmt::Debug for CachingFactoryDecorator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachingFactoryDecorator")
            .finish_non_exhaustive()
    }
}

/// An option: the cache option's value, or whether a plain value stops
/// caching.
fn unwrap_option(value: &Value, cached: Option<Value>, stops: bool, cache: &mut bool) -> Value {
    cached.unwrap_or_else(|| {
        if stops {
            *cache = false;
        }
        value.clone()
    })
}

impl CachingFactoryDecorator {
    /// `CachingFactoryDecorator::generateHash($value, $namespace)`: the
    /// SHA-256 hash of `$value` serialized, with objects replaced by their
    /// ids.
    pub fn generate_hash(value: &Value, namespace: &str) -> String {
        let mut data = format!("{namespace}:").into_bytes();
        data.extend_from_slice(serialize(&replace_objects(value)).as_bytes());
        let mut hash = String::with_capacity(64);
        for byte in Sha256::digest(&data) {
            let _ = write!(hash, "{byte:02x}");
        }
        hash
    }

    /// `new CachingFactoryDecorator($decoratedFactory)`.
    pub fn new(decorated_factory: ChoiceListFactoryRef) -> Self {
        Self {
            decorated_factory,
            lists: Mutex::default(),
            views: WeakMap::default(),
        }
    }

    /// `getDecoratedFactory()`.
    pub fn get_decorated_factory(&self) -> &ChoiceListFactoryRef {
        &self.decorated_factory
    }

    /// `reset()`: empties the caches and the static options.
    pub fn reset(&self) {
        self.lists
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.views.clear();
        cache::reset();
    }

    /// The list cached under `hash`, or the one `create` makes.
    fn cached_list(
        &self,
        hash: String,
        create: impl FnOnce() -> Result<ChoiceListRef, Error>,
    ) -> Result<ChoiceListRef, Error> {
        if let Some(list) = self
            .lists
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&hash)
        {
            return Ok(Arc::clone(list));
        }
        let list = create()?;
        Ok(Arc::clone(
            self.lists
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(hash)
                .or_insert(list),
        ))
    }
}

impl ChoiceListFactoryInterface for CachingFactoryDecorator {
    fn create_list_from_choices(
        &self,
        choices: &Value,
        value: &Value,
        filter: &Value,
    ) -> Result<ChoiceListRef, Error> {
        let choices = Value::from(iterable_to_array(choices)?);

        let mut cache = true;
        // Only cache per value and filter when needed. The value is not
        // validated on purpose: the decorated factory may decide which
        // values to accept and which not.
        let value = unwrap_option(
            value,
            ChoiceValue::option_of(value),
            value.is_truthy(),
            &mut cache,
        );
        let filter = unwrap_option(
            filter,
            ChoiceFilter::option_of(filter),
            filter.is_truthy(),
            &mut cache,
        );

        if !cache {
            return self
                .decorated_factory
                .create_list_from_choices(&choices, &value, &filter);
        }

        let hash = Self::generate_hash(
            &Value::from(PhpArray::list([
                choices.clone(),
                value.clone(),
                filter.clone(),
            ])),
            "fromChoices",
        );
        self.cached_list(hash, || {
            self.decorated_factory
                .create_list_from_choices(&choices, &value, &filter)
        })
    }

    fn create_list_from_loader(
        &self,
        loader: ChoiceLoaderRef,
        value: &Value,
        filter: &Value,
    ) -> Result<ChoiceListRef, Error> {
        let mut cache = true;

        let loader = if let Some(loader) = loader.as_any().downcast_ref::<ChoiceLoader>() {
            Arc::clone(loader.get_option())
        } else {
            cache = false;
            loader
        };
        let value = unwrap_option(
            value,
            ChoiceValue::option_of(value),
            value.is_truthy(),
            &mut cache,
        );
        let filter = unwrap_option(
            filter,
            ChoiceFilter::option_of(filter),
            filter.is_truthy(),
            &mut cache,
        );

        if !cache {
            return self
                .decorated_factory
                .create_list_from_loader(loader, &value, &filter);
        }

        let hash = Self::generate_hash(
            &Value::from(PhpArray::list([
                Value::Int(object_id::<
                    dyn crate::choice_list::loader::ChoiceLoaderInterface,
                >(loader.as_ref())),
                value.clone(),
                filter.clone(),
            ])),
            "fromLoader",
        );
        self.cached_list(hash, || {
            self.decorated_factory
                .create_list_from_loader(loader, &value, &filter)
        })
    }

    fn create_view(
        &self,
        list: &ChoiceListRef,
        options: &ViewOptions,
    ) -> Result<ChoiceListViewRef, Error> {
        let mut cache = true;

        let preferred = &options.preferred_choices;
        let label = &options.label;
        let index = &options.index;
        let group_by = &options.group_by;
        let attr = &options.attr;
        let parameters = &options.label_translation_parameters;
        let help = &options.help;
        let options = ViewOptions {
            preferred_choices: unwrap_option(
                preferred,
                PreferredChoice::option_of(preferred),
                preferred.is_truthy(),
                &mut cache,
            ),
            label: unwrap_option(
                label,
                ChoiceLabel::option_of(label),
                !matches!(label, Value::Null),
                &mut cache,
            ),
            index: unwrap_option(
                index,
                ChoiceFieldName::option_of(index),
                index.is_truthy(),
                &mut cache,
            ),
            group_by: unwrap_option(
                group_by,
                GroupBy::option_of(group_by),
                group_by.is_truthy(),
                &mut cache,
            ),
            attr: unwrap_option(
                attr,
                ChoiceAttr::option_of(attr),
                attr.is_truthy(),
                &mut cache,
            ),
            label_translation_parameters: unwrap_option(
                parameters,
                ChoiceTranslationParameters::option_of(parameters),
                !parameters.identical(&Value::from(PhpArray::new())),
                &mut cache,
            ),
            duplicate_preferred_choices: options.duplicate_preferred_choices,
            help: unwrap_option(
                help,
                ChoiceHelp::option_of(help),
                help.is_truthy(),
                &mut cache,
            ),
        };

        if !cache {
            return self.decorated_factory.create_view(list, &options);
        }

        let hash = Self::generate_hash(
            &Value::from(PhpArray::list([
                options.preferred_choices.clone(),
                options.label.clone(),
                options.index.clone(),
                options.group_by.clone(),
                options.attr.clone(),
                options.label_translation_parameters.clone(),
                Value::Bool(options.duplicate_preferred_choices),
                options.help.clone(),
            ])),
            "",
        );

        if !self.views.contains(list) {
            self.views.insert(list, HashMap::new());
        }
        let cached = self.views.read(list, |views| views.get(&hash).cloned());
        if let Some(view) = cached.flatten() {
            return Ok(view);
        }
        let view = self.decorated_factory.create_view(list, &options)?;
        self.views.change(list, |views| {
            views.insert(hash, Arc::clone(&view));
        });
        Ok(view)
    }
}

#[cfg(test)]
mod tests {
    use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

    use super::CachingFactoryDecorator;

    /// Hashes recorded with php:8.4.27-cli:
    /// `hash('sha256', $namespace.':'.serialize($value))`.
    #[test]
    fn generate_hash_matches_php() {
        let mut choices = PhpArray::new();
        choices.insert(Key::from_bytes(b"A"), Value::from("a"));
        assert_eq!(
            CachingFactoryDecorator::generate_hash(
                &Value::from(PhpArray::list([
                    Value::from(choices),
                    Value::Null,
                    Value::Null
                ])),
                "fromChoices",
            ),
            "20d3c6f04cef071593c8305e1bf3ae496b891d3ca8fca4a0b7388842196d00f1"
        );

        let mut nested = PhpArray::list([Value::Int(1)]);
        nested.insert(
            Key::from_bytes(b"x"),
            Value::from(PhpArray::list([Value::Bool(true), Value::Float(1.5)])),
        );
        assert_eq!(
            CachingFactoryDecorator::generate_hash(
                &Value::from(PhpArray::list([
                    Value::from(nested),
                    Value::Null,
                    Value::Bool(false),
                    Value::from(PhpArray::new()),
                    Value::Bool(false),
                    Value::Null,
                    Value::from(PhpArray::new()),
                    Value::Bool(true),
                ])),
                "",
            ),
            "837562d3f9b7cc392869ba9f195ef933c83f0f98d7d0a3094061e6ecf3edd8a4"
        );
    }
}
