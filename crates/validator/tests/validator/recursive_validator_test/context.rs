//! `RecursiveValidatorTest`: validation inside a constraint (a separate
//! context and `inContext()`), traversal and cascading settings, built
//! violations and object initializers.
//!
//! Upstream: symfony/validator Tests/Validator/RecursiveValidatorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::reflection::engine;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Value};
use php2rs_rustfony_validator::Error;
use php2rs_rustfony_validator::constraints::Common;
use php2rs_rustfony_validator::constraints::all::All;
use php2rs_rustfony_validator::constraints::callback::{Callback, CallbackTarget};
use php2rs_rustfony_validator::constraints::cascade::Cascade;
use php2rs_rustfony_validator::constraints::composite::Nested;
use php2rs_rustfony_validator::constraints::not_null::NotNull;
use php2rs_rustfony_validator::constraints::traverse::Traverse;
use php2rs_rustfony_validator::constraints::type_constraint::{Type, TypeNames};
use php2rs_rustfony_validator::context::execution_context::ExecutionContext;
use php2rs_rustfony_validator::exception::Class;
use php2rs_rustfony_validator::groups::Groups;
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::object_initializer_interface::ObjectInitializerInterface;
use php2rs_rustfony_validator::validator::{Constraints, ValidatorInterface};

use super::{
    Node, adds, array, array_iterator, as_metadata, assert_message, asserting, callback,
    callback_in, create_validator, entity_class, group, messages, new_entity, new_reference,
    reference_class, same_metadata, set, set_up, valid, valid_traverse,
};
use crate::class_def::{cascaded_child, cascading_entity, fixture};
use crate::common::{TestResult, shared};

/// `$value->reference`.
fn reference_of(value: &Value) -> Value {
    match value {
        Value::Object(object) => engine::read_property(object, "reference").unwrap_or_default(),
        _ => Value::Null,
    }
}

/// `$this->fail('Should not be called')`.
fn should_not_be_called() -> CallbackTarget {
    CallbackTarget::closure(|_, _, _| -> Result<(), Error> { panic!("Should not be called") })
}

/// What a context holds before a nested validation.
struct Snapshot {
    value: Value,
    object: Option<Object>,
    metadata: Option<php2rs_rustfony_validator::mapping::MetadataRef>,
    path: String,
    group: Option<String>,
}

impl Snapshot {
    fn of(context: &ExecutionContext) -> Result<Self, Error> {
        Ok(Self {
            value: context.get_value()?,
            object: context.get_object().cloned(),
            metadata: context.get_metadata().cloned(),
            path: context.get_property_path(""),
            group: context.get_group().map(str::to_owned),
        })
    }

    /// Context changes shouldn't leak out of the `validate()` call.
    fn assert_same(&self, context: &ExecutionContext) -> Result<(), Error> {
        assert!(self.value.identical(&context.get_value()?));
        assert_eq!(
            self.object
                .as_ref()
                .map(Arc::as_ptr)
                .map(<*const _>::cast::<()>),
            context
                .get_object()
                .map(Arc::as_ptr)
                .map(<*const _>::cast::<()>)
        );
        match &self.metadata {
            Some(metadata) => assert!(same_metadata(context.get_metadata(), metadata)),
            None => assert!(context.get_metadata().is_none()),
        }
        assert_eq!(self.path, context.get_property_path(""));
        assert_eq!(self.group.as_deref(), context.get_group());
        Ok(())
    }
}

