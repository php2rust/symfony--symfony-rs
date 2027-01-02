//! The Doctrine objects a Doctrine form type passes through its options,
//! as PHP objects ([`Value`]): the object manager (`em`), a query builder
//! (`query_builder`) and the entity repository that a `query_builder`
//! callable gets.
//!
//! A query builder is bound to its thread (the ORM's `QueryBuilder` is not
//! `Send`), while option values are shared: [`QueryBuilderObject`] holds
//! what makes the builder ([`MakeQueryBuilder`]).
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, RwLock, Weak};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::{EntityManagerInterface, entity_manager_of};
use php2rust_doctrine_orm::object::{self, Call};
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use php2rust_doctrine_persistence::{ObjectManager, ObjectRepository};

use super::choice_list::MakeQueryBuilder;

/// `Doctrine\Persistence\ObjectManager`.
pub const OBJECT_MANAGER: &str = "Doctrine\\Persistence\\ObjectManager";
/// `Doctrine\ORM\EntityManagerInterface`.
pub const ENTITY_MANAGER_INTERFACE: &str = "Doctrine\\ORM\\EntityManagerInterface";
/// `Doctrine\ORM\EntityManager`.
pub const ENTITY_MANAGER: &str = "Doctrine\\ORM\\EntityManager";
/// `Doctrine\ORM\QueryBuilder`.
pub const QUERY_BUILDER: &str = "Doctrine\\ORM\\QueryBuilder";
/// `Doctrine\ORM\EntityRepository`.
pub const ENTITY_REPOSITORY: &str = "Doctrine\\ORM\\EntityRepository";
/// `Doctrine\Persistence\ObjectRepository`.
pub const OBJECT_REPOSITORY: &str = "Doctrine\\Persistence\\ObjectRepository";

/// The methods of `EntityManagerInterface`.
const ENTITY_MANAGER_METHODS: [&str; 30] = [
    "getRepository",
    "getCache",
    "getConnection",
    "getMetadataFactory",
    "getExpressionBuilder",
    "beginTransaction",
    "wrapInTransaction",
    "commit",
    "rollback",
    "createQuery",
    "createNativeQuery",
    "createQueryBuilder",
    "find",
    "refresh",
    "getReference",
    "close",
    "lock",
    "getEventManager",
    "getConfiguration",
    "isOpen",
    "getUnitOfWork",
    "newHydrator",
    "getProxyFactory",
    "getFilters",
    "getClassMetadata",
    "persist",
    "remove",
    "clear",
    "flush",
    "contains",
];

/// An object manager as a PHP object. One manager has one object (PHP's
/// object identity, which the choice list caches hash).
pub struct ObjectManagerObject {
    manager: Arc<dyn ObjectManager>,
    is_orm: bool,
}

impl fmt::Debug for ObjectManagerObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObjectManagerObject")
            .field("class", &self.class())
            .finish_non_exhaustive()
    }
}

/// The objects of the live managers, by manager address.
static MANAGERS: Mutex<Vec<(usize, Weak<dyn PhpObject>)>> = Mutex::new(Vec::new());

fn address(manager: &Arc<dyn ObjectManager>) -> usize {
    Arc::as_ptr(manager).cast::<()>().addr()
}

impl ObjectManagerObject {
    /// The object of `manager`.
    #[must_use]
    pub fn value(manager: &Arc<dyn ObjectManager>) -> Value {
        let key = address(manager);
        let Ok(mut managers) = MANAGERS.lock() else {
            return Value::Object(Self::object(manager));
        };
        managers.retain(|(_, object)| object.strong_count() > 0);
        if let Some(object) = managers
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, object)| object.upgrade())
        {
            return Value::Object(object);
        }
        let object = Self::object(manager);
        managers.push((key, Arc::downgrade(&object)));
        Value::Object(object)
    }

    fn object(manager: &Arc<dyn ObjectManager>) -> Object {
        let is_orm = entity_manager_of(Arc::clone(manager)).is_some();
        Arc::new(Self {
            manager: Arc::clone(manager),
            is_orm,
        })
    }

    /// `$value instanceof ObjectManager ? $value : null`.
    #[must_use]
    pub fn manager_of(value: &Value) -> Option<Arc<dyn ObjectManager>> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.manager))
    }

    /// `$value instanceof EntityManagerInterface ? $value : null`.
    #[must_use]
    pub fn entity_manager_of(value: &Value) -> Option<Arc<dyn EntityManagerInterface>> {
        entity_manager_of(Self::manager_of(value)?)
    }
}

