//! Port of EventListener/BlindIndexListener.php: fills the properties that
//! hold a blind index.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-orm-key-management EventListener/BlindIndexListener.php

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpString, Thrown, Value};
use php2rust_doctrine_event_manager::{EventArgs, EventListener, ListenerError};
use php2rust_doctrine_orm::event::ManagerEventArgs;
use php2rust_doctrine_orm::mapping::ClassMetadata;
use php2rust_doctrine_persistence::php_reflection::{
    PropertyType, ReflectionClass, ReflectionProperty,
};
use symfony_key_management::blind_index::BlindIndexInterface;
use symfony_key_management::exception::Result;

use super::properties;
use crate::BlindIndexed;

/// `Psr\Container\ContainerInterface` for blind indexes, by name.
pub trait BlindIndexLocatorInterface: fmt::Debug + Send + Sync {
    /// `has($id)`.
    fn has(&self, id: &str) -> bool;

    /// `get($id)`.
    ///
    /// # Errors
    ///
    /// `NotFoundExceptionInterface` for an unknown id, or what the
    /// construction of the index throws.
    fn get(&self, id: &str) -> Result<Arc<dyn BlindIndexInterface>>;
}

/// A container of blind indexes, as the DI component's `ServiceLocator`.
#[derive(Debug, Clone, Default)]
pub struct BlindIndexLocator(Vec<(String, Arc<dyn BlindIndexInterface>)>);

impl BlindIndexLocator {
    /// `new ServiceLocator($factories)`.
    pub fn new<N: Into<String>>(
        indexes: impl IntoIterator<Item = (N, Arc<dyn BlindIndexInterface>)>,
    ) -> Self {
        Self(
            indexes
                .into_iter()
                .map(|(name, index)| (name.into(), index))
                .collect(),
        )
    }
}

impl BlindIndexLocatorInterface for BlindIndexLocator {
    fn has(&self, id: &str) -> bool {
        self.0.iter().any(|(name, _)| name == id)
    }

    fn get(&self, id: &str) -> Result<Arc<dyn BlindIndexInterface>> {
        self.0
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, index)| Arc::clone(index))
            .ok_or_else(|| {
                Thrown::new(
                    "Symfony\\Component\\DependencyInjection\\Exception\\ServiceNotFoundException",
                    format!("Service \"{id}\" not found."),
                    0,
                )
            })
    }
}

/// A property that holds a tag, with the property that it indexes and the
/// name of the index.
struct Indexed {
    source: ReflectionProperty,
    target: ReflectionProperty,
    index: String,
}

/// `class BlindIndexListener`: fills the properties that have a
/// [`BlindIndexed`] attribute from the properties that they index.
///
/// It listens to `onFlush` and not to `prePersist`: the ORM dispatches
/// `prePersist` when the application calls `persist()`, which can be before
/// the application fills the entity. `onFlush` sees the values that the
/// `INSERT` writes.
///
/// It makes the tag on each flush of an entity that has one, so a row that
/// is older than its index gets its tag when the application saves it
/// again. It computes the change set again only when the tag is different.
pub struct BlindIndexListener {
    indexes: Arc<dyn BlindIndexLocatorInterface>,
    indexed: Mutex<HashMap<String, Arc<Vec<Indexed>>>>,
}

impl fmt::Debug for BlindIndexListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlindIndexListener")
            .field("indexes", &self.indexes)
            .finish_non_exhaustive()
    }
}

/// `null === $type || $type->allowsNull()`.
fn allows_null(property: &ReflectionProperty) -> bool {
    property.get_type().is_none_or(PropertyType::allows_null)
}

fn logic(message: String) -> Thrown {
    Thrown::new("LogicException", message, 0)
}

impl BlindIndexListener {
    /// `BlindIndexListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\EventListener\\BlindIndexListener";

    /// `new BlindIndexListener($indexes)`: the blind indexes of the
    /// application, by name.
    #[must_use]
    pub fn new(indexes: Arc<dyn BlindIndexLocatorInterface>) -> Self {
        Self {
            indexes,
            indexed: Mutex::default(),
        }
    }

