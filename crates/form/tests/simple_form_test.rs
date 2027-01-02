//! Port of SimpleFormTest.php.
//!
//! Upstream: symfony/form Tests/SimpleFormTest.php

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_form::data_mapper_interface::DataMapperRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::form_builder_interface::{
    BuilderChild, FormBuilderInterface, FormBuilderRef,
};
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_event::{FormEvent, listener};
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::{Child, FormRef, form_of};
use php2rs_rustfony_form::request_handler_interface::{RequestHandlerInterface, RequestHandlerRef};
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::resolved_form_type_interface::ResolvedFormTypeRef;
use php2rs_rustfony_form::{
    Callable, Form, FormBuilder, FormConfigBuilder, FormError, FormFactory, FormRegistry, FormView,
    FormViewRef, form_events, php,
};
use symfony_event_dispatcher::{EventDispatcher, Listener};
use symfony_property_access::PropertyPath;

use crate::common::{assert_array_is_rejected, assert_exception};
use crate::fixtures::fixed_data_transformer::FixedDataTransformer;
use crate::fixtures::fixed_filter_listener::FixedFilterListener;
use crate::fixtures::map::Map;
use crate::mocks::MockType;

/// `SimpleFormTest_Countable`.
#[derive(Debug)]
struct CountableData(i64);

impl PhpObject for CountableData {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\SimpleFormTest_Countable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case("Countable")
    }

    fn methods(&self) -> Vec<String> {
        vec!["count".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        name.eq_ignore_ascii_case("count")
            .then_some(Ok(Value::Int(self.0)))
    }
}

/// `SimpleFormTest_Traversable`.
#[derive(Debug)]
struct TraversableData(i64);

impl PhpObject for TraversableData {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Form\\Tests\\SimpleFormTest_Traversable"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        ["IteratorAggregate", "Traversable"]
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn traverse(&self) -> Option<Result<Vec<(Value, Value)>, Thrown>> {
        Some(Ok((0..self.0)
            .map(|i| (Value::Int(i), Value::from("Foo")))
            .collect()))
    }
}

/// `new FormFactory(new FormRegistry([], new ResolvedFormTypeFactory()))`.
fn factory() -> FormFactoryRef {
    FormFactory::new(Arc::new(FormRegistry::new(
        Vec::new(),
        Arc::new(ResolvedFormTypeFactory),
    )))
}

/// `getBuilder($name, $dataClass, $options)`.
fn builder_with(name: Option<&str>, data_class: Option<&str>) -> Result<Arc<FormBuilder>, Error> {
    FormBuilder::new(
        name,
        data_class,
        Arc::new(EventDispatcher::new()),
        factory(),
        PhpArray::new(),
    )
}

/// `getBuilder()`.
fn builder() -> Result<Arc<FormBuilder>, Error> {
    builder_with(Some("name"), None)
}

/// `createForm()`.
fn create_form() -> Result<FormRef, Error> {
    builder()?.get_form()
}

/// `new FormConfigBuilder($name, $dataClass, new EventDispatcher())`.
fn config(name: &str, data_class: Option<&str>) -> Result<Arc<FormConfigBuilder>, Error> {
    Ok(Arc::new(FormConfigBuilder::new(
        Some(name),
        data_class,
        Arc::new(EventDispatcher::new()),
        PhpArray::new(),
    )?))
}

/// `new Form($config)`.
fn form(config: &Arc<FormConfigBuilder>) -> Result<FormRef, Error> {
    Ok(Form::new(Arc::clone(config) as _)?)
}

/// `new FixedDataTransformer($mapping)`.
fn fixed<const N: usize>(mapping: [(&str, &str); N]) -> Arc<FixedDataTransformer> {
    Arc::new(FixedDataTransformer::new(mapping))
}

/// A compound builder with a data mapper.
fn compound(builder: Arc<FormBuilder>) -> Result<Arc<FormBuilder>, Error> {
    builder.set_compound(true)?;
    builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
    Ok(builder)
}

/// `$form->getData()` and the others are `assertSame($value)` strings.
#[track_caller]
fn assert_string(expected: &str, actual: &Value) {
    assert!(
        Value::from(expected).identical(actual),
        "{actual:?} is not '{expected}'"
    );
}

/// A listener that runs `f` and ignores the event.
fn plain(f: impl Fn() + Send + Sync + 'static) -> Listener {
    listener(move |_| {
        f();
        Ok(())
    })
}

/// `provideFormNames()`.
#[test]
fn testGetPropertyPath() -> Result<(), Error> {
    let cases: [(Option<&str>, Option<&str>); 5] = [
        (None, None),
        (Some(""), None),
        (Some("0"), Some("0")),
        (Some("0"), Some("0")),
        (Some("name"), Some("name")),
    ];
    for (name, path) in cases {
        let config = Arc::new(FormConfigBuilder::new(
            name,
            None,
            Arc::new(EventDispatcher::new()),
            PhpArray::new(),
        )?);
        let form = form(&config)?;
        let expected = match path {
            Some(path) => Some(PropertyPath::new(path).map_err(|e| Error::php(e.to_thrown()))?),
            None => None,
        };
        assert_eq!(expected, form.get_property_path());
    }
    Ok(())
}

#[test]
fn testDataIsInitializedToConfiguredValue() -> Result<(), Error> {
    let config = config("name", None)?;
    config.add_view_transformer(fixed([("foo", "bar")]), false)?;
    config.add_model_transformer(fixed([("default", "foo")]), false)?;
    config.set_data(Value::from("default"))?;
    let form = form(&config)?;

    assert_string("default", &form.get_data()?);
    assert_string("foo", &form.get_norm_data()?);
    assert_string("bar", &form.get_view_data()?);
    Ok(())
}