#[test]
fn testValidateInSeparateContext() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let reference = new_reference();
    set(&entity, "reference", reference.clone());

    let expected_reference = reference.clone();
    let callback1 = CallbackTarget::closure(move |value, context, _| {
        // Since the validator is not context aware, the group must be
        // passed explicitly
        let violations = context.get_validator().validate(
            &reference_of(value),
            Some(Constraints::One(valid())),
            group("Group"),
        )?;

        // The root is different as we're in a new context
        assert_message(&violations, "", &expected_reference, &expected_reference);

        // Verify that this method is called
        context.add_violation("Separate violation", PhpArray::new())
    });

    test.metadata()
        .add_constraint(callback_in(callback1, &["Group"]))?;
    test.reference_metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(reference_class()),
            property: None,
            path: "",
            group: "Group",
            metadata: Some(as_metadata(&test.reference_metadata)),
            root: reference.clone(),
            value: reference,
        }),
        &["Group"],
    ))?;

    let violations =
        test.validator
            .validate(&entity, Some(Constraints::One(valid())), group("Group"))?;

    assert_eq!(messages(&violations), ["Separate violation"]);
    Ok(())
}

/// `testValidateInContext()` and `testValidateArrayInContext()`: the first
/// callback validates `$wrap($value->reference)` in its context at
/// `subpath`.
fn validate_in_context(wrap: fn(Value) -> Value, path: &'static str) -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let reference = new_reference();
    set(&entity, "reference", reference.clone());

    let callback1 = CallbackTarget::closure(move |value, context, _| {
        let snapshot = Snapshot::of(context)?;

        let validator = context.get_validator();
        let mut contextual = validator.in_context(context);
        contextual.at_path("subpath")?;
        contextual.validate(&wrap(reference_of(value)), None, None)?;
        drop(contextual);

        snapshot.assert_same(context)
    });

    test.metadata()
        .add_constraint(callback_in(callback1, &["Group"]))?;
    test.reference_metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(reference_class()),
            property: None,
            path,
            group: "Group",
            metadata: Some(as_metadata(&test.reference_metadata)),
            root: entity.clone(),
            value: reference.clone(),
        }),
        &["Group"],
    ))?;

    let violations =
        test.validator
            .validate(&entity, Some(Constraints::One(valid())), group("Group"))?;

    assert_message(&violations, path, &entity, &reference);
    Ok(())
}

#[test]
fn testValidateInContext() -> TestResult {
    validate_in_context(|reference| reference, "subpath")
}

#[test]
fn testValidateArrayInContext() -> TestResult {
    validate_in_context(|reference| array([("key", reference)]), "subpath[key]")
}

/// `new ClassMetadata('ArrayIterator')`, with `$constraint` if given,
/// added to the factory.
fn add_array_iterator_metadata(test: &super::Test, traverse: Option<bool>) -> TestResult {
    let mut metadata = ClassMetadata::new("ArrayIterator");
    if let Some(traverse) = traverse {
        metadata.add_constraint(shared(Traverse::new(Some(traverse))))?;
    }
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(metadata));
    Ok(())
}

/// `new \ArrayIterator(['key' => $value])`.
fn iterator_with(value: Value) -> Value {
    let mut entries = PhpArray::new();
    entries.insert("key", value);
    array_iterator(entries)
}

#[test]
fn testTraverseTraversableByDefault() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    let traversable = iterator_with(entity.clone());

    add_array_iterator_metadata(&test, None)?;
    test.metadata().add_constraint(callback_in(
        asserting(Node {
            class: Some(entity_class()),
            property: None,
            path: "[key]",
            group: "Group",
            metadata: Some(as_metadata(&test.metadata)),
            root: traversable.clone(),
            value: entity.clone(),
        }),
        &["Group"],
    ))?;

    let violations = test.validate(
        &traversable,
        Some(Constraints::One(valid())),
        group("Group"),
    )?;

    assert_message(&violations, "[key]", &traversable, &entity);
    Ok(())
}

