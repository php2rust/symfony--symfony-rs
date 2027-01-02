//! Port of Symfony\Bridge\Doctrine\Form\Type\DoctrineType.php.
//!
//! The abstract class is [`DoctrineType`] over a [`DoctrineTypeLoader`]
//! (the abstract `getLoader()` and the overridable
//! `getQueryBuilderPartsForCachingHash()`). The option closures hold the
//! type's state ([`Arc`]); its address is the type's id in the choice
//! list caches, as `$this` is in PHP.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Form/Type/DoctrineType.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager};
use symfony_form::callable::Callable;
use symfony_form::choice_list::facade::ChoiceList;
use symfony_form::choice_list::factory::caching_factory_decorator::CachingFactoryDecorator;
use symfony_form::choice_list::values::choice_loader_value;
use symfony_form::exception::{Class, Error};
use symfony_form::extension::core::types::choice_type;
use symfony_form::form_builder_interface::FormBuilderInterface;
use symfony_options_resolver::{
    DefaultValue, Error as ResolverError, OptionClosure, OptionsResolver,
};
use symfony_uid::{AbstractUid, Uuid};

use crate::form::choice_list::id_reader::{id_reader_of, id_reader_value};
use crate::form::choice_list::{
    DoctrineChoiceLoader, EntityLoaderRef, IdReader, IdReaderInterface,
};
use crate::form::data_transformer::CollectionToArrayTransformer;
use crate::form::event_listener::MergeDoctrineCollectionListener;
use crate::form::values::{
    EntityRepositoryObject, OBJECT_MANAGER, ObjectManagerObject, ObjectRepositoryObject,
};

/// `DoctrineType::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\Form\\Type\\DoctrineType";

/// A `uid_format` option value: the `AbstractUid` method it calls.
#[derive(Clone, Copy)]
enum UidFormat {
    Base32,
    Base58,
    Binary,
    Hex,
    Rfc4122,
}

impl UidFormat {
    /// The format a (validated) `uid_format` value names; `None` for `null`.
    fn of(value: &Value) -> Option<Self> {
        match value.as_string()?.as_bytes() {
            b"base32" => Some(Self::Base32),
            b"base58" => Some(Self::Base58),
            b"binary" => Some(Self::Binary),
            b"hex" => Some(Self::Hex),
            b"rfc4122" => Some(Self::Rfc4122),
            _ => None,
        }
    }

    /// `$uid->$formatMethod()`.
    fn format(self, uid: &dyn AbstractUid) -> Value {
        match self {
            Self::Base32 => Value::from(uid.to_base32()),
            Self::Base58 => Value::from(uid.to_base58()),
            Self::Binary => Value::string(uid.to_binary()),
            Self::Hex => Value::from(uid.to_hex()),
            Self::Rfc4122 => Value::from(uid.to_rfc4122()),
        }
    }
}

/// The abstract methods of a `DoctrineType` subclass.
pub trait DoctrineTypeLoader: Send + Sync + 'static {
    /// `getLoader($manager, $queryBuilder, $class)`: the default loader
    /// object.
    ///
    /// # Errors
    ///
    /// A `\TypeError` for a query builder of another kind.
    fn get_loader(
        &self,
        manager: &Arc<dyn ObjectManager>,
        query_builder: &Value,
        class: &str,
    ) -> Result<EntityLoaderRef, Error>;

    /// `getQueryBuilderPartsForCachingHash($queryBuilder)`: important parts
    /// of the query builder that allow to cache its results. The default
    /// gives `null`.
    ///
    /// # Errors
    ///
    /// A `\TypeError` for a query builder of another kind.
    fn get_query_builder_parts_for_caching_hash(
        &self,
        query_builder: &Value,
    ) -> Result<Option<Value>, Error> {
        let _ = query_builder;
        Ok(None)
    }

    /// `$manager->getRepository($class)` as a PHP object, for a manager
    /// that is not the ORM's: a `query_builder` callable gets it, and its
    /// `createQueryBuilder('e')` gives the default query builder. The
    /// default gives an [`ObjectRepositoryObject`], which has no
    /// `createQueryBuilder()`: the loader then gets `null`.
    ///
    /// # Errors
    ///
    /// What the manager throws.
    fn get_repository(
        &self,
        manager: &Arc<dyn ObjectManager>,
        class: &str,
    ) -> Result<Value, Error> {
        let repository = manager.get_repository(class).map_err(Error::php)?;
        Ok(ObjectRepositoryObject::value(repository))
    }
}