#[test]
fn testDataTransformationFailure() -> Result<(), Error> {
    let config = config("name", None)?;
    config.add_view_transformer(fixed([("foo", "bar")]), false)?;
    config.add_model_transformer(fixed([("default", "foo")]), false)?;
    config.set_data(Value::from("arg"))?;
    let form = form(&config)?;

    let error = form.get_data().err();
    assert_exception(
        "TransformationFailedException",
        error.clone().map_or(Ok(()), Err),
    );
    assert_eq!(
        Some("Unable to transform data for property path \"name\": No mapping for value \"arg\""),
        error.as_ref().map(|e| e.message.as_str())
    );
    Ok(())
}

// https://github.com/symfony/symfony/commit/d4f4038f6daf7cf88ca7c7ab089473cce5ebf7d8#commitcomment-1632879
#[test]
fn testDataIsInitializedFromSubmit() -> Result<(), Error> {
    let pre_set_data = Arc::new(AtomicBool::new(false));
    let pre_submit = Arc::new(AtomicBool::new(false));
    let config = config("name", None)?;
    {
        let (set, submit) = (Arc::clone(&pre_set_data), Arc::clone(&pre_submit));
        config.add_event_listener(
            form_events::PRE_SET_DATA,
            plain(move || set.store(!submit.load(Ordering::SeqCst), Ordering::SeqCst)),
            0,
        )?;
    }
    {
        let (set, submit) = (Arc::clone(&pre_set_data), Arc::clone(&pre_submit));
        config.add_event_listener(
            form_events::PRE_SUBMIT,
            plain(move || submit.store(set.load(Ordering::SeqCst), Ordering::SeqCst)),
            0,
        )?;
    }
    let form = form(&config)?;

    // no call to setData() or similar where the object would be
    // initialized otherwise
    form.submit(Value::from("foobar"), true)?;

    assert!(pre_set_data.load(Ordering::SeqCst));
    assert!(pre_submit.load(Ordering::SeqCst));
    Ok(())
}

// https://github.com/symfony/symfony/pull/7789
#[test]
fn testFalseIsConvertedToNull() -> Result<(), Error> {
    let passed_data_is_null = Arc::new(AtomicBool::new(false));
    let config = config("name", None)?;
    {
        let passed = Arc::clone(&passed_data_is_null);
        config.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(move |event: &mut FormEvent| {
                passed.store(matches!(event.get_data(), Value::Null), Ordering::SeqCst);
                Ok(())
            }),
            0,
        )?;
    }
    let form = form(&config)?;
    form.submit(Value::Bool(false), true)?;

    assert!(passed_data_is_null.load(Ordering::SeqCst));
    assert!(form.is_valid()?);
    assert!(matches!(form.get_data()?, Value::Null));
    Ok(())
}

#[test]
fn testSubmitThrowsExceptionIfAlreadySubmitted() -> Result<(), Error> {
    let form = create_form()?;
    form.submit(Value::from(PhpArray::new()), true)?;
    assert_exception(
        "AlreadySubmittedException",
        form.submit(Value::from(PhpArray::new()), true),
    );
    Ok(())
}

#[test]
fn testSubmitIsIgnoredIfDisabled() -> Result<(), Error> {
    let builder = builder()?;
    builder.set_disabled(true)?;
    builder.set_data(Value::from("initial"))?;
    let form = builder.get_form()?;
    form.submit(Value::from("new"), true)?;

    assert_string("initial", &form.get_data()?);
    assert!(form.is_submitted());
    Ok(())
}

/// A parent and a child with the `required` settings, and the child's
/// `isRequired()`.
fn required([parent_required, child_required]: [bool; 2]) -> Result<bool, Error> {
    let parent = builder()?;
    parent.set_required(parent_required)?;
    let parent = parent.get_form()?;
    let child = builder()?;
    child.set_required(child_required)?;
    let child = child.get_form()?;
    child.set_parent(Some(&parent))?;
    Ok(child.is_required())
}

#[test]
fn testNeverRequiredIfParentNotRequired() -> Result<(), Error> {
    assert!(!required([false, true])?);
    Ok(())
}

#[test]
fn testRequired() -> Result<(), Error> {
    assert!(required([true, true])?);
    Ok(())
}

#[test]
fn testNotRequired() -> Result<(), Error> {
    assert!(!required([true, false])?);
    Ok(())
}

/// `getDisabledStates()`: parent, button, result.
const DISABLED_STATES: [(bool, bool, bool); 4] = [
    (true, true, true),
    (true, false, true),
    (false, true, true),
    (false, false, false),
];

#[test]
fn testAlwaysDisabledIfParentDisabled() -> Result<(), Error> {
    for (parent_disabled, disabled, result) in DISABLED_STATES {
        let parent = builder()?;
        parent.set_disabled(parent_disabled)?;
        let parent = parent.get_form()?;
        let child = builder()?;
        child.set_disabled(disabled)?;
        let child = child.get_form()?;
        child.set_parent(Some(&parent))?;
        assert_eq!(result, child.is_disabled());
    }
    Ok(())
}

#[test]
fn testGetRootReturnsRootOfParent() -> Result<(), Error> {
    let form = create_form()?;
    let root = create_form()?;
    let parent = create_form()?;
    parent.set_parent(Some(&root))?;
    form.set_parent(Some(&parent))?;
    assert!(Arc::ptr_eq(&root, &form.get_root()));
    Ok(())
}

#[test]
fn testGetRootReturnsSelfIfNoParent() -> Result<(), Error> {
    let form = create_form()?;
    assert!(Arc::ptr_eq(&form, &form.get_root()));
    Ok(())
}

#[test]
fn testEmptyIfEmptyArray() -> Result<(), Error> {
    let form = create_form()?;
    form.set_data(Value::from(PhpArray::new()))?;
    assert!(form.is_empty()?);
    Ok(())
}

