//! Port of Symfony\Bridge\Doctrine\Tests\Validator\Constraints\EntityExistsValidatorTest.
//!
//! These tests need the bridge's `uuid` DBAL type, so they are in the
//! `uid` test binary. `createValidator()` is a `fn` pointer here, so the
//! registry it takes is the test thread's (`REGISTRY`).
//! `SingleIntIdEntityRepository::$result` is the test thread's `RESULT`,
//! and its `findByCustom()` is a registered repository method.
//!
//! Upstream: symfony/doctrine-bridge Tests/Validator/Constraints/EntityExistsValidatorTest.php

use std::cell::RefCell;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::validator::constraints::{
    EntityExists, EntityExistsOptions, EntityExistsValidator,
};
use php2rust_doctrine_orm::entity_manager::EntityManager;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::entity_repository::{EntityRepository, register_repository_method};
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_orm::tools::SchemaTool;
use php2rust_doctrine_persistence::{ManagerRegistry, ObjectManager, ObjectRepository};
use rstest::{fixture, rstest};
use symfony_uid::Uuid;
use symfony_uid::value::{Uid, UidValue};
use symfony_validator::constraint_validator_factory::ConstraintValidatorRef;
use symfony_validator::exception::Error;
use symfony_validator::test::ConstraintValidatorTestCase;

use crate::doctrine_test_helper::{FIXTURES, create_test_entity_manager, fixture};
use crate::mocks::{StubObjectManager, StubRegistry, driver_exception};
use crate::register_uid_types;

thread_local! {
    /// `$this->registry`.
    static REGISTRY: RefCell<Option<Arc<dyn ManagerRegistry>>> = const { RefCell::new(None) };
    /// `SingleIntIdEntityRepository::$result`.
    static RESULT: RefCell<Value> = const { RefCell::new(Value::Null) };
}

const UUID: &str = "ec562e21-1fc8-4e55-8de7-a42389ac75c5";

fn class(short: &str) -> String {
    format!("{FIXTURES}{short}")
}

/// `createValidator()`.
fn create_validator() -> ConstraintValidatorRef {
    let registry = REGISTRY.with(|registry| registry.borrow().clone()).unwrap();
    Arc::new(EntityExistsValidator::new(registry))
}

/// `SingleIntIdEntityRepository::findByCustom()`: `$this->result`.
fn find_by_custom(
    _repository: &EntityRepository,
    _arguments: Vec<Value>,
) -> std::pin::Pin<Box<dyn Future<Output = Result<Value, Thrown>> + Send + '_>> {
    let result = RESULT.with(|result| result.borrow().clone());
    Box::pin(async move { Ok(result) })
}

struct Case {
    em: Arc<EntityManager>,
    test: ConstraintValidatorTestCase,
}

/// `setUp()`.
#[fixture]
fn case() -> Case {
    static REGISTER: Once = Once::new();
    register_uid_types();
    REGISTER.call_once(|| {
        register_repository_method(
            &class("SingleIntIdEntityRepository"),
            "findByCustom",
            find_by_custom,
        );
    });
    let em = create_test_entity_manager(None);
    set_registry(registry(Some(&em), Some(&em)));
    let classes: Vec<_> = [
        "SingleIntIdEntity",
        "CompositeIntIdEntity",
        "UserUuidNameEntity",
        "UuidIdEntity",
        "AssociationEntity",
    ]
    .iter()
    .map(|short| em.get_class_metadata(&class(short)).unwrap())
    .collect();
    let tool = SchemaTool::new(&(Arc::clone(&em) as Arc<dyn EntityManagerInterface>));
    run_now(tool.create_schema(&classes)).unwrap();
    Case {
        em,
        test: ConstraintValidatorTestCase::new(create_validator),
    }
}

