//! Port of AbstractComparisonValidatorTestCase.php and the test traits
//! the comparison validator tests use. Each test of the test case or of a
//! trait is a function here, run by a `#[test]` of the same name in each
//! validator's test file with that test's [`Spec`]. The dates in the
//! rows are written as ICU 72 and later write them (a narrow no-break
//! space before `AM`), which is what `IcuCompatibilityTrait` keeps.
//!
//! Upstream: symfony/validator Tests/Constraints/AbstractComparisonValidatorTestCase.php Tests/Constraints/ValidComparisonToValueTrait.php Tests/Constraints/InvalidComparisonToValueTestTrait.php Tests/Constraints/CompareWithNullValueAtPropertyAtTestTrait.php Tests/Constraints/ThrowsOnInvalidStringDatesTestTrait.php Tests/IcuCompatibilityTrait.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint_validator_factory::ConstraintValidatorRef;
use php2rs_rustfony_validator::constraints::abstract_comparison::ComparisonOptions;
use php2rs_rustfony_validator::exception::{Class, Error};
use php2rs_rustfony_validator::test::ConstraintValidatorTestCase;

use crate::class_def::{ClassDef, first, getter};

/// `ComparisonTest_Class::class`.
pub const COMPARISON_TEST_CLASS: &str =
    "Symfony\\Component\\Validator\\Tests\\Constraints\\ComparisonTest_Class";

/// `new ComparisonTest_Class($value)`.
pub fn comparison_object(value: Value) -> Object {
    let class = ClassDef::of(COMPARISON_TEST_CLASS)
        .body("__construct", |this, args| {
            this.set("value", first(args));
            Ok(Value::Null)
        })
        .body("__toString", |this, _| {
            Ok(Value::String(
                this.get("value")?.to_php_string().unwrap_or_default(),
            ))
        })
        .body("getValue", getter("value"));
    match class.new_object(&[value]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    }
}

/// `new \DateTimeImmutable($text)` (the default time zone is UTC).
pub fn immutable(text: &str) -> Value {
    match DateTimeImmutable::new(text, None) {
        Ok(date) => Value::new_object(date),
        Err(error) => panic!("{error:?}"),
    }
}

/// `new \DateTime($text)`.
pub fn mutable(text: &str) -> Value {
    match DateTimeImmutable::new(text, None) {
        Ok(date) => DateTime::object(date),
        Err(error) => panic!("{error:?}"),
    }
}

/// One value of a data provider row.
#[derive(Debug, Clone)]
pub enum Arg {
    /// A plain value.
    Value(Value),
    /// `new \DateTime($text)`, also run as `\DateTimeImmutable`.
    Date(&'static str),
    /// `new ComparisonTest_Class($value)`.
    Object(i64),
}

impl Arg {
    fn build(&self, immutable_dates: bool) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            Self::Date(text) if immutable_dates => immutable(text),
            Self::Date(text) => mutable(text),
            Self::Object(value) => Value::Object(comparison_object(Value::Int(*value))),
        }
    }

    const fn is_date(&self) -> bool {
        matches!(self, Self::Date(_))
    }
}

impl Arg {
    /// `new \stdClass()`.
    pub fn std_class() -> Self {
        Self::Value(Value::new_object(StdClass::from_array(PhpArray::new())))
    }
}

/// A list of integers.
impl<const N: usize> From<[i64; N]> for Arg {
    fn from(values: [i64; N]) -> Self {
        Self::Value(Value::Array(PhpArray::list(values.map(Value::Int))))
    }
}

impl From<bool> for Arg {
    fn from(value: bool) -> Self {
        Self::Value(Value::Bool(value))
    }
}

impl From<i64> for Arg {
    fn from(value: i64) -> Self {
        Self::Value(Value::Int(value))
    }
}

impl From<f64> for Arg {
    fn from(value: f64) -> Self {
        Self::Value(Value::Float(value))
    }
}

