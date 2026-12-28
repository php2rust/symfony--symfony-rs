//! Helpers shared by the tests.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::ConstraintRef;
use php2rs_rustfony_validator::constraint::Constraint;

/// A constraint as a shared reference.
pub fn shared(constraint: impl Constraint) -> ConstraintRef {
    Arc::new(constraint)
}

/// `new \stdClass()`.
pub fn std_class() -> Value {
    StdClass::object(PhpArray::new())
}

/// `new \DateTimeImmutable()`.
pub fn now() -> Value {
    php2rs_compatibility_tools::value::datetime::DateTimeImmutable::now(
        php2rs_compatibility_tools::value::datetime::date_default_timezone_get(),
    )
    .object()
}

/// `[]`.
pub fn empty_array() -> Value {
    Value::Array(PhpArray::new())
}

/// What a test returns: an error fails it.
pub type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The namespace of the classes the constraint tests declare.
pub const CONSTRAINTS_TESTS: &str = "Symfony\\Component\\Validator\\Tests\\Constraints\\";

/// `$metadata = new ClassMetadata($class); self::assertTrue((new
/// AttributeLoader())->loadClassMetadata($metadata));` for a class of
/// `Tests/Constraints` (its short name).
#[expect(
    clippy::expect_used,
    reason = "a load that fails or loads nothing fails the test"
)]
pub fn load_attributes(
    class: &str,
) -> php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata {
    use php2rs_rustfony_validator::mapping::loader::{AttributeLoader, LoaderInterface};

    crate::class_def::declare_fixtures();
    let mut metadata = php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata::new(
        &format!("{CONSTRAINTS_TESTS}{class}"),
    );
    assert!(
        AttributeLoader::default()
            .load_class_metadata(&mut metadata)
            .expect("the attributes load")
    );
    metadata
}

/// `[$constraint] = $metadata->getPropertyMetadata($property)[0]->getConstraints();`
/// as a `T`.
#[expect(
    clippy::expect_used,
    reason = "a missing or other constraint fails the test"
)]
pub fn property_constraint<T: Constraint + Clone>(
    metadata: &php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata,
    property: &str,
) -> T {
    use php2rs_rustfony_validator::mapping::MetadataInterface;

    let members = metadata.get_property_metadata(property);
    let member = members.first().expect("the property's metadata");
    let constraints = member.get_constraints();
    assert_eq!(constraints.len(), 1, "one constraint on {property}");
    constraints[0]
        .downcast_ref::<T>()
        .expect("a constraint of the expected class")
        .clone()
}

/// `[$constraint] = $metadata->getPropertyMetadata($property)[0]->getConstraints();`
#[expect(clippy::expect_used, reason = "a missing constraint fails the test")]
pub fn first_constraint(
    metadata: &php2rs_rustfony_validator::mapping::class_metadata::ClassMetadata,
    property: &str,
) -> ConstraintRef {
    use php2rs_rustfony_validator::mapping::MetadataInterface;

    let members = metadata.get_property_metadata(property);
    let constraints = members
        .first()
        .expect("the property's metadata")
        .get_constraints();
    assert_eq!(constraints.len(), 1, "one constraint on {property}");
    constraints[0].clone()
}

/// The `testAttributes()` of a constraint whose only own option is its
/// message: `b` has `message: 'myMessage'`, `c` `groups: ['my_group']`
/// and a payload.
pub fn message_constraint_attributes(dummy: &str, message: impl Fn(&ConstraintRef) -> String) {
    let metadata = load_attributes(dummy);

    let b = first_constraint(&metadata, "b");
    assert_eq!(message(&b), "myMessage");
    assert_eq!(b.groups(), default_groups(dummy));

    let c = first_constraint(&metadata, "c");
    assert_eq!(c.groups(), my_group());
    assert_eq!(c.payload(), &attached_data());
}

/// The `testAttributes()` of a comparison constraint (`AbstractComparisonTest`
/// style): `a` compares with 2, `b` with 4711 and a message, `c` with
/// property path `b`.
#[expect(
    clippy::expect_used,
    reason = "a comparison constraint fails the test otherwise"
)]
pub fn comparison_attributes(dummy: &str) {
    let metadata = load_attributes(dummy);

    let a = first_constraint(&metadata, "a");
    let a = a.abstract_comparison().expect("a comparison");
    assert_eq!(a.value, &Value::Int(2));
    assert_eq!(a.property_path, None);

    let b_ref = first_constraint(&metadata, "b");
    let b = b_ref.abstract_comparison().expect("a comparison");
    assert_eq!(b.value, &Value::Int(4711));
    assert_eq!(b.message, "myMessage");
    assert_eq!(b_ref.groups(), default_groups(dummy));

    let c_ref = first_constraint(&metadata, "c");
    let c = c_ref.abstract_comparison().expect("a comparison");
    assert_eq!(c.value, &Value::Null);
    assert_eq!(c.property_path, Some("b"));
    assert_eq!(c.message, "myMessage");
    assert_eq!(c_ref.groups(), ["foo"]);
}

/// The `testAttributes()` of `Positive`, `Negative` and their `OrZero`
/// forms: the value is 0.
#[expect(
    clippy::expect_used,
    reason = "a comparison constraint fails the test otherwise"
)]
pub fn zero_comparison_attributes(dummy: &str) {
    let metadata = load_attributes(dummy);

    let a_ref = first_constraint(&metadata, "a");
    let a = a_ref.abstract_comparison().expect("a comparison");
    assert_eq!(a.value, &Value::Int(0));
    assert_eq!(a.property_path, None);
    assert_eq!(a_ref.groups(), default_groups(dummy));

    let b_ref = first_constraint(&metadata, "b");
    let b = b_ref.abstract_comparison().expect("a comparison");
    assert_eq!(b.message, "myMessage");
    assert_eq!(b_ref.groups(), ["foo"]);
}

/// `['Default', $class]`: the groups of a constraint without explicit
/// groups, once on a class.
pub fn default_groups(class: &str) -> Vec<String> {
    vec!["Default".to_owned(), class.to_owned()]
}

/// `['my_group']`.
pub fn my_group() -> Vec<String> {
    vec!["my_group".to_owned()]
}

/// `'some attached data'`.
pub fn attached_data() -> Value {
    Value::string("some attached data")
}