/// `createRegistryMock(...)`: `getManager()` gives `em` (or throws an
/// `InvalidArgumentException`), `getManagerForClass()` gives
/// `manager_for_class`.
fn registry(
    em: Option<&Arc<EntityManager>>,
    manager_for_class: Option<&Arc<EntityManager>>,
) -> StubRegistry {
    let manager = |em: &Arc<EntityManager>| -> Arc<dyn ObjectManager> { em.clone() };
    StubRegistry {
        managers: em.map_or_else(Vec::new, |em| vec![("default".to_owned(), manager(em))]),
        manager_for_class: manager_for_class.map(manager),
        ..StubRegistry::default()
    }
}

/// `$this->registry = $registry`; the next `createValidator()` takes it.
fn set_registry(registry: StubRegistry) {
    REGISTRY.with(|current| *current.borrow_mut() = Some(Arc::new(registry)));
}

impl Case {
    /// `$this->validator = $this->createValidator()` with `registry`.
    fn with_registry(&mut self, registry: StubRegistry) {
        set_registry(registry);
        self.test.validator = create_validator();
    }

    fn persist(&self, entities: &[&Object]) {
        for entity in entities {
            self.em.persist(entity).unwrap();
        }
        run_now(self.em.flush()).unwrap();
    }

    /// `new SingleIntIdEntity(1, 'Foo')`, persisted.
    fn persist_single(&self) {
        self.persist(&[&single()]);
    }

    /// A `SingleIntIdEntity` and an `AssociationEntity` that has it.
    fn persist_association(&self) {
        let single = single();
        let association = fixture(
            "AssociationEntity",
            &[("single", Value::Object(Arc::clone(&single)))],
        );
        self.persist(&[&single, &association]);
    }

    fn validate(&mut self, value: &Value, constraint: &EntityExists) -> Result<(), Error> {
        self.test.validate(value, constraint)
    }

    fn assert_no_violation(&self) {
        self.test.assert_no_violation();
    }

    /// `$this->buildViolation($message)->setParameter('{{ value }}',
    /// $formatted)->setInvalidValue($value)->setCode($code)->assertRaised()`.
    fn assert_violation(&self, message: &str, formatted: &str, value: &Value, code: &str) {
        self.test
            .build_violation(message)
            .set_parameter("{{ value }}", formatted)
            .set_invalid_value(value.clone())
            .set_code(code)
            .assert_raised();
    }
}

/// `new SingleIntIdEntity(1, 'Foo')`.
fn single() -> Object {
    fixture(
        "SingleIntIdEntity",
        &[("id", Value::Int(1)), ("name", Value::from("Foo"))],
    )
}

/// `new EntityExists(entityClass: $short::class, message: 'myMessage',
/// invalidMessage: 'myInvalidMessage', ...$options)`.
fn constraint(short: &str, options: EntityExistsOptions) -> EntityExists {
    EntityExists::new(
        class(short),
        EntityExistsOptions {
            message: Some("myMessage".to_owned()),
            invalid_message: Some("myInvalidMessage".to_owned()),
            ..options
        },
    )
    .unwrap()
}

/// The constraint without other options.
fn exists(short: &str) -> EntityExists {
    constraint(short, EntityExistsOptions::default())
}

/// The constraint with `identifierField: $field`.
fn by_field(short: &str, field: Option<&str>) -> EntityExists {
    constraint(
        short,
        EntityExistsOptions {
            identifier_field: field.map(str::to_owned),
            ..EntityExistsOptions::default()
        },
    )
}

/// The constraint on `SingleIntIdEntity` with `repositoryMethod: $method`.
fn by_method(method: &str) -> EntityExists {
    constraint(
        "SingleIntIdEntity",
        EntityExistsOptions {
            repository_method: Some(method.to_owned()),
            ..EntityExistsOptions::default()
        },
    )
}

/// The exception's class and message.
#[track_caller]
fn assert_definition_error(result: Result<(), Error>, message: &str) {
    let error = result.expect_err("a ConstraintDefinitionException");
    assert!(
        error.is_a("Symfony\\Component\\Validator\\Exception\\ConstraintDefinitionException")
            && error.message.contains(message),
        "{error:?}"
    );
}