/// The state of a Doctrine type: what PHP's `$this` holds.
pub struct State<L> {
    registry: Arc<dyn ManagerRegistry>,
    loader: L,
    /// `$idReaders`: id reader objects (or `null`) by hash.
    id_readers: Mutex<HashMap<String, Value>>,
    /// `$entityLoaders` by hash.
    entity_loaders: Mutex<HashMap<String, EntityLoaderRef>>,
}

impl<L> std::fmt::Debug for State<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DoctrineType").finish_non_exhaustive()
    }
}

/// `DoctrineType`.
pub struct DoctrineType<L> {
    state: Arc<State<L>>,
}

impl<L> Clone for DoctrineType<L> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
        }
    }
}

impl<L> std::fmt::Debug for DoctrineType<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.state.fmt(f)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A form error thrown through an option closure.
pub(crate) fn closure_error(error: &Error) -> ResolverError {
    ResolverError::other(error.class_name(), error.message.clone())
}

/// An options resolver error thrown through a type's method.
pub(crate) fn resolver_error(error: &ResolverError) -> Error {
    Error::php(Thrown::new(
        error.class().name(),
        error.message().clone(),
        0,
    ))
}

fn thrown(error: Thrown) -> ResolverError {
    closure_error(&Error::php(error))
}

/// `$options[$name]` as a string.
fn string_option(options: &OptionsResolver, name: &str) -> Result<String, ResolverError> {
    Ok(options
        .offset_get(name)?
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned()))
}

/// `$options['em']` as an object manager.
fn manager_option(options: &OptionsResolver) -> Result<Arc<dyn ObjectManager>, ResolverError> {
    let em = options.offset_get("em")?;
    ObjectManagerObject::manager_of(&em).ok_or_else(|| {
        closure_error(&Error::unexpected_type(
            &em,
            "Doctrine\\Persistence\\ObjectManager",
        ))
    })
}

/// `DoctrineType::createChoiceLabel($choice)`: `(string) $choice`.
fn create_choice_label(arguments: &[Value]) -> Result<Value, Error> {
    let choice = arguments.first().cloned().unwrap_or(Value::Null);
    if let Value::Object(object) = &choice {
        if let Some(result) = object.call_method("__toString", &[]) {
            return result.map_err(Error::php);
        }
        return Err(Error::php(Thrown::new(
            "Error",
            format!(
                "Object of class {} could not be converted to string",
                object.class()
            ),
            0,
        )));
    }
    Ok(choice.to_php_string().map_or(Value::Null, Value::from))
}

/// `DoctrineType::createChoiceName($choice, $key, $value)`:
/// `str_replace('-', '_', $value)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "a choice callable returns a result"
)]
fn create_choice_name(arguments: &[Value]) -> Result<Value, Error> {
    let value = arguments
        .get(2)
        .and_then(Value::to_php_string)
        .map_or_else(String::new, |s| s.to_string_lossy().replace('-', "_"));
    Ok(Value::from(value))
}

impl<L: DoctrineTypeLoader> DoctrineType<L> {
    /// `new DoctrineType($registry)` for the subclass whose methods
    /// `loader` gives.
    pub fn new(registry: Arc<dyn ManagerRegistry>, loader: L) -> Self {
        Self {
            state: Arc::new(State {
                registry,
                loader,
                id_readers: Mutex::default(),
                entity_loaders: Mutex::default(),
            }),
        }
    }

    /// The subclass methods.
    pub fn loader(&self) -> &L {
        &self.state.loader
    }

