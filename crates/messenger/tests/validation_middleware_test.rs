//! Upstream: symfony/messenger Tests/Middleware/ValidationMiddlewareTest.php Tests/Stamp/ValidationStampTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{Result, ValidationFailedException};
use php2rs_rustfony_messenger::middleware::{
    Middleware, MiddlewareInterface, StackInterface, StackMiddleware, ValidationMiddleware,
};
use php2rs_rustfony_messenger::stamp::{Stamp, ValidationStamp};
use php2rs_rustfony_messenger::transport::serialization::{PhpSerializer, SerializerInterface};
use symfony_validator::constraints::group_sequence::{GroupSequence, Step};
use symfony_validator::context::execution_context::ExecutionContext;
use symfony_validator::groups::{Group, Groups};
use symfony_validator::mapping::MetadataRef;
use symfony_validator::mapping::factory::MetadataFactoryInterface;
use symfony_validator::validator::{Constraints, ContextualValidatorInterface, ValidatorInterface};
use symfony_validator::{ConstraintViolationList, Error};

use crate::support::{DUMMY_MESSAGE, dummy_message, std_class};

/// `createMock(ValidatorInterface::class)`: `validate()` records its
/// arguments and returns `violations`.
pub(crate) struct MockValidator {
    violations: ConstraintViolationList,
    calls: Mutex<Vec<(Value, Option<Groups>)>>,
}

impl MockValidator {
    pub(crate) fn new(violations: ConstraintViolationList) -> Arc<Self> {
        Arc::new(Self {
            violations,
            calls: Mutex::new(Vec::new()),
        })
    }

    pub(crate) fn calls(&self) -> Vec<(Value, Option<Groups>)> {
        self.calls.lock().unwrap().clone()
    }
}

impl MetadataFactoryInterface for MockValidator {
    fn get_metadata_for(&self, _value: &Value) -> std::result::Result<MetadataRef, Error> {
        unreachable!("not called by ValidationMiddleware")
    }

    fn has_metadata_for(&self, _value: &Value) -> bool {
        unreachable!("not called by ValidationMiddleware")
    }
}

impl ValidatorInterface for MockValidator {
    fn validate(
        &self,
        value: &Value,
        constraints: Option<Constraints>,
        groups: Option<Groups>,
    ) -> std::result::Result<ConstraintViolationList, Error> {
        assert!(constraints.is_none());
        self.calls.lock().unwrap().push((value.clone(), groups));
        Ok(self.violations.clone())
    }

    fn validate_property(
        &self,
        _object: &Object,
        _property_name: &str,
        _groups: Option<Groups>,
    ) -> std::result::Result<ConstraintViolationList, Error> {
        unreachable!("not called by ValidationMiddleware")
    }

    fn validate_property_value(
        &self,
        _object_or_class: &Value,
        _property_name: &str,
        _value: &Value,
        _groups: Option<Groups>,
    ) -> std::result::Result<ConstraintViolationList, Error> {
        unreachable!("not called by ValidationMiddleware")
    }

    fn start_context(&self, _root: Value) -> Box<dyn ContextualValidatorInterface> {
        unreachable!("not called by ValidationMiddleware")
    }

    fn in_context<'a>(
        &self,
        _context: &'a mut ExecutionContext,
    ) -> Box<dyn ContextualValidatorInterface + 'a> {
        unreachable!("not called by ValidationMiddleware")
    }
}

/// The next middleware of `getStackMock()`: counts its calls.
#[derive(Default)]
struct NextMiddleware {
    calls: AtomicUsize,
}

impl MiddlewareInterface for NextMiddleware {
    fn debug_type(&self) -> String {
        "NextMiddleware@anonymous".to_owned()
    }

    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(envelope)
    }
}

fn middleware(validator: &Arc<MockValidator>) -> ValidationMiddleware {
    ValidationMiddleware::new(Arc::clone(validator) as Arc<dyn ValidatorInterface>)
}

/// `new ValidationStamp(['Default', 'Extra'])`'s groups.
fn default_and_extra() -> Value {
    Value::Array(PhpArray::list([
        Value::from("Default"),
        Value::from("Extra"),
    ]))
}

/// `new GroupSequence(['Default', 'Then'])`.
fn default_then_sequence() -> GroupSequence {
    GroupSequence::new(["Default", "Then"])
}

/// `$message` as the argument the validator got.
fn is_message(value: &Value, message: &Object) -> bool {
    matches!(value, Value::Object(object) if Arc::ptr_eq(object, message))
}

#[test]
fn testValidateAndNextMiddleware() {
    let message = dummy_message("Hey");
    let envelope = Envelope::new(Arc::clone(&message), Vec::new());

    let validator = MockValidator::new(ConstraintViolationList::new());
    let next = Arc::new(NextMiddleware::default());

    middleware(&validator)
        .handle(
            envelope,
            &StackMiddleware::of(Arc::clone(&next) as Middleware),
        )
        .unwrap();

    let calls = validator.calls();
    assert_eq!(1, calls.len());
    assert!(is_message(&calls[0].0, &message));
    assert_eq!(None, calls[0].1);
    assert_eq!(1, next.calls.load(Ordering::SeqCst));
}

