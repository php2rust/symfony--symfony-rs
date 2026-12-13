//! Port of Symfony\Bridge\Doctrine\Tests\Form\ChoiceList\ORMQueryBuilderLoaderTest.
//!
//! Upstream mocks the builder's `getQuery()` and checks the one
//! `setParameter()` call; here a [`RecordingQuery`] stands in for the
//! query through `OrmQueryBuilderLoader::with_get_query`. `testFilterUid`
//! and `testUidThrowProperException` need symfony/uid's Doctrine types
//! (not ported): they stay pending.
//!
//! Upstream: symfony/doctrine-bridge Tests/Form/ChoiceList/ORMQueryBuilderLoaderTest.php

use std::sync::{Arc, Mutex};

use php_value::{PhpArray, Thrown, Value, php_array};
use php2rust_doctrine_dbal::ArrayParameterType;
use php2rust_doctrine_orm::entity_manager_interface::EntityManagerInterface;
use php2rust_doctrine_orm::query_builder::QueryBuilder;
use rstest::rstest;
use symfony_doctrine_bridge::form::choice_list::{
    EntityLoaderInterface, EntityQuery, OrmQueryBuilderLoader,
};

use crate::doctrine_test_helper::{FIXTURES, create_test_entity_manager};

type SetParameterCall = (String, PhpArray, ArrayParameterType);

/// The recorded calls of the mocked query and builder.
#[derive(Default)]
struct Calls {
    get_query: usize,
    set_parameter: Vec<SetParameterCall>,
}

/// The mocked query: `getResult()` gives `[]`.
struct RecordingQuery(Arc<Mutex<Calls>>);

impl EntityQuery for RecordingQuery {
    fn set_parameter(
        &self,
        key: &str,
        value: PhpArray,
        r#type: ArrayParameterType,
    ) -> Result<(), Thrown> {
        self.0
            .lock()
            .unwrap()
            .set_parameter
            .push((key.to_owned(), value, r#type));
        Ok(())
    }

    fn execute(&self) -> Result<Value, Thrown> {
        Ok(Value::from(PhpArray::new()))
    }

    fn get_result(&self) -> Result<Value, Thrown> {
        Ok(Value::from(PhpArray::new()))
    }
}

/// `$qb->select('e')->from($classname, 'e')` on a mocked builder, and the
/// loader over it.
fn loader(class: &str) -> (OrmQueryBuilderLoader, Arc<Mutex<Calls>>) {
    let em: Arc<dyn EntityManagerInterface> = create_test_entity_manager(None);
    let class = class.to_owned();
    let calls = Arc::new(Mutex::new(Calls::default()));
    let recorded = Arc::clone(&calls);
    let loader = OrmQueryBuilderLoader::with_get_query(
        Arc::new(move || {
            let mut qb: QueryBuilder = em.create_query_builder();
            qb.select(vec![Value::from("e")])?.from(&class, "e", None)?;
            Ok(qb)
        }),
        Arc::new(move |_qb: &QueryBuilder| {
            recorded.lock().unwrap().get_query += 1;
            Ok(Box::new(RecordingQuery(Arc::clone(&recorded))) as Box<dyn EntityQuery>)
        }),
    );
    (loader, calls)
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the cases build the values inline"
)]
fn check(class: &str, identifier: &str, values: PhpArray, expected: SetParameterCall) {
    let (loader, calls) = loader(class);
    loader.get_entities_by_ids(identifier, &values).unwrap();
    let calls = calls.lock().unwrap();
    assert_eq!(1, calls.get_query);
    assert_eq!(vec![expected], calls.set_parameter);
}

/// `checkIdentifierType($classname, $expectedType)`.
fn check_identifier_type(classname: &str, expected_type: ArrayParameterType) {
    check(
        &format!("{FIXTURES}{classname}"),
        "id",
        php_array![1, 2],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            php_array![1, 2],
            expected_type,
        ),
    );
}

#[test]
fn testIdentifierTypeIsStringArray() {
    check_identifier_type("SingleStringIdEntity", ArrayParameterType::String);
}

#[test]
fn testIdentifierTypeIsIntegerArray() {
    check_identifier_type("SingleIntIdEntity", ArrayParameterType::Integer);
}

#[test]
fn testFilterNonIntegerValues() {
    check(
        &format!("{FIXTURES}SingleIntIdEntity"),
        "id",
        php_array![1, "", 2, 3, "foo", "9223372036854775808"],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            php_array![1, 2, 3, "9223372036854775808"],
            ArrayParameterType::Integer,
        ),
    );
}

#[rstest]
#[case::GuidIdEntity("GuidIdEntity")]
#[case::UuidIdEntity("UuidIdEntity")]
fn testFilterEmptyUuids(#[case] entity_class: &str) {
    check(
        &format!("{FIXTURES}{entity_class}"),
        "id",
        php_array![
            "71c5fd46-3f16-4abb-bad7-90ac1e654a2d",
            "",
            "b98e8e11-2897-44df-ad24-d2627eb7f499"
        ],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id".to_owned(),
            php_array![
                "71c5fd46-3f16-4abb-bad7-90ac1e654a2d",
                "b98e8e11-2897-44df-ad24-d2627eb7f499"
            ],
            ArrayParameterType::String,
        ),
    );
}

#[test]
fn testEmbeddedIdentifierName() {
    check(
        &format!("{FIXTURES}EmbeddedIdentifierEntity"),
        "id.value",
        php_array![1, "", 2, 3, "foo"],
        (
            "ORMQueryBuilderLoader_getEntitiesByIds_id_value".to_owned(),
            php_array![1, 2, 3],
            ArrayParameterType::Integer,
        ),
    );
}