#[test]
fn testTraversalEnabledOnClass() -> TestResult {
    let test = set_up();
    let traversable = iterator_with(new_entity());

    add_array_iterator_metadata(&test, Some(true))?;
    test.metadata()
        .add_constraint(callback_in(adds("Message"), &["Group"]))?;

    let violations = test.validate(
        &traversable,
        Some(Constraints::One(valid())),
        group("Group"),
    )?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

#[test]
fn testTraversalDisabledOnClass() -> TestResult {
    let test = set_up();
    let traversable = iterator_with(new_entity());

    add_array_iterator_metadata(&test, Some(false))?;
    test.metadata()
        .add_constraint(callback_in(should_not_be_called(), &["Group"]))?;

    let violations = test.validate(
        &traversable,
        Some(Constraints::One(valid())),
        group("Group"),
    )?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testExpectTraversableIfTraversalEnabledOnClass() -> TestResult {
    let test = set_up();
    test.metadata()
        .add_constraint(shared(Traverse::new(Some(true))))?;

    let Err(error) = test.validator.validate(&new_entity(), None, None) else {
        panic!("expected ConstraintDefinitionException");
    };

    assert!(matches!(error.class, Class::ConstraintDefinition));
    Ok(())
}

/// The reference traversal tests: `$entity->reference` is an
/// `ArrayIterator` of a `Reference`, whose callback must not run.
fn reference_traversal(
    class_traverse: bool,
    reference: php2rs_rustfony_validator::ConstraintRef,
) -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", iterator_with(new_reference()));

    add_array_iterator_metadata(&test, Some(class_traverse))?;
    test.reference_metadata()
        .add_constraint(callback_in(should_not_be_called(), &["Group"]))?;
    test.metadata()
        .add_property_constraint("reference", reference)?;

    let violations = test.validate(&entity, Some(Constraints::One(valid())), group("Group"))?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testReferenceTraversalDisabledOnClass() -> TestResult {
    reference_traversal(false, valid())
}

#[test]
fn testReferenceTraversalEnabledOnReferenceDisabledOnClass() -> TestResult {
    reference_traversal(false, valid_traverse(true))
}

#[test]
fn testReferenceTraversalDisabledOnReferenceEnabledOnClass() -> TestResult {
    reference_traversal(true, valid_traverse(false))
}

#[test]
fn testReferenceCascadeDisabledByDefault() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", new_reference());

    test.reference_metadata()
        .add_constraint(callback_in(should_not_be_called(), &["Group"]))?;

    let violations = test.validate(&entity, Some(Constraints::One(valid())), group("Group"))?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testReferenceCascadeEnabledIgnoresUntyped() -> TestResult {
    let test = set_up();
    let entity = new_entity();
    set(&entity, "reference", new_reference());

    test.metadata()
        .add_constraint(shared(Cascade::new(Vec::new())))?;
    test.reference_metadata()
        .add_constraint(callback_in(should_not_be_called(), &["Group"]))?;

    let violations = test.validate(&entity, Some(Constraints::One(valid())), group("Group"))?;

    assert_eq!(violations.count(), 0);
    Ok(())
}

#[test]
fn testTypedReferenceCascadeEnabled() -> TestResult {
    let test = set_up();
    let entity = cascading_entity().value(&[])?;
    set(&entity, "requiredChild", cascaded_child().value(&[])?);

    let invalid_child = CallbackTarget::closure(|_, context, _| {
        context
            .build_violation("Invalid child")?
            .at_path("name")
            .add_violation()
    });

    let mut cascading_metadata = ClassMetadata::new(&fixture("CascadingEntity"));
    cascading_metadata.add_constraint(shared(Cascade::new(Vec::new())))?;

    let mut cascaded_metadata = ClassMetadata::new(&fixture("CascadedChild"));
    cascaded_metadata.add_constraint(callback_in(invalid_child, &["Group"]))?;

    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(cascading_metadata));
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(cascaded_metadata));

    let violations = test.validate(&entity, Some(Constraints::One(valid())), group("Group"))?;

    assert_eq!(violations.count(), 1);
    let constraint = violations.get(0)?.get_constraint();
    assert!(constraint.is_some_and(|c| c.downcast_ref::<Callback>().is_some()));
    Ok(())
}

