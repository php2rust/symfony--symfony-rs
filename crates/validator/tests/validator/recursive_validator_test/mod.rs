//! Port of `RecursiveValidatorTest`.php (and the fixture
//! FakeMetadataFactory.php).
//!
//! Upstream: symfony/validator Tests/Validator/RecursiveValidatorTest.php Tests/Fixtures/FakeMetadataFactory.php

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::ArrayIterator;
use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_validator::constraint_validator_factory::{
    ConstraintValidatorFactory, ConstraintValidatorRef,
};
use php2rs_rustfony_validator::constraint_violation_list::ConstraintViolationList;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::callback::{Callback, CallbackTarget};
use php2rs_rustfony_validator::constraints::group_sequence::GroupSequence;
use php2rs_rustfony_validator::constraints::valid::Valid;
use php2rs_rustfony_validator::context::execution_context::{ExecutionContext, object_id};
use php2rs_rustfony_validator::context::execution_context_factory::ExecutionContextFactory;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::groups::Groups;
use php2rs_rustfony_validator::mapping::MetadataRef;
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::mapping::factory::MetadataFactoryInterface;
use php2rs_rustfony_validator::object_initializer_interface::ObjectInitializerInterface;
use php2rs_rustfony_validator::validator::recursive_contextual_validator::{
    GroupProviderLocator, ProvidedGroups,
};
use php2rs_rustfony_validator::validator::recursive_validator::RecursiveValidator;
use php2rs_rustfony_validator::validator::{Constraints, ValidatorInterface};
use php2rs_rustfony_validator::violation::constraint_violation_builder::TranslationDomain;
use php2rs_rustfony_validator::{ConstraintRef, Error};
use symfony_translation_contracts::translator_trait::TranslatorTrait;

mod context;
mod groups;
mod nodes;
mod rest;

use crate::class_def::{declare_fixtures, entity, fixture, reference};
use crate::common::shared;
use crate::fixtures::{FailingConstraint, FailingConstraintValidator};

fn entity_class() -> String {
    fixture("NestedAttribute\\Entity")
}

fn reference_class() -> String {
    fixture("Reference")
}

/// `Tests/Fixtures/FakeMetadataFactory.php`.
#[derive(Default)]
pub struct FakeMetadataFactory {
    metadatas: Mutex<HashMap<String, MetadataRef>>,
}

impl FakeMetadataFactory {
    /// `addMetadata($metadata)`.
    pub fn add_metadata(&self, metadata: &Arc<SharedClassMetadata>) {
        let class = metadata.read().get_class_name().to_owned();
        self.metadatas
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(class, metadata.clone());
    }

    fn lookup(&self, value: &Value) -> Option<Result<MetadataRef, String>> {
        let (class, object_key) = match value {
            Value::Object(object) => (
                object.class().to_owned(),
                Some(object_id(object).to_string()),
            ),
            Value::String(class) => (class.to_string_lossy().into_owned(), None),
            _ => return None,
        };
        let metadatas = self
            .metadatas
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(metadata) = metadatas.get(&class) {
            return Some(Ok(metadata.clone()));
        }
        if let Some(metadata) = object_key.and_then(|key| metadatas.get(&key)) {
            return Some(Ok(metadata.clone()));
        }
        Some(Err(class))
    }
}

impl MetadataFactoryInterface for FakeMetadataFactory {
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error> {
        match self.lookup(value) {
            None => Err(Error::new(
                Class::NoSuchMetadata,
                format!("No metadata for type \"{}\".", value.debug_type()),
            )),
            Some(Ok(metadata)) => Ok(metadata),
            Some(Err(class)) => Err(Error::new(
                Class::NoSuchMetadata,
                format!("No metadata for \"{class}\""),
            )),
        }
    }

    fn has_metadata_for(&self, value: &Value) -> bool {
        matches!(self.lookup(value), Some(Ok(_)))
    }
}

/// The test's state: `setUp()`.
pub struct Test {
    pub metadata_factory: Arc<FakeMetadataFactory>,
    pub metadata: Arc<SharedClassMetadata>,
    pub reference_metadata: Arc<SharedClassMetadata>,
    pub validator: Arc<RecursiveValidator>,
}

/// `createValidator($metadataFactory, $objectInitializers)`.
pub fn create_validator(
    metadata_factory: Arc<dyn MetadataFactoryInterface>,
    object_initializers: Vec<Arc<dyn ObjectInitializerInterface>>,
) -> Arc<RecursiveValidator> {
    let translator = Arc::new(TranslatorTrait::default());
    let context_factory = Arc::new(ExecutionContextFactory::new(
        translator,
        TranslationDomain::Default,
    ));
    let validator_factory = Arc::new(ConstraintValidatorFactory::new([
        (
            format!("{}Validator", FailingConstraint::CLASS),
            Arc::new(FailingConstraintValidator) as ConstraintValidatorRef,
        ),
        (
            format!("{}Validator", rest::TestConstraintHashesDoNotCollide::CLASS),
            Arc::new(rest::TestConstraintHashesDoNotCollideValidator) as ConstraintValidatorRef,
        ),
    ]));
    RecursiveValidator::new(
        context_factory,
        metadata_factory,
        validator_factory,
        object_initializers,
        Some(Arc::new(GroupProviders)),
        false,
    )
}

