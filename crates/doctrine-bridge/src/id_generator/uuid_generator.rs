//! Port of Symfony\Bridge\Doctrine\IdGenerator\UuidGenerator.php.
//!
//! The `UuidFactory` argument is a [`UuidFactoryInterface`] (symfony/uid's
//! `UuidFactory` and `MockUuidFactory` implement it), so that a test can
//! give a stub, as PHPUnit's `createStub(UuidFactory::class)` does.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge IdGenerator/UuidGenerator.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Thrown, Value};
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::id::AbstractIdGenerator;
use symfony_uid::factory::{
    MockUuidFactory, NameBasedUuidFactory, RandomBasedUuidFactory, TimeBasedUuidFactory, UuidArg,
    UuidFactory,
};
use symfony_uid::value::{Uid, UidValue};
use symfony_uid::{Result, Uuid};

use super::thrown;

/// `UuidGenerator::class`.
pub const CLASS: &str = "Symfony\\Bridge\\Doctrine\\IdGenerator\\UuidGenerator";

/// The methods of symfony/uid's `UuidFactory` the generator calls.
pub trait UuidFactoryInterface: Send + Sync {
    /// `create()`.
    ///
    /// # Errors
    ///
    /// What the factory throws.
    fn create(&self) -> Result<Uuid>;

    /// `randomBased()`.
    fn random_based(&self) -> RandomBasedUuidFactory;

    /// `timeBased($node)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a node that is no UUID.
    fn time_based(&self, node: Option<UuidArg>) -> Result<TimeBasedUuidFactory>;

    /// `nameBased($namespace)`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a namespace.
    fn name_based(&self, namespace: Option<UuidArg>) -> Result<NameBasedUuidFactory>;

    /// The factory as `serialize()` writes it; `None` when it cannot be
    /// serialized.
    fn to_serialized(&self) -> Option<Value> {
        None
    }
}

impl UuidFactoryInterface for UuidFactory {
    fn create(&self) -> Result<Uuid> {
        Self::create(self)
    }

    fn random_based(&self) -> RandomBasedUuidFactory {
        Self::random_based(self)
    }

    fn time_based(&self, node: Option<UuidArg>) -> Result<TimeBasedUuidFactory> {
        Self::time_based(self, node)
    }

    fn name_based(&self, namespace: Option<UuidArg>) -> Result<NameBasedUuidFactory> {
        Self::name_based(self, namespace)
    }

    fn to_serialized(&self) -> Option<Value> {
        Self::to_serialized(self)
    }
}

impl UuidFactoryInterface for MockUuidFactory {
    fn create(&self) -> Result<Uuid> {
        Self::create(self)
    }

    fn random_based(&self) -> RandomBasedUuidFactory {
        Self::random_based(self)
    }

    fn time_based(&self, node: Option<UuidArg>) -> Result<TimeBasedUuidFactory> {
        Self::time_based(self, node)
    }

    fn name_based(&self, namespace: Option<UuidArg>) -> Result<NameBasedUuidFactory> {
        Self::name_based(self, namespace)
    }
}

/// `$this->factory`: the proto factory, or one it made.
#[derive(Clone)]
enum Factory {
    Proto,
    NameBased(NameBasedUuidFactory),
    RandomBased(RandomBasedUuidFactory),
    TimeBased(TimeBasedUuidFactory),
}

/// `final class UuidGenerator extends AbstractIdGenerator`.
#[derive(Clone)]
pub struct UuidGenerator {
    proto_factory: Arc<dyn UuidFactoryInterface>,
    factory: Factory,
    entity_getter: Option<String>,
}

impl fmt::Debug for UuidGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CLASS)
    }
}

impl Default for UuidGenerator {
    fn default() -> Self {
        Self::new(None)
    }
}

impl UuidGenerator {
    /// `new UuidGenerator($factory)`.
    #[must_use]
    pub fn new(factory: Option<Arc<dyn UuidFactoryInterface>>) -> Self {
        Self {
            proto_factory: factory.unwrap_or_else(|| Arc::new(UuidFactory::default())),
            factory: Factory::Proto,
            entity_getter: None,
        }
    }

