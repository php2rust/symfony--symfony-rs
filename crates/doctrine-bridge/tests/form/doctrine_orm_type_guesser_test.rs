//! Port of Symfony\Bridge\Doctrine\Tests\Form\DoctrineOrmTypeGuesserTest.
//!
//! The ORM `ClassMetadata` of the tests (mocks, and real metadata with a
//! many-to-one association) is a [`Metadata`] stand-in through
//! `DoctrineOrmTypeGuesser::with_metadata`; the real metadata's
//! `GuessedMetadata` methods only forward to the ORM's.
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/DoctrineOrmTypeGuesserTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_doctrine_bridge::form::doctrine_orm_type_guesser::{
    DoctrineOrmTypeGuesser, GuessedMetadata,
};
use php2rust_doctrine_orm::mapping::class_metadata::ClassMetadata;
use rstest::rstest;
use symfony_form::form_type_guesser_interface::FormTypeGuesserInterface;
use symfony_form::guess::{Guess, HIGH_CONFIDENCE, MEDIUM_CONFIDENCE};

use crate::mocks::{MockRepository, StubObjectManager, StubRegistry};

const CORE: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\";

/// The class metadata of a test.
#[derive(Default)]
struct Metadata {
    type_of_field: Option<String>,
    has_field_mapping: bool,
    nullable: Option<bool>,
    /// A many-to-one association with one join column of this
    /// `nullable` (`None`: not set).
    #[expect(
        clippy::option_option,
        reason = "not set, or nullable set to null or a bool"
    )]
    single_join_column: Option<Option<bool>>,
    get_type_of_field_calls: AtomicUsize,
    is_nullable_calls: AtomicUsize,
    is_association_with_single_join_column_calls: AtomicUsize,
}

impl GuessedMetadata for Metadata {
    fn has_association(&self, _property: &str) -> bool {
        self.single_join_column.is_some()
    }

    fn is_collection_valued_association(&self, _property: &str) -> bool {
        false
    }

    fn association_target_entity(&self, _property: &str) -> Result<String, Thrown> {
        Ok("Acme\\Entity\\Bar".to_owned())
    }

    fn get_type_of_field(&self, _property: &str) -> Option<String> {
        self.get_type_of_field_calls.fetch_add(1, Ordering::SeqCst);
        self.type_of_field.clone()
    }

    fn has_field_mapping(&self, _property: &str) -> bool {
        self.has_field_mapping
    }

    fn is_nullable(&self, _property: &str) -> Result<bool, Thrown> {
        self.is_nullable_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.nullable.unwrap_or(false))
    }

    fn is_association_with_single_join_column(&self, _property: &str) -> bool {
        self.is_association_with_single_join_column_calls
            .fetch_add(1, Ordering::SeqCst);
        self.single_join_column.is_some()
    }

    fn first_join_column_nullable(&self, _property: &str) -> Result<Option<bool>, Thrown> {
        Ok(self.single_join_column.flatten())
    }

    fn field_length(&self, _property: &str) -> Result<Option<i64>, Thrown> {
        Ok(None)
    }
}

/// `getGuesser($classMetadata)`: the manager's `getClassMetadata('TestEntity')`
/// is expected once, the registry's `getManagers()` once.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the metadata moves into the stub manager"
)]
fn with_guesser(class_metadata: Arc<Metadata>, test: impl FnOnce(&DoctrineOrmTypeGuesser)) {
    let em = Arc::new(StubObjectManager {
        repository: Arc::new(MockRepository::default()),
        metadata: Arc::new(ClassMetadata::new("TestEntity", None, None)),
    });
    let registry = Arc::new(StubRegistry {
        managers: vec![("0".to_owned(), em as _)],
        ..StubRegistry::default()
    });
    let calls = Arc::new(AtomicUsize::new(0));
    let recorded = Arc::clone(&calls);
    let metadata = Arc::clone(&class_metadata);
    let guesser = DoctrineOrmTypeGuesser::with_metadata(
        Arc::clone(&registry) as _,
        Arc::new(move |_em, class| {
            assert_eq!("TestEntity", class);
            recorded.fetch_add(1, Ordering::SeqCst);
            Ok(Arc::clone(&metadata) as Arc<dyn GuessedMetadata>)
        }),
    );
    test(&guesser);
    assert_eq!(1, calls.load(Ordering::SeqCst));
    assert_eq!(1, registry.get_managers_calls());
}