#[test]
fn testAddCustomizedViolation() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    test.metadata()
        .add_constraint(callback(CallbackTarget::closure(|_, context, _| {
            context
                .build_violation("Message %param%")?
                .set_parameter("%param%", "value")
                .set_invalid_value(Value::string("Invalid value"))
                .set_plural(2)
                .set_code("42")
                .add_violation()
        })))?;

    let violations = test.validator.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 1);
    let violation = violations.get(0)?;
    assert_eq!(
        violation.get_message().to_php_string(),
        PhpString::from("Message value")
    );
    assert_eq!(
        violation.get_message_template(),
        PhpString::from("Message %param%")
    );
    let mut parameters = PhpArray::new();
    parameters.insert("%param%", Value::string("value"));
    assert_eq!(violation.get_parameters(), &parameters);
    assert_eq!(violation.get_property_path(), "");
    assert!(violation.get_root().identical(&entity));
    assert!(
        violation
            .get_invalid_value()
            .identical(&Value::string("Invalid value"))
    );
    assert_eq!(violation.get_plural(), Some(2));
    assert_eq!(violation.get_code(), Some("42"));
    Ok(())
}

#[test]
fn testNoDuplicateValidationIfClassConstraintInMultipleGroups() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    test.metadata()
        .add_constraint(callback_in(adds("Message"), &["Group 1", "Group 2"]))?;

    let violations = test.validator.validate(
        &entity,
        Some(Constraints::One(valid())),
        Some(Groups::from(["Group 1", "Group 2"])),
    )?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

#[test]
fn testNoDuplicateValidationIfPropertyConstraintInMultipleGroups() -> TestResult {
    let test = set_up();
    let entity = new_entity();

    test.metadata().add_property_constraint(
        "firstName",
        callback_in(adds("Message"), &["Group 1", "Group 2"]),
    )?;

    let violations = test.validator.validate(
        &entity,
        Some(Constraints::One(valid())),
        Some(Groups::from(["Group 1", "Group 2"])),
    )?;

    assert_eq!(violations.count(), 1);
    Ok(())
}

#[test]
fn testValidateFailsIfNoConstraintsAndNoObjectOrArray() {
    let test = set_up();

    let Err(error) = test.validate(&Value::string("Foobar"), None, None) else {
        panic!("expected RuntimeException");
    };

    assert!(matches!(error.class, Class::Runtime));
}

/// A mock `ObjectInitializerInterface` that counts its calls, checks the
/// object, and sets `initialized` to true when `sets` is true.
struct CountingInitializer {
    expected: Value,
    sets: bool,
    calls: AtomicUsize,
}

impl ObjectInitializerInterface for CountingInitializer {
    fn initialize(&self, object: &Object) -> Result<(), Error> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        assert!(Value::Object(object.clone()).identical(&self.expected));
        if self.sets {
            engine::write_property(object, "initialized", Value::Bool(true))
                .map_err(|thrown| Error::new(Class::Php(Box::new(thrown)), ""))?;
        }
        Ok(())
    }
}

#[test]
fn testInitializeObjectsOnFirstValidation() -> TestResult {
    let mut test = set_up();
    let entity = new_entity();
    set(&entity, "initialized", Value::Bool(false));

    // prepare initializers that set "initialized" to true
    let initializer1 = Arc::new(CountingInitializer {
        expected: entity.clone(),
        sets: true,
        calls: AtomicUsize::new(0),
    });
    let initializer2 = Arc::new(CountingInitializer {
        expected: entity.clone(),
        sets: false,
        calls: AtomicUsize::new(0),
    });

    test.validator = create_validator(
        test.metadata_factory.clone(),
        vec![initializer1.clone(), initializer2.clone()],
    );

    // prepare constraint which
    // * checks that "initialized" is set to true
    // * validates the object again
    test.metadata()
        .add_constraint(callback(CallbackTarget::closure(|object, context, _| {
            let Value::Object(entity) = object else {
                panic!("an object");
            };
            assert!(
                engine::read_property(entity, "initialized")
                    .unwrap_or_default()
                    .identical(&Value::Bool(true))
            );

            // validate again in same group
            let validator = context.get_validator();
            let mut contextual = validator.in_context(context);
            contextual.validate(object, None, None)?;

            // validate again in other group
            contextual.validate(object, None, group("SomeGroup"))
        })))?;

    test.validate(&entity, None, None)?;

    assert!(call_initialized(&entity));
    assert_eq!(initializer1.calls.load(Ordering::SeqCst), 1);
    assert_eq!(initializer2.calls.load(Ordering::SeqCst), 1);
    Ok(())
}