/// `Tests/Dummy/DummyGroupProvider.php`.
pub const DUMMY_GROUP_PROVIDER: &str =
    "Symfony\\Component\\Validator\\Tests\\Dummy\\DummyGroupProvider";

/// The test's group provider locator: `DummyGroupProvider` only.
struct GroupProviders;

impl GroupProviderLocator for GroupProviders {
    fn get_groups(&self, provider: &str, _object: &Object) -> Result<ProvidedGroups, Error> {
        if provider == DUMMY_GROUP_PROVIDER {
            return Ok(GroupSequence::new(["foo", "bar"]).into());
        }
        Err(Error::new(
            Class::Runtime,
            format!("Service \"{provider}\" not found."),
        ))
    }
}

/// The messages of the violations, in order.
pub fn messages(violations: &ConstraintViolationList) -> Vec<String> {
    violations
        .iter()
        .map(|violation| {
            violation
                .get_message()
                .to_php_string()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// A callback that adds `message`.
pub fn adds(message: &'static str) -> CallbackTarget {
    CallbackTarget::closure(move |_, context, _| context.add_violation(message, PhpArray::new()))
}

/// `setUp()`.
pub fn set_up() -> Test {
    declare_fixtures();
    let metadata_factory = Arc::new(FakeMetadataFactory::default());
    let metadata = SharedClassMetadata::new(ClassMetadata::new(&entity_class()));
    let reference_metadata = SharedClassMetadata::new(ClassMetadata::new(&reference_class()));
    metadata_factory.add_metadata(&metadata);
    metadata_factory.add_metadata(&reference_metadata);
    metadata_factory.add_metadata(&SharedClassMetadata::new(ClassMetadata::new(
        "Symfony\\Component\\Validator\\Validator\\LazyProperty",
    )));
    let validator = create_validator(metadata_factory.clone(), Vec::new());
    Test {
        metadata_factory,
        metadata,
        reference_metadata,
        validator,
    }
}

impl Test {
    /// `validate($value, $constraints, $groups)`.
    pub fn validate(
        &self,
        value: &Value,
        constraints: Option<Constraints>,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        self.validator.validate(value, constraints, groups)
    }

    /// `validateProperty($object, $propertyName, $groups)`.
    pub fn validate_property(
        &self,
        object: &Value,
        property_name: &str,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        let Value::Object(object) = object else {
            return Err(Error::new(Class::InvalidArgument, "an object"));
        };
        self.validator
            .validate_property(object, property_name, groups)
    }

    /// `validatePropertyValue($object, $propertyName, $value, $groups)`.
    pub fn validate_property_value(
        &self,
        object: &Value,
        property_name: &str,
        value: &Value,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        self.validator
            .validate_property_value(object, property_name, value, groups)
    }

    /// `$this->metadata`, to change it.
    pub fn metadata(&self) -> std::sync::RwLockWriteGuard<'_, ClassMetadata> {
        self.metadata.write()
    }

    /// `$this->referenceMetadata`, to change it.
    pub fn reference_metadata(&self) -> std::sync::RwLockWriteGuard<'_, ClassMetadata> {
        self.reference_metadata.write()
    }
}

/// `new Entity()`.
pub fn new_entity() -> Value {
    entity().value(&[]).unwrap_or_default()
}

/// `new Reference()`.
pub fn new_reference() -> Value {
    reference().value(&[]).unwrap_or_default()
}

/// `$object->$name = $value`.
pub fn set(object: &Value, name: &str, value: Value) {
    if let Value::Object(object) = object {
        engine::write_property(object, name, value).ok();
    }
}

/// `$object->$method(...$args)`.
pub fn call(object: &Value, method: &str, args: &[Value]) -> Value {
    match object {
        Value::Object(object) => engine::call(object, method, args).unwrap_or_default(),
        _ => Value::Null,
    }
}

/// `new \ArrayIterator($array)`.
pub fn array_iterator(array: PhpArray) -> Value {
    Value::new_object(ArrayIterator::new(array))
}

/// `['key' => $value]` and other arrays: entries as given.
pub fn array<const N: usize>(entries: [(&str, Value); N]) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    Value::Array(array)
}

/// `[2 => $value]`.
pub fn int_keyed(key: i64, value: Value) -> Value {
    let mut array = PhpArray::new();
    array.insert(key, value);
    Value::Array(array)
}

/// `$groups`: one group.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the validator's `$groups` argument is nullable"
)]
pub fn group(name: &str) -> Option<Groups> {
    Some(Groups::from(name))
}

/// A list of groups.
pub fn groups(names: &[&str]) -> Vec<String> {
    names.iter().map(|g| (*g).to_owned()).collect()
}