#[rstest]
fn testValidateSkipsNull(mut case: Case) {
    case.validate(&Value::Null, &exists("SingleIntIdEntity"))
        .unwrap();

    case.assert_no_violation();
}

#[rstest]
fn testValidateSkipsEmptyString(mut case: Case) {
    case.validate(&Value::from(""), &exists("SingleIntIdEntity"))
        .unwrap();

    case.assert_no_violation();
}

#[rstest]
fn testValidateExistingEntityBySingleIdentifier(mut case: Case) {
    case.persist_single();

    case.validate(&Value::Int(1), &exists("SingleIntIdEntity"))
        .unwrap();

    case.assert_no_violation();
}

/// `Uuid::fromString(...)`.
fn uuid() -> Value {
    UidValue::value(Uid::Uuid(Uuid::from_string(UUID.as_bytes()).unwrap()))
}

#[rstest]
fn testValidateExistingEntityByUuidIdentifier(mut case: Case) {
    case.persist(&[&fixture(
        "UserUuidNameEntity",
        &[("id", uuid()), ("fullName", Value::from("Foo Bar"))],
    )]);

    case.validate(&Value::from(UUID), &exists("UserUuidNameEntity"))
        .unwrap();

    case.assert_no_violation();
}

#[rstest]
fn testRaiseViolationWhenEntityDoesNotExist(mut case: Case) {
    let value = Value::Int(999);
    case.validate(&value, &exists("SingleIntIdEntity")).unwrap();

    case.assert_violation(
        "myMessage",
        "999",
        &value,
        EntityExists::ENTITY_NOT_FOUND_ERROR,
    );
}

/// `provideInvalidUuidValues()`.
#[rstest]
#[case("abc")]
#[case("random-string")]
#[case("123")]
fn testRaiseInvalidValueViolationWhenValueCannotBeConvertedToTheFieldType(
    mut case: Case,
    #[case] value: &str,
) {
    let invalid = Value::from(value);
    case.validate(&invalid, &exists("UuidIdEntity")).unwrap();

    case.assert_violation(
        "myInvalidMessage",
        &format!("\"{value}\""),
        &invalid,
        EntityExists::INVALID_VALUE_ERROR,
    );
}

#[rstest]
fn testASixteenByteStringIsAValidBinaryUuid(mut case: Case) {
    // 16 byte strings are valid binary uuid input, so this is a not-found, not an invalid value
    let value = Value::from("not-a-valid-uuid");
    case.validate(&value, &exists("UuidIdEntity")).unwrap();

    case.assert_violation(
        "myMessage",
        "\"not-a-valid-uuid\"",
        &value,
        EntityExists::ENTITY_NOT_FOUND_ERROR,
    );
}

#[rstest]
fn testValidateExistingEntityByRealUuidType(mut case: Case) {
    case.persist(&[&fixture("UuidIdEntity", &[("id", uuid())])]);

    case.validate(&Value::from(UUID), &exists("UuidIdEntity"))
        .unwrap();

    case.assert_no_violation();
}

#[rstest]
fn testValidateExistingEntityByAssociation(mut case: Case) {
    case.persist_association();

    case.validate(
        &Value::Int(1),
        &by_field("AssociationEntity", Some("single")),
    )
    .unwrap();

    case.assert_no_violation();
}

#[rstest]
fn testRaiseViolationWhenNoEntityReferencesTheAssociation(mut case: Case) {
    let value = Value::Int(999);
    case.validate(&value, &by_field("AssociationEntity", Some("single")))
        .unwrap();

    case.assert_violation(
        "myMessage",
        "999",
        &value,
        EntityExists::ENTITY_NOT_FOUND_ERROR,
    );
}