/// `$entity->initialized`.
fn call_initialized(entity: &Value) -> bool {
    match entity {
        Value::Object(object) => engine::read_property(object, "initialized")
            .unwrap_or_default()
            .identical(&Value::Bool(true)),
        _ => false,
    }
}

#[test]
fn testValidateTraverseNestedArrayByDefaultIfConstrainedWithoutCascading() -> TestResult {
    let test = set_up();
    let mut cascading_metadata = ClassMetadata::new(&fixture("CascadingEntity"));
    cascading_metadata.add_property_constraint(
        "children",
        shared(All::new(
            vec![Nested::Constraint(shared(Type::new(
                Some(TypeNames::from(fixture("CascadedChild").as_str())),
                None,
                Common::default(),
            )?))],
            Common::default(),
        )?),
    )?;
    let mut cascaded_metadata = ClassMetadata::new(&fixture("CascadedChild"));
    cascaded_metadata
        .add_property_constraint("name", shared(NotNull::new(None, Common::default())))?;
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(cascading_metadata));
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(cascaded_metadata));

    let entity = cascading_entity().value(&[])?;
    let children: PhpArray = (0_i64..)
        .zip([
            Value::new_object(StdClass::from_array(PhpArray::new())),
            cascaded_child().value(&[])?,
        ])
        .collect();
    set(&entity, "children", Value::Array(children));

    let violations = test.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 1);
    let constraint = violations.get(0)?.get_constraint();
    assert!(constraint.is_some_and(|c| c.downcast_ref::<Type>().is_some()));
    Ok(())
}

#[test]
fn testAccessCurrentObject() -> TestResult {
    use php2rs_compatibility_tools::value::Key;
    use php2rs_rustfony_validator::constraints::collection::{
        Collection, CollectionOptions, Field,
    };
    use php2rs_rustfony_validator::constraints::expression::{Expression, ExpressionOptions};

    let test = set_up();
    let called = Arc::new(AtomicUsize::new(0));
    let entity = new_entity();
    set(&entity, "firstName", Value::from("Bernhard"));
    set(
        &entity,
        "data",
        array([("firstName", Value::from("Bernhard"))]),
    );

    let Value::Object(entity_object) = &entity else {
        return Err(Error::new(Class::InvalidArgument, "an object").into());
    };
    let expected = Arc::as_ptr(entity_object).cast::<()>() as usize;
    let callback_target = || {
        let called = Arc::clone(&called);
        CallbackTarget::closure(move |_, context, _| {
            called.fetch_add(1, Ordering::SeqCst);
            assert_eq!(
                context
                    .get_object()
                    .map(|o| Arc::as_ptr(o).cast::<()>() as usize),
                Some(expected)
            );
            Ok(())
        })
    };

    test.metadata()
        .add_constraint(callback(callback_target()))?;
    test.metadata()
        .add_property_constraint("firstName", callback(callback_target()))?;
    let expression: php2rs_rustfony_validator::ConstraintRef =
        shared(Expression::new(ExpressionOptions {
            expression: Some("value == this.firstName".into()),
            ..ExpressionOptions::default()
        })?);
    test.metadata().add_property_constraint(
        "data",
        shared(Collection::new(
            Some(vec![(Key::from("firstName"), Field::from(expression))]),
            CollectionOptions::default(),
        )?),
    )?;

    test.validate(&entity, None, None)?;

    assert!(called.load(Ordering::SeqCst) > 0);
    Ok(())
}