impl From<&str> for Arg {
    fn from(value: &str) -> Self {
        Self::Value(Value::from(value))
    }
}

/// `null` in a provider row.
pub const NULL: Arg = Arg::Value(Value::Null);

/// A row of `provideInvalidComparisons()`: dirty value, its string,
/// compared value, its string, its type.
pub type InvalidRow = (Arg, &'static str, Arg, &'static str, &'static str);

/// A row of `provideAllInvalidComparisons()`, built when a test reads it.
#[derive(Debug, Clone)]
pub struct Invalid {
    row: InvalidRow,
    immutable_dates: bool,
    /// The one object a row compares with itself, if it does.
    same: Option<Value>,
}

impl Invalid {
    /// A row that compares the object `value` with itself.
    pub fn same(value: Value, string: &'static str, ty: &'static str) -> Self {
        Self {
            row: (NULL, string, NULL, string, ty),
            immutable_dates: false,
            same: Some(value),
        }
    }

    /// A row as it is, not run again with `\DateTimeImmutable` dates.
    pub const fn row(row: InvalidRow) -> Self {
        Self {
            row,
            immutable_dates: false,
            same: None,
        }
    }

    pub fn dirty_value(&self) -> Value {
        self.same
            .clone()
            .unwrap_or_else(|| self.row.0.build(self.immutable_dates))
    }

    pub fn compared_value(&self) -> Value {
        self.same
            .clone()
            .unwrap_or_else(|| self.row.2.build(self.immutable_dates))
    }

    pub const fn dirty_value_as_string(&self) -> &'static str {
        self.row.1
    }

    pub const fn compared_value_string(&self) -> &'static str {
        self.row.3
    }

    pub fn compared_value_type(&self) -> &'static str {
        if self.immutable_dates && self.row.4 == "DateTime" {
            "DateTimeImmutable"
        } else {
            self.row.4
        }
    }
}

/// `addPhp5Dot5Comparisons(static::provideValidComparisons())`: each
/// row with a date is run again with `\DateTimeImmutable` dates.
pub fn valid_with_immutable(rows: &[(Arg, Arg)]) -> Vec<(Value, Value)> {
    let mut result: Vec<(Value, Value)> = rows
        .iter()
        .map(|(a, b)| (a.build(false), b.build(false)))
        .collect();
    for (a, b) in rows {
        if a.is_date() || b.is_date() {
            result.push((a.build(true), b.build(true)));
        }
    }
    result
}

/// `addPhp5Dot5Comparisons(static::provideInvalidComparisons())`.
pub fn invalid_with_immutable(rows: &[InvalidRow]) -> Vec<Invalid> {
    let mut result: Vec<Invalid> = rows.iter().map(|row| Invalid::row(row.clone())).collect();
    for row in rows {
        if row.0.is_date() || row.2.is_date() || row.4 == "DateTime" {
            result.push(Invalid {
                row: row.clone(),
                immutable_dates: true,
                same: None,
            });
        }
    }
    result
}

/// What a comparison validator test defines.
pub struct Spec {
    pub create_validator: fn() -> ConstraintValidatorRef,
    /// `createConstraint($options)`.
    pub create_constraint: fn(ComparisonOptions) -> Result<ConstraintRef, Error>,
    /// `getErrorCode()`.
    pub error_code: &'static str,
    /// `provideAllValidComparisons()`.
    pub all_valid_comparisons: fn() -> Vec<(Value, Value)>,
    /// `provideValidComparisonsToPropertyPath()`.
    pub valid_comparisons_to_property_path: &'static [i64],
    /// `provideAllInvalidComparisons()`.
    pub all_invalid_comparisons: fn() -> Vec<Invalid>,
}

impl Spec {
    pub fn test_case(&self) -> ConstraintValidatorTestCase {
        ConstraintValidatorTestCase::new(self.create_validator)
    }