impl PhpObject for ObjectManagerObject {
    fn class(&self) -> &str {
        if self.is_orm {
            ENTITY_MANAGER
        } else {
            OBJECT_MANAGER
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    /// `instanceof`: its class, `ObjectManager` and, for the ORM's,
    /// `EntityManagerInterface`.
    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(self.class())
            || class.eq_ignore_ascii_case(OBJECT_MANAGER)
            || (self.is_orm && class.eq_ignore_ascii_case(ENTITY_MANAGER_INTERFACE))
    }

    /// The methods that the application declares for the class, see
    /// [`object::register_method`].
    fn methods(&self) -> Vec<String> {
        let class = self.class();
        ENTITY_MANAGER_METHODS
            .iter()
            .filter(|name| object::find_method(class, name).is_some())
            .map(|&name| name.to_owned())
            .collect()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let body = object::find_method(self.class(), name)?;
        let this = Self::value(&self.manager);
        Some(body(this.as_object()?, Call::with(arguments)))
    }
}

/// A `Doctrine\ORM\QueryBuilder` as a PHP object.
#[derive(Clone)]
pub struct QueryBuilderObject {
    make: MakeQueryBuilder,
}

impl fmt::Debug for QueryBuilderObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QueryBuilderObject").finish_non_exhaustive()
    }
}

/// Gives what makes the builder of an application's own PHP object of a
/// `QueryBuilder`; `None` for each other value.
pub type ReadQueryBuilder = fn(&Value) -> Option<MakeQueryBuilder>;

static QUERY_BUILDERS: RwLock<Vec<ReadQueryBuilder>> = RwLock::new(Vec::new());

/// Lets [`QueryBuilderObject::make_of`] read one more kind of object, such
/// as the builder that the repository of an application makes, whose methods
/// its code calls by name.
pub fn register_query_builder(read: ReadQueryBuilder) {
    let mut readers = QUERY_BUILDERS
        .write()
        .unwrap_or_else(PoisonError::into_inner);
    if !readers.iter().any(|r| std::ptr::fn_addr_eq(*r, read)) {
        readers.push(read);
    }
}

/// Gives an application's own PHP object of the builder that `make` makes.
pub type WriteQueryBuilder = fn(MakeQueryBuilder) -> Value;

static WRITE_QUERY_BUILDER: RwLock<Option<WriteQueryBuilder>> = RwLock::new(None);

/// Lets [`QueryBuilderObject::value`] give an application's own object, so
/// that the callables of its options can call the methods of the builder by
/// name. [`register_query_builder`] must read this object.
pub fn make_query_builders_with(write: WriteQueryBuilder) {
    *WRITE_QUERY_BUILDER
        .write()
        .unwrap_or_else(PoisonError::into_inner) = Some(write);
}

impl QueryBuilderObject {
    /// The builder `make` makes, as a PHP object: the one of the application
    /// if it gave one ([`make_query_builders_with`]).
    #[must_use]
    pub fn value(make: MakeQueryBuilder) -> Value {
        Self::application_value(&make).unwrap_or_else(|| Value::new_object(Self { make }))
    }

    /// The builder `make` makes, as the PHP object of the application.
    #[must_use]
    pub fn application_value(make: &MakeQueryBuilder) -> Option<Value> {
        let write = *WRITE_QUERY_BUILDER
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        write.map(|write| write(Arc::clone(make)))
    }

    /// What makes the builder of a `QueryBuilder` object.
    #[must_use]
    pub fn make_of(value: &Value) -> Option<MakeQueryBuilder> {
        if let Some(object) = value.as_object()?.downcast_ref::<Self>() {
            return Some(Arc::clone(&object.make));
        }
        let readers = QUERY_BUILDERS
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        readers.iter().find_map(|read| read(value))
    }

    /// A new builder.
    ///
    /// # Errors
    ///
    /// What making the builder throws.
    pub fn make(&self) -> Result<QueryBuilder, Thrown> {
        (self.make)()
    }
}