/// `new Callback(callback: $callback, groups: $groups)`.
pub fn callback_in(callback: CallbackTarget, groups_list: &[&str]) -> ConstraintRef {
    shared(Callback::new(
        callback,
        Common {
            groups: Some(groups(groups_list)),
            ..Common::default()
        },
    ))
}

/// `new Callback($callback)`.
pub fn callback(callback: CallbackTarget) -> ConstraintRef {
    shared(Callback::new(callback, Common::default()))
}

/// `$context->addViolation('Message %param%', ['%param%' => 'value'])`.
pub fn add_message(context: &mut ExecutionContext) -> Result<(), Error> {
    let mut parameters = PhpArray::new();
    parameters.insert("%param%", Value::string("value"));
    context.add_violation("Message %param%", parameters)
}

/// A callback that adds the test message.
pub fn message_callback() -> CallbackTarget {
    CallbackTarget::closure(|_, context, _| add_message(context))
}

/// `static function () {}`.
pub fn noop() -> CallbackTarget {
    CallbackTarget::closure(|_, _, _| Ok(()))
}

/// `new Valid()`.
pub fn valid() -> ConstraintRef {
    shared(Valid::default())
}

/// `new Valid(traverse: $traverse)`.
pub fn valid_traverse(traverse: bool) -> ConstraintRef {
    shared(Valid::new(Common::default(), Some(traverse)))
}

/// `assertSame($a, $b)` for metadata: the same object.
pub fn same_metadata(a: Option<&MetadataRef>, b: &MetadataRef) -> bool {
    a.is_some_and(|a| std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b)))
}

/// What a callback checks in the context.
pub struct Node {
    pub class: Option<String>,
    pub property: Option<&'static str>,
    pub path: &'static str,
    pub group: &'static str,
    /// The expected metadata, read when the callback runs.
    pub metadata: Option<Arc<dyn Fn() -> MetadataRef + Send + Sync>>,
    pub root: Value,
    pub value: Value,
}

/// A callback that checks the context against `node` and adds the test
/// message.
pub fn asserting(node: Node) -> CallbackTarget {
    CallbackTarget::closure(move |value, context, _| {
        assert_eq!(context.get_class_name(), node.class.as_deref());
        assert_eq!(context.get_property_name(), node.property);
        assert_eq!(context.get_property_path(""), node.path);
        assert_eq!(context.get_group(), Some(node.group));
        if let Some(metadata) = &node.metadata {
            assert!(same_metadata(context.get_metadata(), &metadata()));
        }
        assert!(context.get_root().identical(&node.root));
        assert!(context.get_value()?.identical(&node.value));
        assert!(value.identical(&node.value));

        add_message(context)
    })
}

/// The one violation the asserting callbacks add.
pub fn assert_message(
    violations: &ConstraintViolationList,
    path: &str,
    root: &Value,
    invalid_value: &Value,
) {
    assert_eq!(violations.count(), 1);
    let Some(violation) = violations.iter().next() else {
        return;
    };
    assert_eq!(
        violation.get_message().to_php_string(),
        php2rs_compatibility_tools::value::PhpString::from("Message value")
    );
    assert_eq!(
        violation.get_message_template(),
        php2rs_compatibility_tools::value::PhpString::from("Message %param%")
    );
    let mut parameters = PhpArray::new();
    parameters.insert("%param%", Value::string("value"));
    assert_eq!(violation.get_parameters(), &parameters);
    assert_eq!(violation.get_property_path(), path);
    assert!(violation.get_root().identical(root));
    assert!(violation.get_invalid_value().identical(invalid_value));
    assert_eq!(violation.get_plural(), None);
    assert_eq!(violation.get_code(), None);
}

/// The class metadata as metadata.
pub fn as_metadata(
    metadata: &Arc<SharedClassMetadata>,
) -> Arc<dyn Fn() -> MetadataRef + Send + Sync> {
    let metadata = metadata.clone();
    Arc::new(move || metadata.clone() as MetadataRef)
}

/// The first property metadata of `property`, read when called.
pub fn property_metadata(
    metadata: &Arc<SharedClassMetadata>,
    property: &'static str,
) -> Arc<dyn Fn() -> MetadataRef + Send + Sync> {
    let metadata = metadata.clone();
    Arc::new(move || {
        let members = metadata.read().get_property_metadata_refs(property);
        members.into_iter().next().map_or_else(
            || Arc::new(ClassMetadata::new("none")) as MetadataRef,
            |m| m as MetadataRef,
        )
    })
}

/// `getConstraintMethods()`: `addPropertyConstraint` and
/// `addGetterConstraint`.
/// `addPropertyConstraint` or `addGetterConstraint`.
pub type ConstraintMethod = fn(&mut ClassMetadata, &str, ConstraintRef) -> Result<(), Error>;

pub fn constraint_methods() -> [ConstraintMethod; 2] {
    [
        |metadata, property, constraint| {
            metadata
                .add_property_constraint(property, constraint)
                .map(drop)
        },
        |metadata, property, constraint| {
            metadata
                .add_getter_constraint(property, constraint)
                .map(drop)
        },
    ]
}