    pub fn constraint(&self, options: ComparisonOptions) -> ConstraintRef {
        match (self.create_constraint)(options) {
            Ok(constraint) => constraint,
            Err(error) => panic!("{error:?}"),
        }
    }
}

/// `['propertyPath' => $path]`.
pub fn path(path: &str) -> ComparisonOptions {
    ComparisonOptions {
        property_path: Some(path.to_owned()),
        ..ComparisonOptions::default()
    }
}

/// `['value' => $value]`.
pub fn value(value: Value) -> ComparisonOptions {
    ComparisonOptions {
        value,
        ..ComparisonOptions::default()
    }
}

/// `$constraint->message = 'Constraint Message'`.
pub fn with_message(options: ComparisonOptions) -> ComparisonOptions {
    ComparisonOptions {
        message: Some("Constraint Message".to_owned()),
        ..options
    }
}

#[track_caller]
fn assert_definition_error(result: Result<impl Sized, Error>, message: &str) {
    let Err(error) = result else {
        panic!("expected a ConstraintDefinitionException");
    };
    assert!(
        matches!(error.class, Class::ConstraintDefinition),
        "{error:?}"
    );
    assert!(
        error.message.contains(message),
        "{:?} does not contain {message:?}",
        error.message
    );
}

/// `testThrowsConstraintExceptionIfNoValueOrPropertyPath` (`null` and
/// `[]` options both give `new Constraint()`).
pub fn throws_constraint_exception_if_no_value_or_property_path(spec: &Spec) {
    assert_definition_error(
        (spec.create_constraint)(ComparisonOptions::default()),
        "requires either the \"value\" or \"propertyPath\" option to be set.",
    );
}

/// `testThrowsConstraintExceptionIfBothValueAndPropertyPath`.
pub fn throws_constraint_exception_if_both_value_and_property_path(spec: &Spec) {
    assert_definition_error(
        (spec.create_constraint)(ComparisonOptions {
            value: Value::from("value"),
            property_path: Some("propertyPath".to_owned()),
            ..ComparisonOptions::default()
        }),
        "requires only one of the \"value\" or \"propertyPath\" options to be set, not both.",
    );
}