impl PhpObject for QueryBuilderObject {
    fn class(&self) -> &str {
        QUERY_BUILDER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// An ORM entity repository as a PHP object: `createQueryBuilder($alias)`
/// and the methods of `ObjectRepository` answer.
#[derive(Clone)]
pub struct EntityRepositoryObject {
    entity_manager: Arc<dyn EntityManagerInterface>,
    class: String,
}

impl fmt::Debug for EntityRepositoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EntityRepositoryObject")
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl EntityRepositoryObject {
    /// `$em->getRepository($class)` as a PHP object.
    #[must_use]
    pub fn value(entity_manager: Arc<dyn EntityManagerInterface>, class: &str) -> Value {
        Value::new_object(Self {
            entity_manager,
            class: class.to_owned(),
        })
    }

    /// What makes `$repository->createQueryBuilder($alias)`.
    #[must_use]
    pub fn create_query_builder(&self, alias: &str) -> MakeQueryBuilder {
        let entity_manager = Arc::clone(&self.entity_manager);
        let class = self.class.clone();
        let alias = alias.to_owned();
        Arc::new(move || {
            entity_manager
                .get_repository(&class)?
                .create_query_builder(&alias, None)
        })
    }
}

impl PhpObject for EntityRepositoryObject {
    fn class(&self) -> &str {
        ENTITY_REPOSITORY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("createQueryBuilder") {
            let manager = self.entity_manager.as_object_manager();
            return match manager.get_repository(&self.class) {
                Ok(repository) => {
                    ObjectRepositoryObject { repository }.call_method(name, arguments)
                }
                Err(thrown) => Some(Err(thrown)),
            };
        }
        let alias = arguments
            .first()
            .and_then(Value::to_php_string)
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        Some(Ok(QueryBuilderObject::value(
            self.create_query_builder(&alias),
        )))
    }
}

/// The repository of an object manager that is not the ORM's, as a PHP
/// object: `find()`, `findAll()`, `findBy()`, `findOneBy()` and
/// `getClassName()`.
pub struct ObjectRepositoryObject {
    repository: Arc<dyn ObjectRepository>,
}

impl fmt::Debug for ObjectRepositoryObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObjectRepositoryObject")
            .field("class_name", &self.repository.get_class_name())
            .finish()
    }
}

impl ObjectRepositoryObject {
    /// `$manager->getRepository($class)` as a PHP object.
    #[must_use]
    pub fn value(repository: Arc<dyn ObjectRepository>) -> Value {
        Value::new_object(Self { repository })
    }

    /// The repository of a value that holds an `ObjectRepositoryObject`.
    #[must_use]
    pub fn repository(value: &Value) -> Option<Arc<dyn ObjectRepository>> {
        let Value::Object(object) = value else {
            return None;
        };
        object
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.repository))
    }
}

/// An argument as an array, or an empty one.
fn array_argument(arguments: &[Value], index: usize) -> PhpArray {
    match arguments.get(index) {
        Some(Value::Array(array)) => array.clone(),
        _ => PhpArray::new(),
    }
}

/// An argument as an int, or none.
fn int_argument(arguments: &[Value], index: usize) -> Option<i64> {
    arguments
        .get(index)
        .filter(|value| !value.is_null())
        .map(php2rs_compatibility_tools::value::ops::to_int)
}

fn object_or_null(object: Option<Object>) -> Value {
    object.map_or(Value::Null, Value::Object)
}

fn list(objects: Vec<Object>) -> Value {
    Value::Array(PhpArray::list(objects.into_iter().map(Value::Object)))
}

impl PhpObject for ObjectRepositoryObject {
    fn class(&self) -> &str {
        OBJECT_REPOSITORY
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let repository = &self.repository;
        Some(match name.to_ascii_lowercase().as_str() {
            "find" => repository
                .find(arguments.first().unwrap_or(&Value::Null))
                .map(object_or_null),
            "findall" => repository.find_all().map(list),
            "findby" => {
                let order_by = match arguments.get(1) {
                    Some(Value::Array(order_by)) => Some(order_by.clone()),
                    _ => None,
                };
                repository
                    .find_by(
                        &array_argument(arguments, 0),
                        order_by.as_ref(),
                        int_argument(arguments, 2),
                        int_argument(arguments, 3),
                    )
                    .map(list)
            }
            "findoneby" => repository
                .find_one_by(&array_argument(arguments, 0))
                .map(object_or_null),
            "getclassname" => Ok(Value::string(repository.get_class_name().as_str())),
            _ => return None,
        })
    }
}