/// `new CascadingEntity()` with `requiredChild` (and `optionalChild`
/// when asked) set, the `children` given, and `CascadingEntity::$staticChild`
/// set to a new `CascadedChild`.
fn cascading_entity_with(optional_child: bool, children: Vec<Value>) -> Result<Value, Error> {
    let entity = cascading_entity().value(&[])?;
    set(&entity, "requiredChild", cascaded_child().value(&[])?);
    if optional_child {
        set(&entity, "optionalChild", cascaded_child().value(&[])?);
    }
    set(&entity, "children", Value::Array(PhpArray::list(children)));
    symfony_type_info::class_table::set_static_property(
        &fixture("CascadingEntity"),
        "staticChild",
        cascaded_child().value(&[])?,
    );
    Ok(entity)
}

/// `CascadingEntity::$staticChild = null`.
fn reset_static_child() {
    symfony_type_info::class_table::set_static_property(
        &fixture("CascadingEntity"),
        "staticChild",
        Value::Null,
    );
}

/// The three `NotNull` violations at `requiredChild.name`,
/// `staticChild.name` and `children[0].name`.
fn assert_cascaded_violations(
    violations: &php2rs_rustfony_validator::constraint_violation_list::ConstraintViolationList,
) -> TestResult {
    assert_eq!(violations.count(), 3);
    for i in 0..3 {
        let constraint = violations.get(i)?.get_constraint();
        assert!(constraint.is_some_and(|c| c.downcast_ref::<NotNull>().is_some()));
    }
    assert_eq!(violations.get(0)?.get_property_path(), "requiredChild.name");
    assert_eq!(violations.get(1)?.get_property_path(), "staticChild.name");
    assert_eq!(violations.get(2)?.get_property_path(), "children[0].name");
    Ok(())
}

fn cascaded_child_metadata() -> Result<Arc<SharedClassMetadata>, Error> {
    let mut metadata = ClassMetadata::new(&fixture("CascadedChild"));
    metadata.add_property_constraint("name", shared(NotNull::new(None, Common::default())))?;
    Ok(SharedClassMetadata::new(metadata))
}

#[test]
fn testValidateDoNotCascadeNestedObjectsAndArraysByDefault() -> TestResult {
    let test = set_up();
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(ClassMetadata::new(&fixture(
            "CascadingEntity",
        ))));
    test.metadata_factory
        .add_metadata(&cascaded_child_metadata()?);

    let entity = cascading_entity_with(true, vec![cascaded_child().value(&[])?])?;

    let violations = test.validate(&entity, None, None)?;

    assert_eq!(violations.count(), 0);

    reset_static_child();
    Ok(())
}

#[test]
fn testValidateCascadeWithValid() -> TestResult {
    let test = set_up();
    let mut cascading_metadata = ClassMetadata::new(&fixture("CascadingEntity"));
    for property in ["requiredChild", "optionalChild", "staticChild", "children"] {
        cascading_metadata.add_property_constraint(property, valid())?;
    }
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(cascading_metadata));
    test.metadata_factory
        .add_metadata(&cascaded_child_metadata()?);

    let entity = cascading_entity_with(false, vec![cascaded_child().value(&[])?, Value::Null])?;

    let violations = test.validate(&entity, None, None)?;

    assert_cascaded_violations(&violations)?;

    reset_static_child();
    Ok(())
}

#[test]
fn testValidateWithExplicitCascade() -> TestResult {
    let test = set_up();
    let mut cascading_metadata = ClassMetadata::new(&fixture("CascadingEntity"));
    cascading_metadata.add_constraint(shared(Cascade::new(Vec::new())))?;
    test.metadata_factory
        .add_metadata(&SharedClassMetadata::new(cascading_metadata));
    test.metadata_factory
        .add_metadata(&cascaded_child_metadata()?);

    let entity = cascading_entity_with(false, vec![cascaded_child().value(&[])?, Value::Null])?;

    let violations = test.validate(&entity, None, None)?;

    assert_cascaded_violations(&violations)?;

    reset_static_child();
    Ok(())
}
