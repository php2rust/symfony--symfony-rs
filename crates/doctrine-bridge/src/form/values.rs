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

#![expect(
    clippy::disallowed_types,
    reason = "managers and builder factories are shared (Arc), as PHP shares objects"
)]

use std::fmt;
use std::sync::{Arc, Mutex, Weak};

use php_value::{Object, PhpArray, PhpObject, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::{EntityManagerInterface, entity_manager_of};
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use php2rust_doctrine_persistence::ObjectManager;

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
        if self.is_orm { ENTITY_MANAGER } else { OBJECT_MANAGER }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(OBJECT_MANAGER)
            || (self.is_orm && class.eq_ignore_ascii_case(ENTITY_MANAGER_INTERFACE))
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

impl QueryBuilderObject {
    /// The builder `make` makes, as a PHP object.
    #[must_use]
    pub fn value(make: MakeQueryBuilder) -> Value {
        Value::new_object(Self { make })
    }

    /// What makes the builder of a `QueryBuilder` object.
    #[must_use]
    pub fn make_of(value: &Value) -> Option<MakeQueryBuilder> {
        value
            .as_object()?
            .downcast_ref::<Self>()
            .map(|object| Arc::clone(&object.make))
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
/// answers.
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
            return None;
        }
        let alias = arguments
            .first()
            .and_then(Value::to_php_string)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        Some(Ok(QueryBuilderObject::value(self.create_query_builder(&alias))))
    }
}