    /// `generateId($em, $entity)`: the `Symfony\Component\Uid\Uuid`
    /// object, as a PHP value.
    ///
    /// # Errors
    ///
    /// What the factory or the entity's getter throws.
    pub fn generate_id(
        &self,
        _em: &dyn EntityManagerInterface,
        entity: &Value,
    ) -> std::result::Result<Value, Thrown> {
        let uuid = if let Some(getter) = &self.entity_getter {
            let name = entity_name(entity, getter)?;
            match &self.factory {
                Factory::NameBased(factory) => factory.create(&name),
                // Only `nameBased()` sets a getter.
                _ => self.create(),
            }
        } else {
            self.create()
        }
        .map_err(|e| thrown(&e))?;
        Ok(UidValue::value(Uid::Uuid(uuid)))
    }

    /// `$this->factory->create()` without a name.
    fn create(&self) -> Result<Uuid> {
        match &self.factory {
            Factory::Proto | Factory::NameBased(_) => self.proto_factory.create(),
            Factory::RandomBased(factory) => factory.create(),
            Factory::TimeBased(factory) => factory.create(None),
        }
    }

    /// `nameBased($entityGetter, $namespace)`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a namespace.
    pub fn name_based(&self, entity_getter: &str, namespace: Option<UuidArg>) -> Result<Self> {
        Ok(Self {
            factory: Factory::NameBased(self.proto_factory.name_based(namespace)?),
            entity_getter: Some(entity_getter.to_owned()),
            ..self.clone()
        })
    }

    /// `randomBased()`.
    #[must_use]
    pub fn random_based(&self) -> Self {
        Self {
            factory: Factory::RandomBased(self.proto_factory.random_based()),
            entity_getter: None,
            ..self.clone()
        }
    }

    /// `timeBased($node)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a node that is no UUID.
    pub fn time_based(&self, node: Option<UuidArg>) -> Result<Self> {
        Ok(Self {
            factory: Factory::TimeBased(self.proto_factory.time_based(node)?),
            entity_getter: None,
            ..self.clone()
        })
    }
}

/// `$entity->{$getter}()` if it is callable, else `$entity->{$getter}`,
/// as the `string` that `NameBasedUuidFactory::create()` takes.
fn entity_name(entity: &Value, getter: &str) -> std::result::Result<Vec<u8>, Thrown> {
    let value = match entity.as_object() {
        Some(object) => match object.call_method(getter, &[]) {
            Some(result) => result?,
            None => object.property(getter.as_bytes()).unwrap_or(Value::Null),
        },
        None => Value::Null,
    };
    Ok(value
        .to_php_string()
        .map_or_else(Vec::new, |text| text.as_bytes().to_vec()))
}

/// `extends AbstractIdGenerator`: `generateId()` gives the
/// `Symfony\Component\Uid\Uuid` object, for the ORM to set on the
/// entity (a pre-insert generator).
impl AbstractIdGenerator for UuidGenerator {
    fn generate_id(
        &self,
        em: &dyn EntityManagerInterface,
        entity: Option<&Object>,
    ) -> std::result::Result<Value, Thrown> {
        let entity = entity.map_or(Value::Null, |entity| Value::Object(entity.clone()));
        Self::generate_id(self, em, &entity)
    }

    /// The private properties; `None` with a factory that cannot be
    /// serialized, or with one that `nameBased()`, `randomBased()` or
    /// `timeBased()` made.
    fn serialized_properties(&self) -> Option<PhpArray> {
        if !matches!(self.factory, Factory::Proto) {
            return None;
        }
        let factory = self.proto_factory.to_serialized()?;
        let mut properties = PhpArray::new();
        properties.insert(private_name("protoFactory"), factory.clone());
        properties.insert(private_name("factory"), factory);
        properties.insert(private_name("entityGetter"), Value::Null);
        Some(properties)
    }
}

/// The key of a private property in `(array) $generator`.
fn private_name(name: &str) -> Key {
    Key::from(format!("\0{CLASS}\0{name}"))
}

/// The generator with these
/// [`serialized_properties()`](AbstractIdGenerator::serialized_properties).
pub(super) fn from_serialized(properties: &PhpArray) -> Option<Arc<dyn AbstractIdGenerator>> {
    let factory = properties.get(&private_name("protoFactory"))?;
    let factory = UuidFactory::from_serialized(factory)?;
    Some(Arc::new(UuidGenerator::new(Some(Arc::new(factory)))))
}