/// A form with the data class of `data`, and the data set.
fn form_with_object(data: Value) -> Result<FormRef, Error> {
    let class = data.as_object().map_or_default(|o| o.class().to_owned());
    php::declare_class(&class);
    let form = form(&config("name", Some(&class))?)?;
    form.set_data(data)?;
    Ok(form)
}

#[test]
fn testEmptyIfEmptyCountable() -> Result<(), Error> {
    assert!(form_with_object(Value::new_object(CountableData(0)))?.is_empty()?);
    Ok(())
}

#[test]
fn testNotEmptyIfFilledCountable() -> Result<(), Error> {
    assert!(!form_with_object(Value::new_object(CountableData(1)))?.is_empty()?);
    Ok(())
}

#[test]
fn testEmptyIfEmptyTraversable() -> Result<(), Error> {
    assert!(form_with_object(Value::new_object(TraversableData(0)))?.is_empty()?);
    Ok(())
}

#[test]
fn testNotEmptyIfFilledTraversable() -> Result<(), Error> {
    assert!(!form_with_object(Value::new_object(TraversableData(1)))?.is_empty()?);
    Ok(())
}

#[test]
fn testEmptyIfNull() -> Result<(), Error> {
    let form = create_form()?;
    form.set_data(Value::Null)?;
    assert!(form.is_empty()?);
    Ok(())
}

#[test]
fn testEmptyIfEmptyString() -> Result<(), Error> {
    let form = create_form()?;
    form.set_data(Value::from(""))?;
    assert!(form.is_empty()?);
    Ok(())
}

#[test]
fn testNotEmptyIfText() -> Result<(), Error> {
    let form = create_form()?;
    form.set_data(Value::from("foobar"))?;
    assert!(!form.is_empty()?);
    Ok(())
}

#[test]
fn testValidIfSubmitted() -> Result<(), Error> {
    let form = builder()?.get_form()?;
    form.submit(Value::from("foobar"), true)?;
    assert!(form.is_valid()?);
    Ok(())
}

#[test]
fn testValidIfSubmittedAndDisabled() -> Result<(), Error> {
    let builder = builder()?;
    builder.set_disabled(true)?;
    let form = builder.get_form()?;
    form.submit(Value::from("foobar"), true)?;
    assert!(form.is_valid()?);
    Ok(())
}

#[test]
fn testNotValidIfErrors() -> Result<(), Error> {
    let form = builder()?.get_form()?;
    form.submit(Value::from("foobar"), true)?;
    form.add_error(FormError::message("Error!"))?;
    assert!(!form.is_valid()?);
    Ok(())
}

#[test]
fn testHasErrors() -> Result<(), Error> {
    let form = create_form()?;
    form.add_error(FormError::message("Error!"))?;
    assert_eq!(1, form.get_errors(false, true)?.count());
    Ok(())
}

#[test]
fn testHasNoErrors() -> Result<(), Error> {
    assert_eq!(0, create_form()?.get_errors(false, true)?.count());
    Ok(())
}

#[test]
fn testSetParentThrowsExceptionIfAlreadySubmitted() -> Result<(), Error> {
    let form = create_form()?;
    form.submit(Value::from(PhpArray::new()), true)?;
    let parent = builder_with(Some("parent"), None)?.get_form()?;
    assert_exception("AlreadySubmittedException", form.set_parent(Some(&parent)));
    Ok(())
}

#[test]
fn testSubmitted() -> Result<(), Error> {
    let form = builder()?.get_form()?;
    form.submit(Value::from("foobar"), true)?;
    assert!(form.is_submitted());
    Ok(())
}

#[test]
fn testNotSubmitted() -> Result<(), Error> {
    assert!(!create_form()?.is_submitted());
    Ok(())
}

#[test]
fn testSetDataThrowsExceptionIfAlreadySubmitted() -> Result<(), Error> {
    let form = create_form()?;
    form.submit(Value::from(PhpArray::new()), true)?;
    assert_exception("AlreadySubmittedException", form.set_data(Value::Null));
    Ok(())
}

#[test]
fn testSetDataClonesObjectIfNotByReference() -> Result<(), Error> {
    let data = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
    let builder = builder_with(Some("name"), Some("stdClass"))?;
    builder.set_by_reference(false)?;
    let form = builder.get_form()?;
    form.set_data(data.clone())?;

    assert!(!data.identical(&form.get_data()?));
    assert!(crate::common::equals(&data, &form.get_data()?));
    Ok(())
}

#[test]
fn testSetDataDoesNotCloneObjectIfByReference() -> Result<(), Error> {
    let data = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
    let builder = builder_with(Some("name"), Some("stdClass"))?;
    builder.set_by_reference(true)?;
    let form = builder.get_form()?;
    form.set_data(data.clone())?;

    assert!(data.identical(&form.get_data()?));
    Ok(())
}

/// `assertEquals($expected, $actual)` for a string.
#[track_caller]
fn assert_equals_string(expected: &str, actual: &Value) {
    crate::common::assert_equals(&Value::from(expected), actual);
}

/// A transformer with `'' => ''` and the other pairs.
fn fixed_empty<const N: usize>(mapping: [(&str, &str); N]) -> Arc<FixedDataTransformer> {
    let mut array = arr!["" => ""];
    for (key, value) in mapping {
        array.insert(Key::from_bytes(key.as_bytes()), Value::from(value));
    }
    Arc::new(FixedDataTransformer::from_array(array))
}