    /// `buildForm($builder, $options)`.
    ///
    /// # Errors
    ///
    /// What the builder throws.
    #[expect(clippy::unused_self, reason = "upstream's method")]
    pub fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let multiple = options
            .get(&php2rs_compatibility_tools::value::Key::from("multiple"))
            .is_some_and(Value::is_truthy);
        if multiple {
            builder.add_event_subscriber(Arc::new(MergeDoctrineCollectionListener))?;
            builder.add_view_transformer(Arc::new(CollectionToArrayTransformer), true)?;
        }
        Ok(())
    }

    /// `configureOptions($resolver)`.
    ///
    /// # Errors
    ///
    /// What the resolver throws.
    #[expect(
        clippy::too_many_lines,
        reason = "upstream's method, closure by closure"
    )]
    pub fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let state = Arc::clone(&self.state);
        let choice_loader = DefaultValue::lazy(move |options| {
            // Unless the choices are given explicitly, load them on demand
            if !options.offset_get("choices")?.is_null() {
                return Ok(Value::Null);
            }
            let em = options.offset_get("em")?;
            let class = string_option(options, "class")?;
            let query_builder = options.offset_get("query_builder")?;
            // If there is no QueryBuilder we can safely cache
            let mut vary = vec![em.clone(), Value::from(class.as_str())];
            // also if concrete Type can return important QueryBuilder parts to generate
            // hash key we go for it as well, otherwise fallback on the instance
            if query_builder.is_truthy() {
                vary.push(
                    state
                        .loader
                        .get_query_builder_parts_for_caching_hash(&query_builder)
                        .map_err(|e| closure_error(&e))?
                        .unwrap_or_else(|| query_builder.clone()),
                );
            }
            let vary = Value::from(PhpArray::list(vary));
            let manager = manager_option(options)?;
            let query_builder = if query_builder.is_null() {
                match repository_of(&state.loader, &em, &class).map_err(|e| closure_error(&e))? {
                    Value::Object(repository) => repository
                        .call_method("createQueryBuilder", &[Value::from("e")])
                        .unwrap_or(Ok(Value::Null))
                        .map_err(thrown)?,
                    _ => Value::Null,
                }
            } else {
                query_builder
            };
            let entity_loader =
                Self::cached_entity_loader(&state, &manager, &query_builder, &class, &vary)
                    .map_err(|e| closure_error(&e))?;
            let id_reader = id_reader_of(&options.offset_get("id_reader")?);
            let loader = DoctrineChoiceLoader::new(manager, &class, id_reader, Some(entity_loader))
                .map_err(|e| closure_error(&e))?;
            Ok(choice_loader_value(ChoiceList::loader(
                &*state,
                Arc::new(loader),
                &vary,
            )))
        });

        let state = Arc::clone(&self.state);
        let choice_name = DefaultValue::lazy(move |options| {
            // If the object has a single-column, numeric ID, use that ID as
            // field name. We can only use numeric IDs as names, as we cannot
            // guarantee that a non-numeric ID contains a valid form name
            match id_reader_of(&options.offset_get("id_reader")?) {
                Some(reader) if reader.is_int_id() => Ok(ChoiceList::field_name(
                    &*state,
                    Callable::new(create_choice_name).to_value(),
                    &Value::Null,
                )),
                // Otherwise, an incrementing integer is used as name automatically
                _ => Ok(Value::Null),
            }
        });

        // The choices are always indexed by ID (see "choices" normalizer
        // and DoctrineChoiceLoader), unless the ID is composite. Then they
        // are indexed by an incrementing integer.
        // Use the ID/incrementing integer as choice value.
        let state = Arc::clone(&self.state);
        let choice_value = DefaultValue::lazy(move |options| {
            let id_reader_object = options.offset_get("id_reader")?;
            // If the entity has a single-column ID, use that ID as value
            let Some(id_reader) = id_reader_of(&id_reader_object).filter(|r| r.is_single_id())
            else {
                // Otherwise, an incrementing integer is used as value automatically
                return Ok(Value::Null);
            };
            let uid_format = options.offset_get("uid_format")?;
            if let Some(format) = UidFormat::of(&uid_format) {
                let format_value = Callable::new(move |arguments| {
                    let value = id_reader.get_id_value(arguments.first())?;
                    if value.is_empty() {
                        return Ok(Value::from(""));
                    }
                    let uuid = Uuid::from_string(value.as_bytes())
                        .map_err(|e| Error::php(Thrown::new(e.class().name(), e.message(), 0)))?;
                    Ok(format.format(&uuid))
                });
                return Ok(ChoiceList::value(
                    &*state,
                    format_value.to_value(),
                    &Value::from(PhpArray::list([id_reader_object, uid_format])),
                ));
            }
            let get_id_value = Callable::bound(id_reader_object.clone(), move |arguments| {
                id_reader.get_id_value(arguments.first()).map(Value::from)
            });
            Ok(ChoiceList::value(
                &*state,
                get_id_value.to_value(),
                &id_reader_object,
            ))
        });

        let registry = Arc::clone(&self.state.registry);
        let em_normalizer = OptionClosure::new(move |options, em| {
            if !em.is_null() {
                if ObjectManagerObject::manager_of(&em).is_some() {
                    return Ok(em);
                }
                let name = em.to_php_string().map(|s| s.to_string_lossy().into_owned());
                let manager = registry.get_manager(name.as_deref()).map_err(thrown)?;
                return Ok(ObjectManagerObject::value(&manager));
            }
            let class = string_option(options, "class")?;
            match registry.get_manager_for_class(&class).map_err(thrown)? {
                Some(manager) => Ok(ObjectManagerObject::value(&manager)),
                None => Err(closure_error(&Error::new(
                    Class::Runtime,
                    format!(
                        "Class \"{class}\" seems not to be a managed Doctrine entity. Did you forget to map it?"
                    ),
                ))),
            }
        });

        // Invoke the query builder closure so that we can cache choice lists
        // for equal query builders
        let state = Arc::clone(&self.state);
        let query_builder_normalizer = OptionClosure::new(move |options, query_builder| {
            match Callable::from_value(&query_builder) {
                Some(callable) => {
                    let repository = repository_option(&state.loader, options)?;
                    callable.call(&[repository]).map_err(|e| closure_error(&e))
                }
                None => Ok(query_builder),
            }
        });

        // Set the "id_reader" option via the normalizer. This option is not
        // supposed to be set by the user.
        let state = Arc::clone(&self.state);
        let id_reader_normalizer = OptionClosure::new(move |options, _| {
            let manager = manager_option(options)?;
            let em = options.offset_get("em")?;
            let class = string_option(options, "class")?;
            Self::cached_id_reader(&state, &manager, &em, &class).map_err(|e| closure_error(&e))
        });

        let choice_label = ChoiceList::label(
            &*self.state,
            Callable::new(create_choice_label).to_value(),
            &Value::Null,
        );

        (|| {
            resolver.set_defaults([
                ("em", DefaultValue::from(Value::Null)),
                ("query_builder", DefaultValue::from(Value::Null)),
                ("choices", DefaultValue::from(Value::Null)),
                ("choice_loader", choice_loader),
                ("choice_label", DefaultValue::from(choice_label)),
                ("choice_name", choice_name),
                ("choice_value", choice_value),
                ("id_reader", DefaultValue::from(Value::Null)), // internal
                ("choice_translation_domain", DefaultValue::from(false)),
                ("uid_format", DefaultValue::from(Value::Null)),
            ])?;
            resolver.set_required(["class"])?;
            resolver.set_normalizer("em", em_normalizer)?;
            resolver.set_normalizer("query_builder", query_builder_normalizer)?;
            resolver.set_normalizer("id_reader", id_reader_normalizer)?;
            resolver.set_allowed_types(
                "em",
                ["null", "string", "Doctrine\\Persistence\\ObjectManager"],
            )?;
            resolver.set_allowed_values(
                "uid_format",
                Value::from(PhpArray::list([
                    Value::Null,
                    Value::from("base32"),
                    Value::from("base58"),
                    Value::from("binary"),
                    Value::from("hex"),
                    Value::from("rfc4122"),
                ])),
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    /// `getParent()`.
    #[must_use]
    #[expect(
        clippy::unused_self,
        clippy::unnecessary_wraps,
        reason = "upstream's method"
    )]
    pub fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    /// `reset()`.
    pub fn reset(&self) {
        lock(&self.state.id_readers).clear();
        lock(&self.state.entity_loaders).clear();
    }

    /// `getCachedIdReader($manager, $class)`: the id reader object, or
    /// `null` for composite ids that cannot be optimized.
    fn cached_id_reader(
        state: &State<L>,
        manager: &Arc<dyn ObjectManager>,
        em: &Value,
        class: &str,
    ) -> Result<Value, Error> {
        let hash = CachingFactoryDecorator::generate_hash(
            &Value::from(PhpArray::list([em.clone(), Value::from(class)])),
            "",
        );
        if let Some(reader) = lock(&state.id_readers).get(&hash) {
            return Ok(reader.clone());
        }
        let id_reader = IdReader::new(
            Arc::clone(manager),
            manager.get_class_metadata(class).map_err(Error::php)?,
        )?;
        // don't cache the instance for composite ids that cannot be optimized
        let reader = if id_reader.is_single_id() {
            id_reader_value(Arc::new(id_reader))
        } else {
            Value::Null
        };
        lock(&state.id_readers).insert(hash, reader.clone());
        Ok(reader)
    }

    /// `getCachedEntityLoader($manager, $queryBuilder, $class, $vary)`.
    fn cached_entity_loader(
        state: &State<L>,
        manager: &Arc<dyn ObjectManager>,
        query_builder: &Value,
        class: &str,
        vary: &Value,
    ) -> Result<EntityLoaderRef, Error> {
        let hash = CachingFactoryDecorator::generate_hash(vary, "");
        if let Some(loader) = lock(&state.entity_loaders).get(&hash) {
            return Ok(Arc::clone(loader));
        }
        let loader = state.loader.get_loader(manager, query_builder, class)?;
        lock(&state.entity_loaders).insert(hash, Arc::clone(&loader));
        Ok(loader)
    }
}