    /// `onFlush($event)`.
    ///
    /// # Errors
    ///
    /// `LogicException` for an attribute that cannot work, or for a value
    /// that is not a string, and what the index and the ORM throw.
    pub fn on_flush(&self, event: &ManagerEventArgs) -> Result<()> {
        let manager = event.get_object_manager();
        let unit_of_work = manager.get_unit_of_work();

        for entities in [
            unit_of_work.get_scheduled_entity_insertions(),
            unit_of_work.get_scheduled_entity_updates(),
        ] {
            for entity in entities {
                let class_metadata = manager.get_class_metadata(entity.class())?;
                if self.fill(&entity, &class_metadata)? {
                    unit_of_work.recompute_single_entity_change_set(&class_metadata, &entity)?;
                }
            }
        }
        Ok(())
    }

    /// `fill($entity, $classMetadata)`: whether it wrote a tag, so that the
    /// change set must be computed again.
    fn fill(&self, entity: &Object, class_metadata: &ClassMetadata) -> Result<bool> {
        let mut written = false;

        for indexed in self.indexed_properties(class_metadata)?.iter() {
            let Indexed {
                source,
                target,
                index,
            } = indexed;
            if !source.is_initialized(&**entity) {
                continue;
            }

            let value = source.get_value(&**entity)?;
            let text = match &value {
                Value::Null => None,
                Value::String(text) => Some(text.clone()),
                Value::Object(object) if object.is_stringable() => {
                    Some(php2rs_compatibility_tools::value::ops::to_string(&value)?)
                }
                _ => {
                    return Err(logic(format!(
                        "The property \"{}::${}\" holds a value of type \"{}\", which \"{}\" cannot index: a blind index is derived from a string.",
                        entity.class(),
                        source.get_name(),
                        value.debug_type(),
                        BlindIndexed::CLASS
                    )));
                }
            };

            let tag = match text {
                None => Value::Null,
                Some(text) => {
                    let tag = self.indexes.get(index)?.of(text.as_bytes())?;
                    Value::String(PhpString::from(tag))
                }
            };
            if !target.is_initialized(&**entity) || !target.get_value(&**entity)?.identical(&tag) {
                target.set_value(&**entity, tag)?;
                written = true;
            }
        }
        Ok(written)
    }

    /// `indexedProperties($classMetadata)`: found once per class, because a
    /// flush sees each entity and most classes have no index.
    fn indexed_properties(&self, class_metadata: &ClassMetadata) -> Result<Arc<Vec<Indexed>>> {
        let class = class_metadata.read().get_name().to_owned();
        if let Some(indexed) = self
            .indexed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&class)
        {
            return Ok(Arc::clone(indexed));
        }

        let properties = properties(Some(&ReflectionClass::new(&class)?))?;
        let mut indexed = Vec::new();
        for target in &properties {
            let Some(attribute) = BlindIndexed::of(target) else {
                continue;
            };
            let target_name = target.get_name();
            let Some(source) = properties
                .iter()
                .find(|p| p.get_name() == attribute.property)
            else {
                return Err(logic(format!(
                    "The property \"{class}::${}\" is indexed by \"{class}::${target_name}\", but no such property is declared on that entity.",
                    attribute.property
                )));
            };
            if !class_metadata.read().has_field(target_name) {
                return Err(logic(format!(
                    "The property \"{class}::${target_name}\" carries \"{}\" but is not a mapped column, so the tag it holds would never be persisted.",
                    BlindIndexed::CLASS
                )));
            }
            if allows_null(source) && !allows_null(target) {
                return Err(logic(format!(
                    "The property \"{class}::${}\" may be null, but \"{class}::${target_name}\", which indexes it, does not accept null: declare it nullable.",
                    source.get_name()
                )));
            }
            if !self.indexes.has(&attribute.index) {
                return Err(logic(format!(
                    "No blind index named \"{}\" is registered, as \"{class}::${target_name}\" requires. Tag an index service with that name, or check the name the attribute states.",
                    attribute.index
                )));
            }

            indexed.push(Indexed {
                source: source.clone(),
                target: target.clone(),
                index: attribute.index,
            });
        }

        let indexed = Arc::new(indexed);
        self.indexed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(class, Arc::clone(&indexed));
        Ok(indexed)
    }
}

impl EventListener for BlindIndexListener {
    fn call(&self, _event_name: &str, event_args: &dyn EventArgs) -> Result<(), ListenerError> {
        let event_args: &dyn Any = event_args;
        match event_args.downcast_ref::<ManagerEventArgs>() {
            Some(event) => Ok(self.on_flush(event)?),
            None => Err(super::unexpected_event(Self::CLASS, "onFlush")),
        }
    }

    fn class(&self) -> &str {
        Self::CLASS
    }
}