/// `testValidComparisonToPropertyPath`.
pub fn valid_comparison_to_property_path(spec: &Spec) -> Result<(), Error> {
    for compared_value in spec.valid_comparisons_to_property_path {
        let mut test = spec.test_case();
        let constraint = spec.constraint(path("value"));
        test.set_object(Some(comparison_object(Value::Int(5))), None);
        test.validate(&Value::Int(*compared_value), &*constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `testNoViolationOnNullObjectWithPropertyPath`.
pub fn no_violation_on_null_object_with_property_path(spec: &Spec) -> Result<(), Error> {
    let mut test = spec.test_case();
    let constraint = spec.constraint(path("propertyPath"));
    test.set_object(None, None);
    test.validate(&Value::from("some data"), &*constraint)?;
    test.assert_no_violation();
    Ok(())
}

/// `testInvalidValuePath`.
pub fn invalid_value_path(spec: &Spec) {
    let mut test = spec.test_case();
    let constraint = spec.constraint(path("foo"));
    let message = format!(
        "Invalid property path \"foo\" provided to \"{}\" constraint",
        constraint.class()
    );
    test.set_object(Some(comparison_object(Value::Int(5))), None);
    assert_definition_error(test.validate(&Value::Int(5), &*constraint), &message);
}

/// `ValidComparisonToValueTrait::testValidComparisonToValue`.
pub fn valid_comparison_to_value(spec: &Spec) -> Result<(), Error> {
    for (dirty_value, comparison_value) in (spec.all_valid_comparisons)() {
        let mut test = spec.test_case();
        let constraint = spec.constraint(value(comparison_value));
        test.validate(&dirty_value, &*constraint)?;
        test.assert_no_violation();
    }
    Ok(())
}

/// `InvalidComparisonToValueTestTrait::testInvalidComparisonToValue`.
pub fn invalid_comparison_to_value(spec: &Spec) -> Result<(), Error> {
    for case in (spec.all_invalid_comparisons)() {
        let mut test = spec.test_case();
        let constraint = spec.constraint(with_message(value(case.compared_value())));
        test.validate(&case.dirty_value(), &*constraint)?;
        test.build_violation("Constraint Message")
            .set_parameter("{{ value }}", case.dirty_value_as_string())
            .set_parameter("{{ compared_value }}", case.compared_value_string())
            .set_parameter("{{ compared_value_type }}", case.compared_value_type())
            .set_code(spec.error_code)
            .assert_raised();
    }
    Ok(())
}

/// `InvalidComparisonToValueTestTrait::testInvalidComparisonToPropertyPathAddsPathAsParameter`.
pub fn invalid_comparison_to_property_path_adds_path_as_parameter(
    spec: &Spec,
) -> Result<(), Error> {
    let Some(case) = (spec.all_invalid_comparisons)().into_iter().next() else {
        panic!("no invalid comparison");
    };
    let mut test = spec.test_case();
    let constraint = spec.constraint(with_message(path("value")));
    test.set_object(Some(comparison_object(case.compared_value())), None);
    test.validate(&case.dirty_value(), &*constraint)?;
    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", case.dirty_value_as_string())
        .set_parameter("{{ compared_value }}", case.compared_value_string())
        .set_parameter("{{ compared_value_path }}", "value")
        .set_parameter("{{ compared_value_type }}", case.compared_value_type())
        .set_code(spec.error_code)
        .assert_raised();
    Ok(())
}

/// `new TypedDummy()`: its `mixed $value` is not initialized.
pub fn typed_dummy() -> Object {
    let class =
        ClassDef::of("Symfony\\Component\\Validator\\Tests\\Constraints\\Fixtures\\TypedDummy");
    match class.new_object(&[]) {
        Ok(object) => object,
        Err(error) => panic!("{error:?}"),
    }
}

/// `CompareWithNullValueAtPropertyAtTestTrait::testCompareWithNullValueAtPropertyAt`.
pub fn compare_with_null_value_at_property_at(spec: &Spec) -> Result<(), Error> {
    let mut test = spec.test_case();
    let constraint = spec.constraint(with_message(path("value")));
    test.set_object(Some(comparison_object(Value::Null)), None);
    test.validate(&Value::Int(5), &*constraint)?;
    test.assert_no_violation();
    Ok(())
}

/// `CompareWithNullValueAtPropertyAtTestTrait::testCompareWithUninitializedPropertyAtPropertyPath`.
pub fn compare_with_uninitialized_property_at_property_path(spec: &Spec) -> Result<(), Error> {
    let mut test = spec.test_case();
    test.set_object(Some(typed_dummy()), None);
    let constraint = spec.constraint(with_message(path("value")));
    test.validate(&Value::Int(5), &*constraint)?;
    test.assert_no_violation();
    Ok(())
}

/// The violation of `EqualToValidatorTest` and `IdenticalToValidatorTest`
/// for 5 compared with `null` at the path `value`.
pub fn compare_with_null_violation(spec: &Spec, object: Object) -> Result<(), Error> {
    let mut test = spec.test_case();
    test.set_object(Some(object), None);
    let constraint = spec.constraint(with_message(path("value")));
    test.validate(&Value::Int(5), &*constraint)?;
    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", "5")
        .set_parameter("{{ compared_value }}", "null")
        .set_parameter("{{ compared_value_type }}", "null")
        .set_parameter("{{ compared_value_path }}", "value")
        .set_code(spec.error_code)
        .assert_raised();
    Ok(())
}

/// `ThrowsOnInvalidStringDatesTestTrait::testInvalidStringDateAtPropertyPath`.
pub fn invalid_string_date_at_property_path(spec: &Spec) -> Result<(), Error> {
    let mut test = spec.test_case();
    let constraint = spec.constraint(with_message(path("value")));
    test.set_object(Some(comparison_object(Value::from("foo"))), None);
    test.validate(&immutable("2000-01-01 UTC"), &*constraint)?;
    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", "Jan 1, 2000, 12:00\u{202F}AM")
        .set_parameter("{{ compared_value }}", "\"foo\"")
        .set_parameter("{{ compared_value_path }}", "value")
        .set_parameter("{{ compared_value_type }}", "string")
        .set_code(spec.error_code)
        .assert_raised();
    Ok(())
}

/// `testInvalidStringDateAtPropertyPath` of `NotEqualToValidatorTest` and
/// `NotIdenticalToValidatorTest`.
pub fn invalid_string_date_at_property_path_is_valid(spec: &Spec) -> Result<(), Error> {
    let mut test = spec.test_case();
    test.set_object(Some(comparison_object(Value::from("foo"))), None);
    let constraint = spec.constraint(path("value"));
    test.validate(&immutable("2000-01-01 UTC"), &*constraint)?;
    test.assert_no_violation();
    Ok(())
}

/// `testNonNumericValue` of the validator tests with the `Positive`,
/// `PositiveOrZero`, `Negative` and `NegativeOrZero` constraints: `string`
/// and the other values that no number can be compared with.
pub fn non_numeric_value(
    validator: fn() -> ConstraintValidatorRef,
    constraint: &ConstraintRef,
    string: &'static str,
    error_code: &str,
) -> Result<(), Error> {
    let quoted = format!("\"{string}\"");
    for (value, value_as_string) in [
        (Arg::from(string), quoted.as_str()),
        (Arg::from([1]), "array"),
        (Arg::from(true), "true"),
        (Arg::from(false), "false"),
        (Arg::std_class(), "object"),
    ] {
        let mut test = ConstraintValidatorTestCase::new(validator);
        test.validate(&value.build(false), &**constraint)?;
        test.build_violation("Constraint Message")
            .set_parameter("{{ value }}", value_as_string)
            .set_parameter("{{ compared_value }}", "0")
            .set_parameter("{{ compared_value_type }}", "int")
            .set_code(error_code)
            .assert_raised();
    }
    Ok(())
}

/// A violation of `value` compared with `compared_value` at the path
/// `value`.
pub fn invalid_comparison_at_property_path(
    spec: &Spec,
    value: &Value,
    value_as_string: &str,
    compared_value: Value,
    compared_value_as_string: &str,
    compared_value_type: &str,
) -> Result<(), Error> {
    let mut test = spec.test_case();
    test.set_object(Some(comparison_object(compared_value)), None);
    let constraint = spec.constraint(with_message(path("value")));
    test.validate(value, &*constraint)?;
    test.build_violation("Constraint Message")
        .set_parameter("{{ value }}", value_as_string)
        .set_parameter("{{ compared_value }}", compared_value_as_string)
        .set_parameter("{{ compared_value_path }}", "value")
        .set_parameter("{{ compared_value_type }}", compared_value_type)
        .set_code(spec.error_code)
        .assert_raised();
    Ok(())
}

/// `ThrowsOnInvalidStringDatesTestTrait::testThrowsOnInvalidStringDates`.
pub fn throws_on_invalid_string_dates(spec: &Spec) {
    let constraint = spec.constraint(value(Value::from("foo")));
    for (class, date) in [
        ("DateTimeImmutable", immutable("now")),
        ("DateTime", mutable("now")),
    ] {
        let expected = format!(
            "The compared value \"foo\" could not be converted to a \"{class}\" instance in the \"{}\" constraint.",
            constraint.class()
        );
        let mut test = spec.test_case();
        assert_definition_error(test.validate(&date, &*constraint), &expected);
    }
}