#[rstest]
#[case::date_immutable("date_immutable", "DateType", php_array!["input" => "datetime_immutable"])]
#[case::date("date", "DateType", PhpArray::new())]
#[case::time_immutable("time_immutable", "TimeType", php_array!["input" => "datetime_immutable"])]
#[case::time("time", "TimeType", PhpArray::new())]
#[case::datetime_immutable("datetime_immutable", "DateTimeType", php_array!["input" => "datetime_immutable"])]
#[case::datetimetz_immutable("datetimetz_immutable", "DateTimeType", php_array!["input" => "datetime_immutable"])]
#[case::datetime("datetime", "DateTimeType", PhpArray::new())]
#[case::datetimetz("datetimetz", "DateTimeType", PhpArray::new())]
#[case::date_point("date_point", "DateTimeType", php_array!["input" => "date_point"])]
#[case::day_point("day_point", "DateType", php_array!["input" => "date_point"])]
#[case::time_point("time_point", "TimeType", php_array!["input" => "date_point"])]
fn testTypeGuesser(#[case] r#type: &str, #[case] expected_type: &str, #[case] options: PhpArray) {
    let class_metadata = Arc::new(Metadata {
        type_of_field: Some(r#type.to_owned()),
        ..Metadata::default()
    });
    let metadata = Arc::clone(&class_metadata);
    with_guesser(class_metadata, |guesser| {
        let guess = guesser.guess_type("TestEntity", "field").unwrap().unwrap();
        assert_eq!(format!("{CORE}{expected_type}"), guess.get_type());
        assert_eq!(&options, guess.get_options());
        assert_eq!(HIGH_CONFIDENCE, guess.get_confidence());
    });
    assert_eq!(1, metadata.get_type_of_field_calls.load(Ordering::SeqCst));
}

/// `assertEquals(new ValueGuess($value, $confidence), $guess)`.
fn assert_required(guesser: &DoctrineOrmTypeGuesser, value: bool, confidence: i64) {
    let guess = guesser
        .guess_required("TestEntity", "field")
        .unwrap()
        .unwrap();
    assert!(guess.get_value().identical(&Value::Bool(value)));
    assert_eq!(confidence, guess.get_confidence());
}

#[test]
fn testRequiredGuesserSimpleFieldNotNullable() {
    let class_metadata = Arc::new(Metadata {
        has_field_mapping: true,
        nullable: Some(false),
        ..Metadata::default()
    });
    let metadata = Arc::clone(&class_metadata);
    with_guesser(class_metadata, |guesser| {
        assert_required(guesser, true, HIGH_CONFIDENCE);
    });
    assert_eq!(1, metadata.is_nullable_calls.load(Ordering::SeqCst));
}

#[test]
fn testRequiredGuesserSimpleFieldNullable() {
    let class_metadata = Arc::new(Metadata {
        has_field_mapping: true,
        nullable: Some(true),
        ..Metadata::default()
    });
    let metadata = Arc::clone(&class_metadata);
    with_guesser(class_metadata, |guesser| {
        assert_required(guesser, false, MEDIUM_CONFIDENCE);
    });
    assert_eq!(1, metadata.is_nullable_calls.load(Ordering::SeqCst));
}

/// A many-to-one association `field` with one join column.
fn required_one_to_one(nullable: Option<bool>, required: bool) {
    let class_metadata = Arc::new(Metadata {
        single_join_column: Some(nullable),
        ..Metadata::default()
    });
    with_guesser(class_metadata, |guesser| {
        assert_required(guesser, required, HIGH_CONFIDENCE);
    });
}

#[test]
fn testRequiredGuesserOneToOneNullable() {
    required_one_to_one(None, false);
}

#[test]
fn testRequiredGuesserOneToOneExplicitNullable() {
    required_one_to_one(Some(true), false);
}

#[test]
fn testRequiredGuesserOneToOneNotNullable() {
    required_one_to_one(Some(false), true);
}

#[test]
fn testRequiredGuesserOneToMany() {
    let class_metadata = Arc::new(Metadata::default());
    let metadata = Arc::clone(&class_metadata);
    with_guesser(class_metadata, |guesser| {
        assert!(
            guesser
                .guess_required("TestEntity", "field")
                .unwrap()
                .is_none()
        );
    });
    assert_eq!(
        1,
        metadata
            .is_association_with_single_join_column_calls
            .load(Ordering::SeqCst)
    );
}
