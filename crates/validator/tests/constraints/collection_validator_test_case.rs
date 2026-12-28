//! Port of CollectionValidatorTestCase.php: the tests each
//! `CollectionValidator*Test` runs on its own kind of data
//! (`prepareTestData()`), and the `CustomArrayObject` fixture.
//!
//! Upstream: symfony/validator Tests/Constraints/CollectionValidatorTestCase.php Tests/Fixtures/CustomArrayObject.php

use std::slice;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::collection::{
    Collection, CollectionOptions, CollectionValidator, Field,
};
use php2rs_rustfony_validator::constraints::composite::list;
use php2rs_rustfony_validator::constraints::existence::{Optional, Required};
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::range::{Range, RangeOptions};
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;
use php2rs_rustfony_validator::validator::Constraints;

use crate::common::TestResult;

/// `prepareTestData($contents)`.
pub type Prepare = fn(PhpArray) -> Value;

/// `CollectionValidatorArrayTest::prepareTestData()`.
pub fn array(contents: PhpArray) -> Value {
    Value::Array(contents)
}

/// `CollectionValidatorArrayObjectTest::prepareTestData()`.
pub fn array_object(contents: PhpArray) -> Value {
    Value::new_object(ArrayObject::new(contents))
}

/// `CollectionValidatorCustomArrayObjectTest::prepareTestData()`.
pub fn custom_array_object(contents: PhpArray) -> Value {
    Value::new_object(CustomArrayObject(Mutex::new(contents)))
}

/// `Tests/Fixtures/CustomArrayObject.php`: `\ArrayAccess`,
/// `\IteratorAggregate` and `\Countable` over a private array.
#[derive(Debug)]
pub struct CustomArrayObject(Mutex<PhpArray>);

impl CustomArrayObject {
    fn array(&self) -> PhpArray {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PhpObject for CustomArrayObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Validator\\Tests\\Fixtures\\CustomArrayObject"
    }

    /// `(array) $object`: the private `$array`.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        properties.insert(
            format!("\0{}\0array", self.class()).as_str(),
            Value::Array(self.array()),
        );
        properties
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            self.class(),
            "ArrayAccess",
            "IteratorAggregate",
            "Traversable",
            "Countable",
        ]
        .iter()
        .any(|name| name.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    /// `array_key_exists($offset, $this->array)`.
    fn offset_exists(&self, offset: &Value) -> Option<Result<bool, Thrown>> {
        Some(Ok(
            Key::from_value(offset).is_some_and(|key| self.array().get(&key).is_some())
        ))
    }

    /// `$this->array[$offset]`.
    fn offset_get(&self, offset: &Value) -> Option<Result<Value, Thrown>> {
        let array = self.array();
        Some(Ok(Key::from_value(offset)
            .and_then(|key| array.get(&key).cloned())
            .unwrap_or_default()))
    }

    /// `new \ArrayIterator($this->array)`.
    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok(self
            .array()
            .iter()
            .map(|(key, value)| (Value::from(key.clone()), value.clone()))
            .collect()))
    }

    fn php_count(&self) -> Option<Result<i64, Thrown>> {
        Some(Ok(i64::try_from(self.array().len()).unwrap_or(i64::MAX)))
    }
}

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(CollectionValidator))
}

/// `new Range(min: $min)`.
fn range(min: i64) -> ConstraintRef {
    match Range::new(RangeOptions {
        min: Value::Int(min),
        ..RangeOptions::default()
    }) {
        Ok(range) => Arc::new(range),
        Err(error) => panic!("{error:?}"),
    }
}

fn not_null() -> ConstraintRef {
    Arc::new(NotNull::new(None, Common::default()))
}

fn collection(fields: Vec<(&str, Field)>, options: CollectionOptions) -> Collection {
    let fields = fields
        .into_iter()
        .map(|(name, field)| (Key::from(name), field))
        .collect();
    match Collection::new(Some(fields), options) {
        Ok(collection) => collection,
        Err(error) => panic!("{error:?}"),
    }
}

fn fields(fields: Vec<(&str, Field)>) -> Collection {
    collection(fields, CollectionOptions::default())
}