/// `provideNegativeIntegerValues()`.
#[rstest]
#[case::negative_int(Value::Int(-1), "-1")]
#[case::another_negative_int(Value::Int(-42), "-42")]
#[case::negative_numeric_string(Value::from("-10"), "\"-10\"")]
fn testRaiseViolationWhenIntegerIdentifierIsNegative(
    mut case: Case,
    #[case] value: Value,
    #[case] formatted: &str,
) {
    case.validate(&value, &exists("SingleIntIdEntity")).unwrap();

    case.assert_violation(
        "myMessage",
        formatted,
        &value,
        EntityExists::ENTITY_NOT_FOUND_ERROR,
    );
}

/// `provideValuesThatReferenceNoEntity()`.
#[rstest]
#[case::trailing_chars("1abc", "\"1abc\"", None)]
#[case::leading_space(" 1", "\" 1\"", None)]
#[case::decimal_string("1.0", "\"1.0\"", None)]
#[case::exponent("1e0", "\"1e0\"", None)]
#[case::float(1.0, "1", None)]
#[case::bool(true, "true", None)]
#[case::list_of_ids(php_array![999, 1], "array", None)]
#[case::list_of_names(php_array!["no such name", "Foo"], "array", Some("name"))]
#[case::association_with_trailing_chars("1abc", "\"1abc\"", Some("single"))]
#[case::list_of_associations(php_array![999, 1], "array", Some("single"))]
fn testRaiseInvalidValueViolationWhenValueReferencesNoEntity(
    mut case: Case,
    #[case] value: impl Into<Value>,
    #[case] formatted: &str,
    #[case] identifier_field: Option<&str>,
) {
    let value = value.into();
    case.persist_association();

    let entity = if identifier_field == Some("single") {
        "AssociationEntity"
    } else {
        "SingleIntIdEntity"
    };
    case.validate(&value, &by_field(entity, identifier_field))
        .unwrap();

    case.assert_violation(
        "myInvalidMessage",
        formatted,
        &value,
        EntityExists::INVALID_VALUE_ERROR,
    );
}

/// `createStub(EntityRepository::class)`: `findOneBy()` throws.
struct RejectingRepository(Thrown);

impl ObjectRepository for RejectingRepository {
    fn find(&self, _: &Value) -> Result<Option<Object>, Thrown> {
        Ok(None)
    }

    fn find_all(&self) -> Result<Vec<Object>, Thrown> {
        Ok(Vec::new())
    }

    fn find_by(
        &self,
        _: &PhpArray,
        _: Option<&PhpArray>,
        _: Option<i64>,
        _: Option<i64>,
    ) -> Result<Vec<Object>, Thrown> {
        Ok(Vec::new())
    }

    fn find_one_by(&self, _: &PhpArray) -> Result<Option<Object>, Thrown> {
        Err(self.0.clone())
    }

    fn get_class_name(&self) -> String {
        class("SingleIntIdEntity")
    }
}

impl Case {
    /// `rejectValues($exception)`: `getClassMetadata()` is the entity
    /// manager's, and the repository's `findOneBy()` throws.
    fn reject_values(&mut self, exception: Thrown) {
        let metadata = ObjectManager::get_class_metadata(&*self.em, &class("SingleIntIdEntity"));
        let manager: Arc<dyn ObjectManager> = Arc::new(StubObjectManager {
            repository: Arc::new(RejectingRepository(exception)),
            metadata: metadata.unwrap(),
        });
        self.with_registry(StubRegistry {
            managers: vec![("default".to_owned(), Arc::clone(&manager))],
            manager_for_class: Some(manager),
            ..StubRegistry::default()
        });
    }
}

#[rstest]
#[case::numeric_value_out_of_range("22003")]
#[case::invalid_text_representation("22P02")]
fn testRaiseInvalidValueViolationWhenTheDatabaseRejectsTheValue(
    mut case: Case,
    #[case] sql_state: &str,
) {
    case.reject_values(driver_exception(sql_state));

    let value = Value::from("4397945181");
    case.validate(&value, &exists("SingleIntIdEntity")).unwrap();

    case.assert_violation(
        "myInvalidMessage",
        "\"4397945181\"",
        &value,
        EntityExists::INVALID_VALUE_ERROR,
    );
}