/// `$em->getRepository($class)` as a PHP object: the application's own
/// repository when its entity manager has the method by name, else the ORM's
/// or the one the type's loader makes.
fn repository_of(loader: &dyn DoctrineTypeLoader, em: &Value, class: &str) -> Result<Value, Error> {
    let by_name = em
        .as_object()
        .and_then(|em| em.call_method("getRepository", &[class.into()]));
    if let Some(repository) = by_name {
        return repository.map_err(Error::php);
    }
    if let Some(em) = ObjectManagerObject::entity_manager_of(em) {
        return Ok(EntityRepositoryObject::value(em, class));
    }
    match ObjectManagerObject::manager_of(em) {
        Some(manager) => loader.get_repository(&manager, class),
        None => Err(Error::unexpected_type(em, OBJECT_MANAGER)),
    }
}

/// `$options['em']->getRepository($options['class'])` as a PHP object.
fn repository_option(
    loader: &dyn DoctrineTypeLoader,
    options: &OptionsResolver,
) -> Result<Value, ResolverError> {
    let em = options.offset_get("em")?;
    let class = string_option(options, "class")?;
    repository_of(loader, &em, &class).map_err(|e| closure_error(&e))
}

/// `$queryBuilder($options['em']->getRepository($options['class']))`, for
/// a subclass's own `query_builder` normalizer.
///
/// # Errors
///
/// What the resolver or the callable throws.
pub fn call_query_builder(
    loader: &dyn DoctrineTypeLoader,
    options: &OptionsResolver,
    callable: &Callable,
) -> Result<Value, ResolverError> {
    let repository = repository_option(loader, options)?;
    callable.call(&[repository]).map_err(|e| closure_error(&e))
}