fn contents(pairs: &[(&str, Value)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in pairs {
        array.insert(*key, value.clone());
    }
    array
}

fn optional(constraints: &[ConstraintRef]) -> ConstraintRef {
    match Optional::new(list(constraints.iter().cloned()), Common::default()) {
        Ok(optional) => Arc::new(optional),
        Err(error) => panic!("{error:?}"),
    }
}

fn required(constraints: &[ConstraintRef]) -> ConstraintRef {
    match Required::new(list(constraints.iter().cloned()), Common::default()) {
        Ok(required) => Arc::new(required),
        Err(error) => panic!("{error:?}"),
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a given optional argument")]
fn message(text: &str) -> Option<String> {
    Some(text.to_owned())
}

pub fn null_is_valid(_prepare: Prepare) -> TestResult {
    let mut test = test_case();
    test.validate(&Value::Null, &fields(vec![("foo", range(4).into())]))?;
    test.assert_no_violation();
    Ok(())
}

pub fn fields_as_default_option(prepare: Prepare) -> TestResult {
    let constraint = range(4);
    let data = prepare(contents(&[("foo", Value::from("foobar"))]));
    let mut test = test_case();
    test.expect_validate_value_at(
        0,
        "[foo]",
        Value::from("foobar"),
        Constraints::List(vec![constraint.clone()]),
        None,
    );
    test.validate(&data, &fields(vec![("foo", constraint.into())]))?;
    test.assert_no_violation();
    Ok(())
}

pub fn throws_exception_if_not_traversable(_prepare: Prepare) {
    let mut test = test_case();
    let result = test.validate(
        &Value::from("foobar"),
        &fields(vec![("foo", range(4).into())]),
    );
    assert!(matches!(
        result,
        Err(ref error) if matches!(error.class, Class::UnexpectedValue(_))
    ));
}

fn foo_3_bar_5() -> [(&'static str, Value); 2] {
    [("foo", Value::Int(3)), ("bar", Value::Int(5))]
}

fn walk(prepare: Prepare, constraints: &[ConstraintRef], field: impl Fn() -> Field) -> TestResult {
    let mut test = test_case();
    for (i, (key, value)) in (0..).zip(foo_3_bar_5()) {
        test.expect_validate_value_at(
            i,
            &format!("[{key}]"),
            value,
            Constraints::List(constraints.to_vec()),
            None,
        );
    }
    let data = prepare(contents(&foo_3_bar_5()));
    test.validate(&data, &fields(vec![("foo", field()), ("bar", field())]))?;
    test.assert_no_violation();
    Ok(())
}

pub fn walk_single_constraint(prepare: Prepare) -> TestResult {
    let constraint = range(4);
    walk(prepare, slice::from_ref(&constraint), || {
        constraint.clone().into()
    })
}

pub fn walk_multiple_constraints(prepare: Prepare) -> TestResult {
    let constraints = vec![range(4), not_null()];
    walk(prepare, &constraints, || constraints.clone().into())
}

fn assert_no_such_field(test: &ConstraintValidatorTestCase) {
    test.build_violation("myMessage")
        .set_parameter("{{ field }}", "\"baz\"")
        .at_path("property.path[baz]")
        .set_invalid_value(6)
        .set_code(Collection::NO_SUCH_FIELD_ERROR)
        .assert_raised();
}

pub fn extra_fields_disallowed(prepare: Prepare) -> TestResult {
    let constraint = range(4);
    let data = prepare(contents(&[("foo", Value::Int(5)), ("baz", Value::Int(6))]));
    let mut test = test_case();
    test.expect_validate_value_at(
        0,
        "[foo]",
        Value::Int(5),
        Constraints::List(vec![constraint.clone()]),
        None,
    );
    test.validate(
        &data,
        &collection(
            vec![("foo", constraint.into())],
            CollectionOptions {
                extra_fields_message: message("myMessage"),
                ..CollectionOptions::default()
            },
        ),
    )?;
    assert_no_such_field(&test);
    Ok(())
}

pub fn extra_fields_disallowed_with_optional_values(prepare: Prepare) -> TestResult {
    let data = prepare(contents(&[("baz", Value::Int(6))]));
    let mut test = test_case();
    test.validate(
        &data,
        &collection(
            vec![("foo", optional(&[]).into())],
            CollectionOptions {
                extra_fields_message: message("myMessage"),
                ..CollectionOptions::default()
            },
        ),
    )?;
    assert_no_such_field(&test);
    Ok(())
}

/// Validates `data` (`foo` is `value`) against `foo: $constraint` with
/// `options`, expecting `foo` to be validated.
fn assert_foo_validated(
    prepare: Prepare,
    data: &[(&str, Value)],
    options: CollectionOptions,
) -> TestResult {
    let constraint = range(4);
    let data_value = prepare(contents(data));
    let mut test = test_case();
    test.expect_validate_value_at(
        0,
        "[foo]",
        data[0].1.clone(),
        Constraints::List(vec![constraint.clone()]),
        None,
    );
    test.validate(
        &data_value,
        &collection(vec![("foo", constraint.into())], options),
    )?;
    test.assert_no_violation();
    Ok(())
}

pub fn null_not_considered_extra_field(prepare: Prepare) -> TestResult {
    assert_foo_validated(
        prepare,
        &[("foo", Value::Null)],
        CollectionOptions::default(),
    )
}

pub fn extra_fields_allowed(prepare: Prepare) -> TestResult {
    assert_foo_validated(
        prepare,
        &[("foo", Value::Int(5)), ("bar", Value::Int(6))],
        CollectionOptions {
            allow_extra_fields: Some(true),
            ..CollectionOptions::default()
        },
    )
}

fn assert_missing_foo(prepare: Prepare, field: ConstraintRef) -> TestResult {
    let data = prepare(PhpArray::new());
    let mut test = test_case();
    test.validate(
        &data,
        &collection(
            vec![("foo", field.into())],
            CollectionOptions {
                missing_fields_message: message("myMessage"),
                ..CollectionOptions::default()
            },
        ),
    )?;
    test.build_violation("myMessage")
        .set_parameter("{{ field }}", "\"foo\"")
        .at_path("property.path[foo]")
        .set_invalid_value(Value::Null)
        .set_code(Collection::MISSING_FIELD_ERROR)
        .assert_raised();
    Ok(())
}

pub fn missing_fields_disallowed(prepare: Prepare) -> TestResult {
    assert_missing_foo(prepare, range(4))
}

pub fn missing_fields_allowed(prepare: Prepare) -> TestResult {
    let data = prepare(PhpArray::new());
    let mut test = test_case();
    test.validate(
        &data,
        &collection(
            vec![("foo", range(4).into())],
            CollectionOptions {
                allow_missing_fields: Some(true),
                ..CollectionOptions::default()
            },
        ),
    )?;
    test.assert_no_violation();
    Ok(())
}

fn assert_no_violation_for(
    prepare: Prepare,
    data: &[(&str, Value)],
    field: ConstraintRef,
) -> TestResult {
    let data = prepare(contents(data));
    let mut test = test_case();
    test.validate(&data, &fields(vec![("foo", field.into())]))?;
    test.assert_no_violation();
    Ok(())
}

pub fn optional_field_present(prepare: Prepare) -> TestResult {
    assert_no_violation_for(prepare, &[("foo", Value::Null)], optional(&[]))
}

pub fn optional_field_not_present(prepare: Prepare) -> TestResult {
    assert_no_violation_for(prepare, &[], optional(&[]))
}

/// `foo: new Optional($constraints)` or `new Required($constraints)` on
/// `['foo' => 5]`.
fn assert_nested_validated(
    prepare: Prepare,
    constraints: &[ConstraintRef],
    field: fn(&[ConstraintRef]) -> ConstraintRef,
) -> TestResult {
    let mut test = test_case();
    test.expect_validate_value_at(
        0,
        "[foo]",
        Value::Int(5),
        Constraints::List(constraints.to_vec()),
        None,
    );
    let data = prepare(contents(&[("foo", Value::Int(5))]));
    test.validate(&data, &fields(vec![("foo", field(constraints).into())]))?;
    test.assert_no_violation();
    Ok(())
}

pub fn optional_field_single_constraint(prepare: Prepare) -> TestResult {
    assert_nested_validated(prepare, &[range(4)], optional)
}

pub fn optional_field_multiple_constraints(prepare: Prepare) -> TestResult {
    assert_nested_validated(prepare, &[not_null(), range(4)], optional)
}

pub fn required_field_present(prepare: Prepare) -> TestResult {
    assert_no_violation_for(prepare, &[("foo", Value::Null)], required(&[]))
}

pub fn required_field_not_present(prepare: Prepare) -> TestResult {
    assert_missing_foo(prepare, required(&[]))
}

pub fn required_field_single_constraint(prepare: Prepare) -> TestResult {
    assert_nested_validated(prepare, &[range(4)], required)
}

pub fn required_field_multiple_constraints(prepare: Prepare) -> TestResult {
    assert_nested_validated(prepare, &[not_null(), range(4)], required)
}

pub fn object_should_be_left_unchanged(_prepare: Prepare) -> TestResult {
    let value = array_object(contents(&[("foo", Value::Int(3))]));
    let constraint = range(2);
    let mut test = test_case();
    test.expect_validate_value_at(
        0,
        "[foo]",
        Value::Int(3),
        Constraints::List(vec![constraint.clone()]),
        None,
    );
    test.validate(&value, &fields(vec![("foo", constraint.into())]))?;
    let Value::Object(object) = &value else {
        panic!("an ArrayObject");
    };
    assert_eq!(object.properties(), contents(&[("foo", Value::Int(3))]));
    Ok(())
}