#[test]
fn testValidateWithStampAndNextMiddleware() {
    let message = dummy_message("Hey");
    let envelope = Envelope::new(Arc::clone(&message), Vec::new()).with(vec![Arc::new(
        ValidationStamp::new(default_and_extra()),
    ) as Stamp]);
    let validator = MockValidator::new(ConstraintViolationList::new());
    let next = Arc::new(NextMiddleware::default());

    middleware(&validator)
        .handle(
            envelope,
            &StackMiddleware::of(Arc::clone(&next) as Middleware),
        )
        .unwrap();

    let calls = validator.calls();
    assert_eq!(1, calls.len());
    assert!(is_message(&calls[0].0, &message));
    assert_eq!(
        Some(Groups::List(vec![
            Group::from("Default"),
            Group::from("Extra")
        ])),
        calls[0].1
    );
    assert_eq!(1, next.calls.load(Ordering::SeqCst));
}

#[test]
fn testValidationFailedException() {
    let message = dummy_message("Hey");
    let envelope = Envelope::new(Arc::clone(&message), Vec::new());

    // a list that counts one violation
    let violation_list = ConstraintViolationList::create_from_message("Invalid.");
    let validator = MockValidator::new(violation_list);
    let next = Arc::new(NextMiddleware::default());

    let e = middleware(&validator)
        .handle(
            envelope,
            &StackMiddleware::of(Arc::clone(&next) as Middleware),
        )
        .unwrap_err();

    assert!(e.is_a(ValidationFailedException::CLASS));
    assert_eq!(
        format!("Message of type \"{DUMMY_MESSAGE}\" failed validation."),
        e.message().to_string()
    );
    assert_eq!(1, validator.calls().len());
    assert_eq!(0, next.calls.load(Ordering::SeqCst));
}

/// A `GroupSequence` on the stamp reaches the validator as one group.
#[test]
fn group_sequence_reaches_the_validator() {
    let message = dummy_message("Hey");
    let envelope = Envelope::new(Arc::clone(&message), Vec::new()).with(vec![Arc::new(
        ValidationStamp::new(Value::Object(Arc::new(default_then_sequence()))),
    ) as Stamp]);
    let validator = MockValidator::new(ConstraintViolationList::new());

    middleware(&validator)
        .handle(envelope, &StackMiddleware::new(None))
        .unwrap();

    assert_eq!(
        Some(Groups::One(Group::Sequence(default_then_sequence()))),
        validator.calls()[0].1
    );
}

/// The groups of `stamp`, as the validator would get them.
fn groups_of(stamp: &ValidationStamp) -> Value {
    stamp.get_groups().clone()
}

#[test]
fn testStamp() {
    let groups = default_and_extra();
    let stamp = ValidationStamp::new(groups.clone());
    assert_eq!(groups, groups_of(&stamp));

    let groups: Object = Arc::new(default_then_sequence());
    let stamp = ValidationStamp::new(Value::Object(Arc::clone(&groups)));
    assert!(matches!(stamp.get_groups(), Value::Object(object) if Arc::ptr_eq(object, &groups)));
}

/// `unserialize(serialize($stamp))`, through the PHP serializer.
fn round_trip(stamp: ValidationStamp) -> ValidationStamp {
    let serializer = PhpSerializer::new();
    let envelope = Envelope::new(std_class(), vec![Arc::new(stamp) as Stamp]);
    serializer
        .decode(&serializer.encode(&envelope).unwrap())
        .unwrap()
        .last_of::<ValidationStamp>(ValidationStamp::CLASS)
        .unwrap()
}

#[test]
fn testSerializable() {
    let stamp = round_trip(ValidationStamp::new(default_and_extra()));
    assert_eq!(default_and_extra(), groups_of(&stamp));

    let stamp = round_trip(ValidationStamp::new(Value::Object(Arc::new(
        default_then_sequence(),
    ))));
    let Value::Object(object) = stamp.get_groups() else {
        panic!("a GroupSequence");
    };
    assert_eq!(
        Some(&default_then_sequence()),
        object.downcast_ref::<GroupSequence>()
    );
}

/// `serialize(new ValidationStamp(...))` as PHP writes it
/// (`oracle/recorders/messenger_error_details.php`, under "validation").
#[test]
fn serialized_stamps_match_php() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/error_details.json");
    let recorded: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let sequence = GroupSequence::new([
        Step::Group("Default".to_owned()),
        Step::Groups(vec!["A".to_owned(), "B".to_owned()]),
    ]);
    let cases = [
        ("group names", ValidationStamp::new(default_and_extra())),
        (
            "group sequence",
            ValidationStamp::new(Value::Object(Arc::new(sequence))),
        ),
    ];
    let recorded = recorded["validation"].as_array().unwrap();
    assert_eq!(cases.len(), recorded.len());
    for (case, (name, stamp)) in recorded.iter().zip(cases) {
        assert_eq!(case["name"].as_str(), Some(name));
        let expected = php2rs_compatibility_tools::value::base64::decode(
            case["serialized"].as_str().unwrap().as_bytes(),
        );
        let serialized = php2rs_compatibility_tools::value::serialize::serialize(&Value::Object(
            Arc::new(stamp),
        ));
        assert_eq!(expected, serialized.as_bytes(), "{name}");
    }
}