#[test]
fn testSetDataExecutesTransformationChain() -> Result<(), Error> {
    // use real event dispatcher now
    let builder = builder()?;
    builder.add_event_subscriber(Arc::new(FixedFilterListener::new(
        arr![],
        arr![],
        arr!["app" => "filtered"],
    )))?;
    builder.add_model_transformer(fixed_empty([("filtered", "norm")]), false)?;
    builder.add_view_transformer(fixed_empty([("norm", "client")]), false)?;
    let form = builder.get_form()?;

    form.set_data(Value::from("app"))?;

    assert_equals_string("filtered", &form.get_data()?);
    assert_equals_string("norm", &form.get_norm_data()?);
    assert_equals_string("client", &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSetDataExecutesViewTransformersInOrder() -> Result<(), Error> {
    let builder = builder()?;
    builder.add_view_transformer(fixed_empty([("first", "second")]), false)?;
    builder.add_view_transformer(fixed_empty([("second", "third")]), false)?;
    let form = builder.get_form()?;

    form.set_data(Value::from("first"))?;

    assert_equals_string("third", &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSetDataExecutesModelTransformersInReverseOrder() -> Result<(), Error> {
    let builder = builder()?;
    builder.add_model_transformer(fixed_empty([("second", "third")]), false)?;
    builder.add_model_transformer(fixed_empty([("first", "second")]), false)?;
    let form = builder.get_form()?;

    form.set_data(Value::from("first"))?;

    assert_equals_string("third", &form.get_norm_data()?);
    Ok(())
}

// When there is no data transformer, the data must have the same format
// in all three representations
#[test]
fn testSetDataConvertsScalarToStringIfNoTransformer() -> Result<(), Error> {
    let form = create_form()?;

    form.set_data(Value::Int(1))?;

    assert_string("1", &form.get_data()?);
    assert_string("1", &form.get_norm_data()?);
    assert_string("1", &form.get_view_data()?);
    Ok(())
}

// Data in client format should, if possible, always be a string to
// facilitate differentiation between '0' and ''
#[test]
fn testSetDataConvertsScalarToStringIfOnlyModelTransformer() -> Result<(), Error> {
    let builder = builder()?;
    builder.add_model_transformer(
        Arc::new(FixedDataTransformer::from_array(
            arr!["" => "", 1_i64 => 23_i64],
        )),
        false,
    )?;
    let form = builder.get_form()?;

    form.set_data(Value::Int(1))?;

    assert!(Value::Int(1).identical(&form.get_data()?));
    assert!(Value::Int(23).identical(&form.get_norm_data()?));
    assert_string("23", &form.get_view_data()?);
    Ok(())
}

// NULL remains NULL in app and norm format to remove the need to treat
// empty values and NULL explicitly in the application
#[test]
fn testSetDataConvertsNullToStringIfNoTransformer() -> Result<(), Error> {
    let form = create_form()?;

    form.set_data(Value::Null)?;

    assert!(matches!(form.get_data()?, Value::Null));
    assert!(matches!(form.get_norm_data()?, Value::Null));
    assert_string("", &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSetDataIsIgnoredIfDataIsLocked() -> Result<(), Error> {
    let builder = builder()?;
    builder.set_data(Value::from("default"))?;
    builder.set_data_locked(true)?;
    let form = builder.get_form()?;

    form.set_data(Value::from("foobar"))?;

    assert_string("default", &form.get_data()?);
    Ok(())
}

#[test]
fn testPreSetDataChangesDataIfDataIsLocked() -> Result<(), Error> {
    let config = config("name", None)?;
    config.set_data(Value::from("default"))?;
    config.set_data_locked(true)?;
    config.add_event_listener(
        form_events::PRE_SET_DATA,
        listener(|event: &mut FormEvent| event.set_data(Value::from("foobar"))),
        0,
    )?;
    let form = form(&config)?;

    assert_string("foobar", &form.get_data()?);
    assert_string("foobar", &form.get_norm_data()?);
    assert_string("foobar", &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitConvertsEmptyToNullIfNoTransformer() -> Result<(), Error> {
    let form = create_form()?;

    form.submit(Value::from(""), true)?;

    assert!(matches!(form.get_data()?, Value::Null));
    assert!(matches!(form.get_norm_data()?, Value::Null));
    assert_string("", &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitExecutesTransformationChain() -> Result<(), Error> {
    // use real event dispatcher now
    let builder = builder()?;
    builder.add_event_subscriber(Arc::new(FixedFilterListener::new(
        arr!["client" => "filteredclient"],
        arr!["norm" => "filterednorm"],
        arr![],
    )))?;
    builder.add_view_transformer(
        // direction is reversed!
        fixed_empty([
            ("norm", "filteredclient"),
            ("filterednorm", "cleanedclient"),
        ]),
        false,
    )?;
    builder.add_model_transformer(
        // direction is reversed!
        fixed_empty([("app", "filterednorm")]),
        false,
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from("client"), true)?;

    assert_equals_string("app", &form.get_data()?);
    assert_equals_string("filterednorm", &form.get_norm_data()?);
    assert_equals_string("cleanedclient", &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitExecutesViewTransformersInReverseOrder() -> Result<(), Error> {
    let builder = builder()?;
    builder.add_view_transformer(fixed_empty([("third", "second")]), false)?;
    builder.add_view_transformer(fixed_empty([("second", "first")]), false)?;
    let form = builder.get_form()?;

    form.submit(Value::from("first"), true)?;

    assert_equals_string("third", &form.get_norm_data()?);
    Ok(())
}

#[test]
fn testSubmitExecutesModelTransformersInOrder() -> Result<(), Error> {
    let builder = builder()?;
    builder.add_model_transformer(fixed_empty([("second", "first")]), false)?;
    builder.add_model_transformer(fixed_empty([("third", "second")]), false)?;
    let form = builder.get_form()?;

    form.submit(Value::from("first"), true)?;

    assert_equals_string("third", &form.get_data()?);
    Ok(())
}

#[test]
fn testSynchronizedByDefault() -> Result<(), Error> {
    assert!(create_form()?.is_synchronized());
    Ok(())
}

#[test]
fn testSynchronizedAfterSubmission() -> Result<(), Error> {
    let form = create_form()?;
    form.submit(Value::from("foobar"), true)?;
    assert!(form.is_synchronized());
    Ok(())
}

#[test]
fn testNotSynchronizedIfViewReverseTransformationFailed() -> Result<(), Error> {
    let builder = builder()?;
    builder.add_view_transformer(fixed_empty([]), false)?;
    let form = builder.get_form()?;

    form.submit(Value::from("foobar"), true)?;

    assert!(!form.is_synchronized());
    Ok(())
}

#[test]
fn testNotSynchronizedIfModelReverseTransformationFailed() -> Result<(), Error> {
    let builder = builder()?;
    builder.add_model_transformer(fixed_empty([]), false)?;
    let form = builder.get_form()?;

    form.submit(Value::from("foobar"), true)?;

    assert!(!form.is_synchronized());
    Ok(())
}

#[test]
fn testEmptyDataCreatedBeforeTransforming() -> Result<(), Error> {
    let builder = builder()?;
    builder.set_empty_data(Value::from("foo"))?;
    // direction is reversed!
    builder.add_view_transformer(fixed_empty([("bar", "foo")]), false)?;
    let form = builder.get_form()?;

    form.submit(Value::from(""), true)?;

    assert_equals_string("bar", &form.get_data()?);
    Ok(())
}

#[test]
fn testEmptyDataFromClosure() -> Result<(), Error> {
    let builder = builder()?;
    builder.set_empty_data(
        Callable::new(|arguments| {
            // the form instance is passed to the closure to allow use
            // of form data when creating the empty value
            assert!(arguments.first().and_then(form_of).is_some());
            Ok(Value::from("foo"))
        })
        .to_value(),
    )?;
    // direction is reversed!
    builder.add_view_transformer(fixed_empty([("bar", "foo")]), false)?;
    let form = builder.get_form()?;

    form.submit(Value::from(""), true)?;

    assert_equals_string("bar", &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitResetsErrors() -> Result<(), Error> {
    let form = create_form()?;
    form.add_error(FormError::message("Error!"))?;
    form.submit(Value::from("foobar"), true)?;

    assert_eq!(0, form.get_errors(false, true)?.count());
    Ok(())
}

/// `getBuilder()->setType($type)->getForm()`.
fn form_with_type(type_: &Arc<MockType>) -> Result<FormRef, Error> {
    let builder = builder()?;
    builder.set_type(Arc::clone(type_) as ResolvedFormTypeRef)?;
    builder.get_form()
}

/// The parent view argument is the given view (or none).
fn same_view(expected: Option<&FormViewRef>, actual: Option<&FormViewRef>) -> bool {
    match (expected, actual) {
        (Some(expected), Some(actual)) => Arc::ptr_eq(expected, actual),
        (None, None) => true,
        _ => false,
    }
}

#[test]
fn testCreateView() -> Result<(), Error> {
    let view = FormView::new(None);
    let type_ = MockType::new(&view);
    let form = form_with_type(&type_)?;

    assert!(Arc::ptr_eq(&view, &form.create_view(None)?));
    let calls = type_.calls();
    assert_eq!(1, calls.len());
    assert!(calls.iter().all(|(f, _)| Arc::ptr_eq(f, &form)));
    Ok(())
}

#[test]
fn testCreateViewWithParent() -> Result<(), Error> {
    let view = FormView::new(None);
    let type_ = MockType::new(&view);
    let parent_view = FormView::new(None);
    let parent_type = MockType::new(&parent_view);
    let parent_form = form_with_type(&parent_type)?;
    let form = form_with_type(&type_)?;
    form.set_parent(Some(&parent_form))?;

    assert!(Arc::ptr_eq(&view, &form.create_view(None)?));
    assert_eq!(1, parent_type.calls().len());
    let calls = type_.calls();
    assert_eq!(1, calls.len());
    assert!(
        calls
            .iter()
            .all(|(f, p)| Arc::ptr_eq(f, &form) && same_view(Some(&parent_view), p.as_ref()))
    );
    Ok(())
}

#[test]
fn testCreateViewWithExplicitParent() -> Result<(), Error> {
    let view = FormView::new(None);
    let type_ = MockType::new(&view);
    let parent_view = FormView::new(None);
    let form = form_with_type(&type_)?;

    assert!(Arc::ptr_eq(&view, &form.create_view(Some(&parent_view))?));
    let calls = type_.calls();
    assert_eq!(1, calls.len());
    assert!(
        calls
            .iter()
            .all(|(f, p)| Arc::ptr_eq(f, &form) && same_view(Some(&parent_view), p.as_ref()))
    );
    Ok(())
}

#[test]
fn testFormCanHaveEmptyName() -> Result<(), Error> {
    let form = builder_with(Some(""), None)?.get_form()?;
    assert_eq!("", form.get_name());
    Ok(())
}

#[test]
fn testSetNullParentWorksWithEmptyName() -> Result<(), Error> {
    let form = builder_with(Some(""), None)?.get_form()?;
    form.set_parent(None)?;
    assert!(form.get_parent().is_none());
    Ok(())
}

/// The error of `result` has the class and the message.
#[track_caller]
fn assert_error<T: std::fmt::Debug>(class: &str, message: &str, result: Result<T, Error>) {
    let message_of = result.as_ref().err().map(|e| e.message.clone());
    assert_exception(class, result);
    assert_eq!(Some(message), message_of.as_deref());
}

#[test]
fn testFormCannotHaveEmptyNameNotInRootLevel() -> Result<(), Error> {
    let builder = compound(builder()?)?;
    builder.add(
        BuilderChild::Builder(builder_with(Some(""), None)? as FormBuilderRef),
        None,
        PhpArray::new(),
    )?;
    assert_error(
        "LogicException",
        "A form with an empty name cannot have a parent form.",
        builder.get_form().map(drop),
    );
    Ok(())
}

/// `new PropertyPath($path)`.
fn path(path: &str) -> Result<Option<PropertyPath>, Error> {
    PropertyPath::new(path)
        .map(Some)
        .map_err(|e| Error::php(e.to_thrown()))
}

#[test]
fn testGetPropertyPathReturnsConfiguredPath() -> Result<(), Error> {
    let builder = builder()?;
    builder.set_property_path(path("address.street")?)?;
    let form = builder.get_form()?;

    assert_eq!(path("address.street")?, form.get_property_path());
    Ok(())
}

/// `$parent->add($form)`.
fn add(parent: &FormRef, form: &FormRef) -> Result<(), Error> {
    parent.add(Child::Form(Arc::clone(form)), None, &PhpArray::new())
}

// see https://github.com/symfony/symfony/issues/3903
#[test]
fn testGetPropertyPathDefaultsToNameIfParentHasDataClass() -> Result<(), Error> {
    let parent = compound(builder_with(None, Some("stdClass"))?)?.get_form()?;
    let form = builder()?.get_form()?;
    add(&parent, &form)?;

    assert_eq!(path("name")?, form.get_property_path());
    Ok(())
}

// see https://github.com/symfony/symfony/issues/3903
#[test]
fn testGetPropertyPathDefaultsToIndexedNameIfParentDataClassIsNull() -> Result<(), Error> {
    let parent = compound(builder()?)?.get_form()?;
    let form = builder()?.get_form()?;
    add(&parent, &form)?;

    assert_eq!(path("[name]")?, form.get_property_path());
    Ok(())
}

/// A compound builder that inherits its data.
fn inheriting() -> Result<FormRef, Error> {
    let builder = compound(builder()?)?;
    builder.set_inherit_data(true)?;
    builder.get_form()
}

#[test]
fn testGetPropertyPathDefaultsToNameIfFirstParentWithoutInheritDataHasDataClass()
-> Result<(), Error> {
    let grand_parent = compound(builder_with(None, Some("stdClass"))?)?.get_form()?;
    let parent = inheriting()?;
    let form = builder()?.get_form()?;
    add(&grand_parent, &parent)?;
    add(&parent, &form)?;

    assert_eq!(path("name")?, form.get_property_path());
    Ok(())
}

#[test]
fn testGetPropertyPathDefaultsToIndexedNameIfDataClassOfFirstParentWithoutInheritDataIsNull()
-> Result<(), Error> {
    let grand_parent = compound(builder()?)?.get_form()?;
    let parent = inheriting()?;
    let form = builder()?.get_form()?;
    add(&grand_parent, &parent)?;
    add(&parent, &form)?;

    assert_eq!(path("[name]")?, form.get_property_path());
    Ok(())
}

/// A form whose view transformer maps `'foo'` to `view`.
fn form_with_view(data_class: Option<&str>, view: &Value) -> Result<FormRef, Error> {
    let config = config("name", data_class)?;
    config.add_view_transformer(
        Arc::new(FixedDataTransformer::from_array(
            arr!["" => "", "foo" => view.clone()],
        )),
        false,
    )?;
    form(&config)
}

#[test]
fn testViewDataMayBeObjectIfDataClassIsNull() -> Result<(), Error> {
    let object = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
    let form = form_with_view(None, &object)?;

    form.set_data(Value::from("foo"))?;

    assert!(object.identical(&form.get_view_data()?));
    Ok(())
}

#[test]
fn testViewDataMayBeArrayAccessIfDataClassIsNull() -> Result<(), Error> {
    let array_access = Map::object();
    let form = form_with_view(None, &array_access)?;

    form.set_data(Value::from("foo"))?;

    assert!(array_access.identical(&form.get_view_data()?));
    Ok(())
}

#[test]
fn testViewDataMustBeObjectIfDataClassIsSet() -> Result<(), Error> {
    let form = form_with_view(Some("stdClass"), &Value::from(arr!["bar" => "baz"]))?;
    assert_exception("LogicException", form.set_data(Value::from("foo")));
    Ok(())
}

/// A `stdClass` form with a `PRE_SET_DATA` listener that calls `f` on the
/// form.
fn form_with_pre_set_data(
    f: impl Fn(&FormRef) -> Result<(), Error> + Send + Sync + 'static,
) -> Result<FormRef, Error> {
    let config = config("name", Some("stdClass"))?;
    config.add_event_listener(
        form_events::PRE_SET_DATA,
        listener(move |event: &mut FormEvent| f(event.get_form())),
        0,
    )?;
    form(&config)
}

#[test]
fn testSetDataCannotInvokeItself() -> Result<(), Error> {
    // Cycle detection to prevent endless loops
    let form = form_with_pre_set_data(|form| form.set_data(Value::from("bar")))?;
    assert_error(
        "RuntimeException",
        "A cycle was detected. Listeners to the PRE_SET_DATA event must not call setData(). You should call setData() on the FormEvent object instead.",
        form.set_data(Value::from("foo")),
    );
    Ok(())
}

#[test]
fn testSubmittingWrongDataIsIgnored() -> Result<(), Error> {
    let called = Arc::new(AtomicUsize::new(0));

    let child = builder_with(Some("child"), None)?;
    {
        let called = Arc::clone(&called);
        child.add_event_listener(
            form_events::PRE_SUBMIT,
            plain(move || {
                called.fetch_add(1, Ordering::SeqCst);
            }),
            0,
        )?;
    }

    let parent = compound(builder_with(Some("parent"), None)?)?;
    parent.add(
        BuilderChild::Builder(child as FormBuilderRef),
        None,
        PhpArray::new(),
    )?;
    let parent = parent.get_form()?;

    parent.submit(Value::from("not-an-array"), true)?;

    assert_eq!(
        0,
        called.load(Ordering::SeqCst),
        "PRE_SUBMIT event listeners are not called for wrong data"
    );
    Ok(())
}

/// `getBuilder('name', null, $options)`.
fn builder_with_options(options: PhpArray) -> Result<Arc<FormBuilder>, Error> {
    FormBuilder::new(
        Some("name"),
        None,
        Arc::new(EventDispatcher::new()),
        factory(),
        options,
    )
}

/// `$event->setData($event->getData()[$key])` before the submission.
fn submit_element(builder: &FormBuilder, key: &'static str) -> Result<(), Error> {
    builder.add_event_listener(
        form_events::PRE_SUBMIT,
        listener(move |event| {
            let element = match event.get_data() {
                Value::Array(data) => data.get(&Key::from(key)).cloned(),
                _ => None,
            };
            event.set_data(element.unwrap_or_default())
        }),
        0,
    )
}

/// Counts the calls of a `PRE_SUBMIT` listener.
fn count_pre_submit(builder: &FormBuilder) -> Result<Arc<AtomicUsize>, Error> {
    let called = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&called);
    builder.add_event_listener(
        form_events::PRE_SUBMIT,
        plain(move || {
            calls.fetch_add(1, Ordering::SeqCst);
        }),
        0,
    )?;
    Ok(called)
}

/// `['bar' => 'baz']`.
fn bar_baz() -> Value {
    Value::from(arr!["bar" => "baz"])
}

/// A native file upload.
fn native_upload() -> Value {
    Value::from(arr![
        "name" => "foo.jpg",
        "type" => "image/jpeg",
        "tmp_name" => "/tmp/foo",
        "error" => 0_i64,
        "size" => 3_i64,
    ])
}

#[test]
fn testArrayDataIsRejectedBeforeListenersByDefault() -> Result<(), Error> {
    let builder = builder()?;
    let called = count_pre_submit(&builder)?;
    let form = builder.get_form()?;

    form.submit(bar_baz(), true)?;

    assert_eq!(0, called.load(Ordering::SeqCst));
    assert_array_is_rejected(&form);
    Ok(())
}

#[test]
fn testPreSubmitListenersCanTurnArrayDataIntoScalarData() -> Result<(), Error> {
    let builder = builder_with_options(arr!["allow_array_submission" => true])?;
    submit_element(&builder, "bar")?;
    let form = builder.get_form()?;

    form.submit(bar_baz(), true)?;

    assert!(form.is_synchronized());
    assert_string("baz", &form.get_data()?);
    Ok(())
}

#[test]
fn testArrayDataKeptByPreSubmitListenersIsRejected() -> Result<(), Error> {
    let builder = builder_with_options(arr!["allow_array_submission" => true])?;
    let called = count_pre_submit(&builder)?;
    let form = builder.get_form()?;

    form.submit(bar_baz(), true)?;

    assert_eq!(1, called.load(Ordering::SeqCst));
    assert_array_is_rejected(&form);
    assert!(form.get_data()?.is_null());
    assert!(form.get_view_data()?.is_null());
    Ok(())
}

#[test]
fn testPreSubmitListenersCanTurnArrayDataIntoFileUploads() -> Result<(), Error> {
    let file = native_upload();
    let builder =
        builder_with_options(arr!["allow_array_submission" => true, "allow_file_upload" => true])?;
    submit_element(&builder, "upload")?;
    let form = builder.get_form()?;

    form.submit(Value::from(arr!["upload" => file.clone()]), true)?;

    assert!(form.is_synchronized());
    assert!(file.identical(&form.get_data()?));
    Ok(())
}

#[test]
fn testFileUploadSetByPreSubmitListenersIsRejectedWhenNotAllowed() -> Result<(), Error> {
    let builder =
        builder_with_options(arr!["allow_array_submission" => true, "allow_file_upload" => false])?;
    builder.add_event_listener(
        form_events::PRE_SUBMIT,
        listener(|event| event.set_data(native_upload())),
        0,
    )?;
    let form = builder.get_form()?;

    form.submit(bar_baz(), true)?;

    assert!(!form.is_synchronized());
    assert_eq!(
        Some("Submitted data was expected to be text or number, file upload given.".to_owned()),
        form.get_transformation_failure()
            .map(|failure| failure.message)
    );
    assert!(form.get_data()?.is_null());
    Ok(())
}

/// A `createMock(RequestHandlerInterface::class)` that records the calls
/// to `handleRequest()`.
#[derive(Default)]
struct MockRequestHandler {
    calls: Mutex<Vec<(FormRef, Value)>>,
}

impl RequestHandlerInterface for MockRequestHandler {
    fn handle_request(&self, form: &FormRef, request: &Value) -> Result<(), Error> {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push((Arc::clone(form), request.clone()));
        }
        Ok(())
    }

    fn is_file_upload(&self, _data: &Value) -> Result<bool, Error> {
        Ok(false)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn testHandleRequestForwardsToRequestHandler() -> Result<(), Error> {
    let handler = Arc::new(MockRequestHandler::default());

    let builder = builder()?;
    builder.set_request_handler(Arc::clone(&handler) as RequestHandlerRef)?;
    let form = builder.get_form()?;

    form.handle_request(&Value::from("REQUEST"))?;

    let calls = handler.calls.lock().map_or_default(|calls| calls.clone());
    assert_eq!(1, calls.len());
    assert!(
        calls
            .iter()
            .all(|(f, r)| Arc::ptr_eq(f, &form) && Value::from("REQUEST").identical(r))
    );
    Ok(())
}

#[test]
fn testFormInheritsParentData() -> Result<(), Error> {
    let name_form = inheriting()?;
    let first_name_form = builder_with(Some("firstName"), None)?.get_form()?;
    add(&name_form, &first_name_form)?;
    let last_name_form = builder_with(Some("lastName"), None)?.get_form()?;
    add(&name_form, &last_name_form)?;

    let root_form = compound(builder_with(Some(""), None)?)?.get_form()?;
    add(&root_form, &name_form)?;
    root_form.set_data(Value::from(
        arr!["firstName" => "Christian", "lastName" => "Flothmann"],
    ))?;

    assert_string("Christian", &first_name_form.get_data()?);
    assert_string("Christian", &first_name_form.get_norm_data()?);
    assert_string("Christian", &first_name_form.get_view_data()?);
    assert_string("Flothmann", &last_name_form.get_data()?);
    assert_string("Flothmann", &last_name_form.get_norm_data()?);
    assert_string("Flothmann", &last_name_form.get_view_data()?);
    Ok(())
}

/// `getBuilder()->setInheritData(true)->getForm()`.
fn inherit_data_form() -> Result<FormRef, Error> {
    let builder = builder()?;
    builder.set_inherit_data(true)?;
    builder.get_form()
}

#[test]
fn testInheritDataDisallowsSetData() -> Result<(), Error> {
    assert_exception(
        "RuntimeException",
        inherit_data_form()?.set_data(Value::from("foo")),
    );
    Ok(())
}

#[test]
fn testGetDataRequiresParentToBeSetIfInheritData() -> Result<(), Error> {
    assert_exception("RuntimeException", inherit_data_form()?.get_data());
    Ok(())
}

#[test]
fn testGetNormDataRequiresParentToBeSetIfInheritData() -> Result<(), Error> {
    assert_exception("RuntimeException", inherit_data_form()?.get_norm_data());
    Ok(())
}

#[test]
fn testGetViewDataRequiresParentToBeSetIfInheritData() -> Result<(), Error> {
    assert_exception("RuntimeException", inherit_data_form()?.get_view_data());
    Ok(())
}

#[test]
fn testPostSubmitDataIsNullIfInheritData() -> Result<(), Error> {
    let data_is_null = Arc::new(AtomicBool::new(false));
    let builder = builder()?;
    {
        let data_is_null = Arc::clone(&data_is_null);
        builder.add_event_listener(
            form_events::POST_SUBMIT,
            listener(move |event: &mut FormEvent| {
                data_is_null.store(matches!(event.get_data(), Value::Null), Ordering::SeqCst);
                Ok(())
            }),
            0,
        )?;
    }
    builder.set_inherit_data(true)?;
    let form = builder.get_form()?;

    form.submit(Value::from("foo"), true)?;

    assert!(data_is_null.load(Ordering::SeqCst));
    Ok(())
}

#[test]
fn testSubmitIsNeverFiredIfInheritData() -> Result<(), Error> {
    let called = Arc::new(AtomicUsize::new(0));
    let builder = builder()?;
    {
        let called = Arc::clone(&called);
        builder.add_event_listener(
            form_events::SUBMIT,
            plain(move || {
                called.fetch_add(1, Ordering::SeqCst);
            }),
            0,
        )?;
    }
    builder.set_inherit_data(true)?;
    let form = builder.get_form()?;

    form.submit(Value::from("foo"), true)?;

    assert_eq!(
        0,
        called.load(Ordering::SeqCst),
        "The SUBMIT event is not fired when data are inherited from the parent form"
    );
    Ok(())
}

#[test]
fn testInitializeSetsDefaultData() -> Result<(), Error> {
    let builder = builder()?;
    builder.set_data(Value::from("DEFAULT"))?;
    let config = builder.get_form_config()?;
    let form: FormRef = Form::new(config)?;
    form.initialize()?;

    assert_string("DEFAULT", &form.get_data()?);
    Ok(())
}

#[test]
fn testInitializeFailsIfParent() -> Result<(), Error> {
    let parent = builder()?;
    parent.set_required(false)?;
    let parent = parent.get_form()?;
    let child = builder()?;
    child.set_required(true)?;
    let child = child.get_form()?;

    child.set_parent(Some(&parent))?;

    assert_exception("RuntimeException", child.initialize());
    Ok(())
}

#[test]
fn testCannotCallGetDataInPreSetDataListenerIfDataHasNotAlreadyBeenSet() -> Result<(), Error> {
    let form = form_with_pre_set_data(|form| form.get_data().map(drop))?;
    assert_error(
        "RuntimeException",
        "A cycle was detected. Listeners to the PRE_SET_DATA event must not call getData() if the form data has not already been set. You should call getData() on the FormEvent object instead.",
        form.set_data(Value::from("foo")),
    );
    Ok(())
}

#[test]
fn testCannotCallGetNormDataInPreSetDataListener() -> Result<(), Error> {
    let form = form_with_pre_set_data(|form| form.get_norm_data().map(drop))?;
    assert_error(
        "RuntimeException",
        "A cycle was detected. Listeners to the PRE_SET_DATA event must not call getNormData() if the form data has not already been set.",
        form.set_data(Value::from("foo")),
    );
    Ok(())
}

#[test]
fn testCannotCallGetViewDataInPreSetDataListener() -> Result<(), Error> {
    let form = form_with_pre_set_data(|form| form.get_view_data().map(drop))?;
    assert_error(
        "RuntimeException",
        "A cycle was detected. Listeners to the PRE_SET_DATA event must not call getViewData() if the form data has not already been set.",
        form.set_data(Value::from("foo")),
    );
    Ok(())
}

#[test]
fn testIsEmptyCallback() -> Result<(), Error> {
    let config = config("foo", None)?;

    config.set_is_empty_callback(Some(Callable::new(|arguments| {
        Ok(Value::Bool(
            arguments
                .first()
                .is_some_and(|data| Value::from("ccc").identical(data)),
        ))
    })))?;
    let first = form(&config)?;
    first.set_data(Value::from("ccc"))?;
    assert!(first.is_empty()?);

    config.set_is_empty_callback(Some(Callable::new(|_| Ok(Value::Bool(false)))))?;
    let second = form(&config)?;
    second.set_data(Value::Null)?;
    assert!(!second.is_empty()?);
    Ok(())
}