#[rstest]
fn testRethrowsOtherDriverExceptions(mut case: Case) {
    let exception = driver_exception("42P01");
    case.reject_values(exception.clone());

    let error = case
        .validate(&Value::Int(1), &exists("SingleIntIdEntity"))
        .unwrap_err();

    let expected = Error::php(exception);
    assert_eq!(expected.class, error.class);
    assert_eq!(expected.message, error.message);
}

#[rstest]
fn testValidateExistingEntityByNumericString(mut case: Case) {
    case.persist_single();

    case.validate(&Value::from("1"), &exists("SingleIntIdEntity"))
        .unwrap();

    case.assert_no_violation();
}

#[rstest]
fn testValidateUsingRepositoryMethodReturningObject(mut case: Case) {
    let object = Value::new_object(StdClass::from_array(PhpArray::new()));
    RESULT.with(|result| *result.borrow_mut() = object);

    case.validate(&Value::from("ignored"), &by_method("findByCustom"))
        .unwrap();

    case.assert_no_violation();
}

#[rstest]
fn testRaiseViolationWhenRepositoryMethodReturnsNull(mut case: Case) {
    RESULT.with(|result| *result.borrow_mut() = Value::Null);

    let value = Value::from("unknown");
    case.validate(&value, &by_method("findByCustom")).unwrap();

    case.assert_violation(
        "myMessage",
        "\"unknown\"",
        &value,
        EntityExists::ENTITY_NOT_FOUND_ERROR,
    );
}

#[rstest]
fn testThrowsWhenEntityHasMultipleIdentifiersAndIdentifierFieldIsNotConfigured(mut case: Case) {
    assert_definition_error(
        case.validate(&Value::Int(1), &exists("CompositeIntIdEntity")),
        "Entity \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\CompositeIntIdEntity\" has multiple identifier fields. Use the \"identifierField\" option to specify which one to use.",
    );
}

#[rstest]
fn testThrowsWhenIdentifierFieldDoesNotExist(mut case: Case) {
    assert_definition_error(
        case.validate(
            &Value::from("Foo"),
            &by_field("SingleIntIdEntity", Some("nonExistentField")),
        ),
        "Entity \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleIntIdEntity\" does not have a field named \"nonExistentField\".",
    );
}

#[rstest]
fn testValidateExistingEntityByRegularIdentifierField(mut case: Case) {
    case.persist_single();

    case.validate(
        &Value::from("Foo"),
        &by_field("SingleIntIdEntity", Some("name")),
    )
    .unwrap();

    case.assert_no_violation();
}

#[rstest]
fn testThrowsWhenRepositoryMethodDoesNotExist(mut case: Case) {
    assert_definition_error(
        case.validate(&Value::from("ignored"), &by_method("nonExistentMethod")),
        "Repository for class \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleIntIdEntity\" does not have method \"nonExistentMethod\".",
    );
}

#[rstest]
fn testThrowsWhenObjectManagerDoesNotExist(mut case: Case) {
    let registry = registry(None, Some(&case.em));
    case.with_registry(registry);

    let constraint = constraint(
        "SingleIntIdEntity",
        EntityExistsOptions {
            em: Some("missing".to_owned()),
            ..EntityExistsOptions::default()
        },
    );
    assert_definition_error(
        case.validate(&Value::Int(1), &constraint),
        "Object manager \"missing\" does not exist.",
    );
}

#[rstest]
fn testThrowsWhenManagerForClassCannotBeResolved(mut case: Case) {
    let registry = registry(Some(&case.em), None);
    case.with_registry(registry);

    assert_definition_error(
        case.validate(&Value::Int(1), &exists("SingleIntIdEntity")),
        "Unable to find the object manager associated with an entity of class \"Symfony\\Bridge\\Doctrine\\Tests\\Fixtures\\SingleIntIdEntity\".",
    );
}
