//! Port of CompoundFormTest.php.
//!
//! The test with `DateType` waits for it.
//!
//! Upstream: symfony/form Tests/CompoundFormTest.php

use std::sync::Arc;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, Value};
use php2rs_rustfony_form::data_mapper_interface::DataMapperRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_accessor::property_path_accessor::PropertyPathAccessor;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::core::types::{
    TextType, date_type, form_type, submit_type, text_type,
};
use php2rs_rustfony_form::extension::http_foundation::HttpFoundationRequestHandler;
use php2rs_rustfony_form::form_builder_interface::{BuilderChild, FormBuilderInterface};
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_error_iterator::ErrorItem;
use php2rs_rustfony_form::form_event::listener;
use php2rs_rustfony_form::form_factory_interface::{FormFactoryInterface, FormFactoryRef};
use php2rs_rustfony_form::form_interface::{Child, FormRef};
use php2rs_rustfony_form::request_handler_interface::RequestHandlerRef;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::resolved_form_type_interface::ResolvedFormTypeRef;
use php2rs_rustfony_form::{
    ButtonBuilder, FormBuilder, FormError, FormErrorRef, FormFactory, FormRegistry, FormView,
    form_events, forms,
};
use symfony_event_dispatcher::EventDispatcher;
use symfony_http_foundation::request::{Parameters, Request};
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::uploaded_file::UploadedFile;
use symfony_property_access::PropertyAccess;

use crate::common::{assert_equals, assert_exception, assert_same};
use crate::fixtures::fixed_data_transformer::FixedDataTransformer;
use crate::fixtures::map::Map;
use crate::mocks::MockType;

/// `setUp()`: the factory.
fn factory() -> FormFactoryRef {
    FormFactory::new(Arc::new(FormRegistry::new(
        Vec::new(),
        Arc::new(ResolvedFormTypeFactory),
    )))
}

/// `getBuilder($name, $dataClass, $options)`.
fn builder_with(
    name: &str,
    data_class: Option<&str>,
    options: PhpArray,
) -> Result<Arc<FormBuilder>, Error> {
    FormBuilder::new(
        Some(name),
        data_class,
        Arc::new(EventDispatcher::new()),
        factory(),
        options,
    )
}

/// `getBuilder($name)`.
fn builder(name: &str) -> Result<Arc<FormBuilder>, Error> {
    builder_with(name, None, PhpArray::new())
}

/// `->setCompound(true)->setDataMapper(new DataMapper())`.
fn compound(builder: Arc<FormBuilder>) -> Result<Arc<FormBuilder>, Error> {
    builder.set_compound(true)?;
    builder.set_data_mapper(Some(Arc::new(DataMapper::default()) as DataMapperRef))?;
    Ok(builder)
}

/// `->setCompound(false)`.
fn simple(builder: Arc<FormBuilder>) -> Result<Arc<FormBuilder>, Error> {
    builder.set_compound(false)?;
    Ok(builder)
}

/// `createForm($name, $compound)`.
fn create_form_with(name: &str, compound_form: bool) -> Result<FormRef, Error> {
    let builder = builder(name)?;
    if compound_form {
        compound(builder)?.get_form()
    } else {
        builder.get_form()
    }
}

/// `setUp()`: `$this->form`.
fn create_form() -> Result<FormRef, Error> {
    create_form_with("name", true)
}

/// `$parent->add($child)`.
fn add(parent: &FormRef, child: &FormRef) -> Result<(), Error> {
    parent.add(Child::Form(Arc::clone(child)), None, &PhpArray::new())
}

/// `assertSame($expected, $actual)` for a string.
#[track_caller]
fn assert_string(expected: &str, actual: &Value) {
    assert!(
        Value::from(expected).identical(actual),
        "{actual:?} is not '{expected}'"
    );
}

/// `assertNull($actual)`.
#[track_caller]
fn assert_null(actual: &Value) {
    assert!(matches!(actual, Value::Null), "{actual:?} is not null");
}

/// `assertSame(['name' => $form, ...], $form->all())`.
#[track_caller]
fn assert_children(expected: &[(&str, &FormRef)], actual: &[(String, FormRef)]) {
    assert_eq!(expected.len(), actual.len());
    for ((name, form), (actual_name, actual_form)) in expected.iter().zip(actual) {
        assert_eq!(name, actual_name);
        assert!(Arc::ptr_eq(form, actual_form));
    }
}

#[test]
fn testValidIfAllChildrenAreValid() -> Result<(), Error> {
    let form = create_form()?;
    add(&form, &builder("firstName")?.get_form()?)?;
    add(&form, &builder("lastName")?.get_form()?)?;

    form.submit(
        Value::from(arr!["firstName" => "Bernhard", "lastName" => "Schussek"]),
        true,
    )?;

    assert!(form.is_valid()?);
    Ok(())
}

#[test]
fn testInvalidIfChildIsInvalid() -> Result<(), Error> {
    let form = create_form()?;
    add(&form, &builder("firstName")?.get_form()?)?;
    add(&form, &builder("lastName")?.get_form()?)?;

    form.submit(
        Value::from(arr!["firstName" => "Bernhard", "lastName" => "Schussek"]),
        true,
    )?;

    form.get("lastName")?
        .add_error(FormError::message("Invalid"))?;

    assert!(!form.is_valid()?);
    Ok(())
}

#[test]
fn testDisabledFormsValidEvenIfChildrenInvalid() -> Result<(), Error> {
    let builder_ = compound(builder("person")?)?;
    builder_.set_disabled(true)?;
    builder_.add(
        BuilderChild::Builder(builder("name")?),
        None,
        PhpArray::new(),
    )?;
    let form = builder_.get_form()?;

    form.submit(Value::from(arr!["name" => "Jacques Doe"]), true)?;

    form.get("name")?.add_error(FormError::message("Invalid"))?;

    assert!(form.is_valid()?);
    Ok(())
}

#[test]
fn testSubmitForwardsNullIfNotClearMissingButValueIsExplicitlyNull() -> Result<(), Error> {
    let form = create_form()?;
    let child = create_form_with("firstName", false)?;

    add(&form, &child)?;

    form.submit(Value::from(arr!["firstName" => Value::Null]), false)?;

    assert_null(&form.get("firstName")?.get_data()?);
    Ok(())
}

/// `createChildForm(false, $disabled)`: a form is a `Form`, there is no
/// subclass.
fn create_child_form(disabled: bool) -> Result<FormRef, Error> {
    let builder = builder("name")?;
    builder.set_disabled(disabled)?;
    builder.get_form()
}

#[test]
fn testValidIfDisabledChildHasErrors() -> Result<(), Error> {
    let form = create_form()?;
    let child = create_child_form(true)?;
    add(&form, &child)?;

    form.submit(Value::from(arr!["name" => "Jacques Doe"]), true)?;

    child.add_error(FormError::message("Invalid"))?;

    assert!(child.is_submitted());
    assert!(form.is_valid()?);
    Ok(())
}

#[rstest::rstest]
fn testInvalidIfUnsubmittedChildHasErrors(
    #[values(false, true)] disabled: bool,
) -> Result<(), Error> {
    let form = create_form()?;
    let child = create_child_form(disabled)?;
    add(&form, &child)?;

    form.submit(Value::from(PhpArray::new()), false)?;

    child.add_error(FormError::message("Invalid"))?;

    assert!(!child.is_submitted());
    assert!(!form.is_valid()?);
    Ok(())
}

#[test]
fn testSubmitForwardsNullIfValueIsMissingAndFalseValuesIsNotAnArray() -> Result<(), Error> {
    let form = create_form()?;
    let child = builder_with("firstName", None, arr!["false_values" => "no"])?.get_form()?;
    add(&form, &child)?;

    form.submit(Value::from(PhpArray::new()), true)?;

    assert_null(&form.get("firstName")?.get_data()?);
    Ok(())
}

/// The names `level0` to `level17`.
fn levels() -> impl Iterator<Item = String> {
    (0..18).map(|i| format!("level{i}"))
}

#[test]
fn testValidityOfDeeplyNestedInvalidForm() -> Result<(), Error> {
    let factory = forms::create_form_factory();
    let builder =
        factory.create_named_builder("root", form_type::CLASS, Value::Null, PhpArray::new())?;
    let mut parent = Arc::clone(&builder);
    for level in levels() {
        let child = parent.create(&level, Some(form_type::CLASS), PhpArray::new())?;
        parent.add(
            BuilderChild::Builder(Arc::clone(&child)),
            None,
            PhpArray::new(),
        )?;
        parent = child;
    }
    parent.add(
        BuilderChild::from("leaf"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;

    let form = builder.get_form()?;
    form.submit(Value::from(PhpArray::new()), true)?;

    let mut leaf = Arc::clone(&form);
    for level in levels() {
        leaf = leaf.get(&level)?;
    }
    leaf.get("leaf")?.add_error(FormError::message("Error!"))?;

    let start = Instant::now();
    assert!(!form.is_valid()?);
    assert_eq!(1, form.get_errors(true, true)?.count());
    assert!(start.elapsed() < Duration::from_secs(1));
    Ok(())
}

#[test]
fn testSubmitForwardsNullIfValueIsMissing() -> Result<(), Error> {
    let form = create_form()?;
    let child = create_form_with("firstName", false)?;

    add(&form, &child)?;

    form.submit(Value::from(PhpArray::new()), true)?;

    assert_null(&form.get("firstName")?.get_data()?);
    Ok(())
}

#[test]
fn testSubmitDoesNotForwardNullIfNotClearMissing() -> Result<(), Error> {
    let form = create_form()?;
    let child = create_form_with("firstName", false)?;

    add(&form, &child)?;

    form.submit(Value::from(PhpArray::new()), false)?;

    assert!(!child.is_submitted());
    Ok(())
}

#[test]
fn testClearMissingFlagIsForwarded() -> Result<(), Error> {
    let form = create_form()?;
    let person_form = create_form_with("person", true)?;

    let first_name_form = create_form_with("firstName", false)?;
    add(&person_form, &first_name_form)?;

    let last_name_form = create_form_with("lastName", false)?;
    add(&person_form, &last_name_form)?;

    add(&form, &person_form)?;

    form.set_data(Value::from(
        arr!["person" => arr!["lastName" => "last name"]],
    ))?;

    form.submit(
        Value::from(arr!["person" => arr!["firstName" => "foo"]]),
        false,
    )?;

    assert!(first_name_form.is_submitted());
    assert_string("foo", &first_name_form.get_data()?);
    assert!(!last_name_form.is_submitted());
    assert_string("last name", &last_name_form.get_data()?);
    Ok(())
}

#[test]
fn testCloneChildren() -> Result<(), Error> {
    let form = create_form()?;
    let child = builder("child")?.get_form()?;
    add(&form, &child)?;

    let clone = form.php_clone();

    assert!(!Arc::ptr_eq(&form, &clone));
    assert!(!Arc::ptr_eq(&child, &clone.offset_get("child")?));
    assert!(!Arc::ptr_eq(
        &form.offset_get("child")?,
        &clone.offset_get("child")?
    ));
    Ok(())
}

#[test]
fn testNotEmptyIfChildNotEmpty() -> Result<(), Error> {
    let form = create_form()?;
    let child = create_form_with("name", false)?;

    form.set_data(Value::Null)?;
    add(&form, &child)?;
    child.set_data(Value::from("foo"))?;

    assert!(!form.is_empty()?);
    Ok(())
}

#[test]
fn testAdd() -> Result<(), Error> {
    let form = create_form()?;
    let child = builder("foo")?.get_form()?;
    add(&form, &child)?;

    assert!(form.has("foo"));
    assert!(
        child
            .get_parent()
            .is_some_and(|parent| Arc::ptr_eq(&form, &parent))
    );
    assert_children(&[("foo", &child)], &form.all());
    Ok(())
}

/// `$form->add($name, $type)`, then the child is a `TextType` form and
/// the only child.
#[track_caller]
fn assert_adds_text_child(form: &FormRef, name: &str, type_: Option<&str>) -> Result<(), Error> {
    form.add(Child::Name(name.to_owned()), type_, &PhpArray::new())?;

    assert!(form.has(name));

    let child = form.get(name)?;

    assert!(
        child
            .get_config()
            .get_type()?
            .get_inner_type()
            .as_any()
            .is::<TextType>()
    );
    assert_children(&[(name, &child)], &form.all());
    Ok(())
}

#[test]
fn testAddUsingNameAndType() -> Result<(), Error> {
    assert_adds_text_child(&create_form()?, "foo", Some(text_type::CLASS))
}

#[test]
fn testAddUsingIntegerNameAndType() -> Result<(), Error> {
    // in order to make casting unnecessary
    assert_adds_text_child(&create_form()?, "0", Some(text_type::CLASS))
}

#[test]
fn testAddWithoutType() -> Result<(), Error> {
    assert_adds_text_child(&create_form()?, "foo", None)
}

#[test]
fn testAddUsingNameButNoType() -> Result<(), Error> {
    let form = compound(builder_with("name", Some("stdClass"), PhpArray::new())?)?.get_form()?;

    assert_adds_text_child(&form, "foo", None)
}

#[test]
fn testAddUsingNameButNoTypeAndOptions() -> Result<(), Error> {
    let form = compound(builder_with("name", Some("stdClass"), PhpArray::new())?)?.get_form()?;

    assert_adds_text_child(&form, "foo", None)
}

#[test]
fn testAddThrowsExceptionIfAlreadySubmitted() -> Result<(), Error> {
    let form = create_form()?;
    form.submit(Value::from(PhpArray::new()), true)?;
    assert_exception(
        "AlreadySubmittedException",
        add(&form, &builder("foo")?.get_form()?),
    );
    Ok(())
}

#[test]
fn testRemove() -> Result<(), Error> {
    let form = create_form()?;
    let child = builder("foo")?.get_form()?;
    add(&form, &child)?;
    form.remove("foo")?;

    assert!(child.get_parent().is_none());
    assert_eq!(0, form.count());
    Ok(())
}

#[test]
fn testRemoveThrowsExceptionIfAlreadySubmitted() -> Result<(), Error> {
    let form = create_form()?;
    add(&form, &simple(builder("foo")?)?.get_form()?)?;
    form.submit(Value::from(arr!["foo" => "bar"]), true)?;
    assert_exception("AlreadySubmittedException", form.remove("foo"));
    Ok(())
}

#[test]
fn testRemoveIgnoresUnknownName() -> Result<(), Error> {
    let form = create_form()?;
    form.remove("notexisting")?;

    assert_eq!(0, form.count());
    Ok(())
}

#[test]
fn testArrayAccess() -> Result<(), Error> {
    let form = create_form()?;
    let child = builder("foo")?.get_form()?;

    form.offset_set(None, Arc::clone(&child))?;

    assert!(form.offset_exists("foo"));
    assert!(Arc::ptr_eq(&child, &form.offset_get("foo")?));

    form.offset_unset("foo")?;

    assert!(!form.offset_exists("foo"));
    Ok(())
}

#[test]
fn testCountable() -> Result<(), Error> {
    let form = create_form()?;
    add(&form, &builder("foo")?.get_form()?)?;
    add(&form, &builder("bar")?.get_form()?)?;

    assert_eq!(2, form.count());
    Ok(())
}

#[test]
fn testIterator() -> Result<(), Error> {
    let form = create_form()?;
    add(&form, &builder("foo")?.get_form()?)?;
    add(&form, &builder("bar")?.get_form()?)?;

    // The iterator of a form is the iterator of `all()`.
    let all = form.all();
    let expected: Vec<(&str, &FormRef)> = all.iter().map(|(n, f)| (n.as_str(), f)).collect();
    assert_children(&expected, &form.all());
    Ok(())
}

#[test]
fn testIteratorKeys() -> Result<(), Error> {
    let form = create_form()?;
    add(&form, &builder("0")?.get_form()?)?;
    add(&form, &builder("1")?.get_form()?)?;

    // The keys are the names, which are strings.
    let names: Vec<String> = form.all().into_iter().map(|(name, _)| name).collect();
    assert_eq!(["0", "1"].map(str::to_owned).to_vec(), names);
    Ok(())
}

#[test]
fn testAddMapsViewDataToFormIfInitialized() -> Result<(), Error> {
    let builder_ = compound(builder("name")?)?;
    builder_.set_data(Value::from(arr!["child" => "foo"]))?;
    let form = builder_.get_form()?;

    let child = builder("child")?.get_form()?;

    assert_null(&child.get_data()?);

    form.initialize()?;
    add(&form, &child)?;

    assert_string("foo", &child.get_data()?);
    Ok(())
}

#[test]
fn testAddDoesNotMapViewDataToFormIfNotInitialized() -> Result<(), Error> {
    let form = compound(builder("name")?)?.get_form()?;

    let child = builder("name")?.get_form()?;

    add(&form, &child)?;

    assert_null(&form.get_data()?);
    assert_null(&form.get_norm_data()?);
    assert_null(&form.get_view_data()?);
    Ok(())
}

#[test]
fn testAddDoesNotMapViewDataToFormIfInheritData() -> Result<(), Error> {
    let form = compound(builder("name")?)?.get_form()?;

    let child = builder("name")?;
    child.set_inherit_data(true)?;
    let child = child.get_form()?;

    form.initialize()?;
    add(&form, &child)?;

    assert_null(&form.get_data()?);
    assert_null(&form.get_norm_data()?);
    assert_null(&form.get_view_data()?);
    Ok(())
}

#[test]
fn testSetDataSupportsDynamicAdditionAndRemovalOfChildren() -> Result<(), Error> {
    // We test using DataMapper on purpose. The traversal logic
    // is currently contained in InheritDataAwareIterator, but even
    // if that changes, this test should still function.
    let form = compound(builder("name")?)?.get_form()?;

    let child_to_be_removed = create_form_with("removed", false)?;
    let child_to_be_added = create_form_with("added", false)?;
    let child = compound(builder("child")?)?;
    {
        let (form, child_to_be_added) = (Arc::downgrade(&form), Arc::clone(&child_to_be_added));
        child.add_event_listener(
            form_events::PRE_SET_DATA,
            listener(move |_| {
                if let Some(form) = form.upgrade() {
                    form.remove("removed")?;
                    add(&form, &child_to_be_added)?;
                }
                Ok(())
            }),
            0,
        )?;
    }
    let child = child.get_form()?;

    add(&form, &child)?;
    add(&form, &child_to_be_removed)?;

    // pass NULL to all children
    form.set_data(Value::from(PhpArray::new()))?;

    assert!(!form.has("removed"));
    assert!(form.has("added"));
    Ok(())
}

#[test]
fn testSetDataMapsViewDataToChildren() -> Result<(), Error> {
    let form = compound(builder("name")?)?.get_form()?;

    let child1 = builder("firstName")?.get_form()?;
    add(&form, &child1)?;
    let child2 = builder("lastName")?.get_form()?;
    add(&form, &child2)?;

    assert_null(&child1.get_data()?);
    assert_null(&child2.get_data()?);

    form.set_data(Value::from(arr!["firstName" => "foo", "lastName" => "bar"]))?;

    assert_string("foo", &child1.get_data()?);
    assert_string("bar", &child2.get_data()?);
    Ok(())
}

#[test]
fn testSetDataDoesNotMapViewDataToChildrenWithLockedSetData() -> Result<(), Error> {
    let view_data = arr!["firstName" => "Fabien", "lastName" => "Pot"];
    let builder_ = compound(builder("name")?)?;
    builder_.add_view_transformer(
        Arc::new(FixedDataTransformer::from_array(
            arr!["" => "", "foo" => view_data],
        )),
        false,
    )?;
    let form = builder_.get_form()?;

    add(&form, &builder("firstName")?.get_form()?)?;
    let child2 = builder("lastName")?;
    child2.set_data(Value::from("Potencier"))?;
    child2.set_data_locked(true)?;
    add(&form, &child2.get_form()?)?;

    form.set_data(Value::from("foo"))?;

    assert_string("Fabien", &form.get("firstName")?.get_data()?);
    assert_string("Potencier", &form.get("lastName")?.get_data()?);
    Ok(())
}

#[test]
fn testSubmitSupportsDynamicAdditionAndRemovalOfChildren() -> Result<(), Error> {
    let form = create_form()?;

    let child_to_be_removed = create_form_with("removed", true)?;
    let child_to_be_added = create_form_with("added", true)?;
    let child = builder("child")?;
    {
        let (form, child_to_be_added) = (Arc::downgrade(&form), Arc::clone(&child_to_be_added));
        child.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(move |_| {
                if let Some(form) = form.upgrade() {
                    form.remove("removed")?;
                    add(&form, &child_to_be_added)?;
                }
                Ok(())
            }),
            0,
        )?;
    }
    let child = child.get_form()?;

    add(&form, &child)?;
    add(&form, &child_to_be_removed)?;

    // pass NULL to all children
    form.submit(Value::from(PhpArray::new()), true)?;

    assert!(!child_to_be_removed.is_submitted());
    assert!(child_to_be_added.is_submitted());
    Ok(())
}

#[test]
fn testSubmitMapsSubmittedChildrenOntoExistingViewData() -> Result<(), Error> {
    let builder_ = compound(builder("name")?)?;
    builder_.set_data(Value::from(
        arr!["firstName" => Value::Null, "lastName" => Value::Null],
    ))?;
    let form = builder_.get_form()?;

    add(&form, &simple(builder("firstName")?)?.get_form()?)?;
    add(&form, &simple(builder("lastName")?)?.get_form()?)?;

    let data = form.get_data()?;
    assert_same(
        &arr!["firstName" => Value::Null, "lastName" => Value::Null],
        &data.as_array().cloned().unwrap_or_default(),
    );

    form.submit(
        Value::from(arr!["firstName" => "Bernhard", "lastName" => "Schussek"]),
        true,
    )?;

    let data = form.get_data()?;
    assert_same(
        &arr!["firstName" => "Bernhard", "lastName" => "Schussek"],
        &data.as_array().cloned().unwrap_or_default(),
    );
    Ok(())
}

#[test]
fn testMapFormsToDataIsNotInvokedIfInheritData() -> Result<(), Error> {
    let form = compound(builder("name")?)?.get_form()?;

    let child = |name: &str| -> Result<FormRef, Error> {
        let builder = simple(builder(name)?)?;
        builder.set_inherit_data(true)?;
        builder.get_form()
    };
    let child1 = child("firstName")?;
    add(&form, &child1)?;
    let child2 = child("lastName")?;
    add(&form, &child2)?;

    form.submit(
        Value::from(arr!["firstName" => "Bernhard", "lastName" => "Schussek"]),
        true,
    )?;

    assert_null(&child1.get_data()?);
    assert_null(&child1.get_norm_data()?);
    assert_null(&child1.get_view_data()?);
    assert_null(&child2.get_data()?);
    assert_null(&child2.get_norm_data()?);
    assert_null(&child2.get_view_data()?);
    Ok(())
}

// https://github.com/symfony/symfony/issues/4480
#[test]
fn testSubmitRestoresViewDataIfCompoundAndEmpty() -> Result<(), Error> {
    let object = php2rs_compatibility_tools::value::object::StdClass::object(PhpArray::new());
    let builder_ = compound(builder_with("name", Some("stdClass"), PhpArray::new())?)?;
    builder_.set_data(object.clone())?;
    let form = builder_.get_form()?;

    form.submit(Value::from(PhpArray::new()), true)?;

    assert!(object.identical(&form.get_data()?));
    Ok(())
}

#[test]
fn testSubmitMapsSubmittedChildrenOntoEmptyData() -> Result<(), Error> {
    let object = Map::object();
    let builder_ = compound(builder("name")?)?;
    builder_.set_empty_data(object.clone())?;
    builder_.set_data(Value::Null)?;
    let form = builder_.get_form()?;

    add(&form, &simple(builder("name")?)?.get_form()?)?;

    form.submit(Value::from(arr!["name" => "Bernhard"]), true)?;

    let name = object
        .as_object()
        .and_then(|object| object.offset_get(&Value::from("name")))
        .and_then(Result::ok)
        .unwrap_or(Value::Null);
    assert_string("Bernhard", &name);
    Ok(())
}

/// The item is the error.
fn is_error(item: &ErrorItem, error: &FormErrorRef) -> bool {
    item.error().is_some_and(|item| Arc::ptr_eq(item, error))
}

#[test]
fn testGetErrors() -> Result<(), Error> {
    let form = create_form()?;
    let first_error = FormError::message("Error 1");
    form.add_error(Arc::clone(&first_error))?;
    let second_error = FormError::message("Error 2");
    form.add_error(Arc::clone(&second_error))?;

    let errors = form.get_errors(false, true)?;

    assert_eq!("ERROR: Error 1\nERROR: Error 2\n", errors.to_string());

    let items: Vec<&ErrorItem> = errors.iter().collect();
    assert_eq!(2, items.len());
    assert!(is_error(items[0], &first_error));
    assert!(is_error(items[1], &second_error));
    Ok(())
}

/// The form with two errors and a child `Child` with one error.
fn form_with_nested_errors() -> Result<(FormRef, [FormErrorRef; 3]), Error> {
    let form = create_form()?;
    let first_error = FormError::message("Error 1");
    form.add_error(Arc::clone(&first_error))?;
    let second_error = FormError::message("Error 2");
    form.add_error(Arc::clone(&second_error))?;

    let child_form = builder("Child")?.get_form()?;
    let nested_error = FormError::message("Nested Error");
    child_form.add_error(Arc::clone(&nested_error))?;
    add(&form, &child_form)?;
    Ok((form, [first_error, second_error, nested_error]))
}

#[test]
fn testGetErrorsDeep() -> Result<(), Error> {
    let (form, [first_error, second_error, nested_error]) = form_with_nested_errors()?;

    let errors = form.get_errors(true, true)?;

    assert_eq!(
        "ERROR: Error 1\nERROR: Error 2\nERROR: Nested Error\n",
        errors.to_string()
    );

    let items: Vec<&ErrorItem> = errors.iter().collect();
    assert_eq!(3, items.len());
    assert!(is_error(items[0], &first_error));
    assert!(is_error(items[1], &second_error));
    assert!(is_error(items[2], &nested_error));
    Ok(())
}

#[test]
fn testGetErrorsDeepRecursive() -> Result<(), Error> {
    let (form, [first_error, second_error, nested_error]) = form_with_nested_errors()?;

    let errors = form.get_errors(true, false)?;

    assert_eq!(
        "ERROR: Error 1\nERROR: Error 2\nChild:\n    ERROR: Nested Error\n",
        errors.to_string()
    );

    let errors_as_array: Vec<&ErrorItem> = errors.iter().collect();

    assert!(is_error(errors_as_array[0], &first_error));
    assert!(is_error(errors_as_array[1], &second_error));
    let ErrorItem::Iterator(nested) = errors_as_array[2] else {
        panic!("the third item is not a FormErrorIterator");
    };

    let nested_errors_as_array: Vec<&ErrorItem> = nested.iter().collect();

    assert_eq!(1, nested_errors_as_array.len());
    assert!(is_error(nested_errors_as_array[0], &nested_error));
    Ok(())
}

#[test]
fn testClearErrors() -> Result<(), Error> {
    let form = create_form()?;
    form.add_error(FormError::message("Error 1"))?;
    form.add_error(FormError::message("Error 2"))?;

    assert_eq!(2, form.get_errors(false, true)?.count());

    form.clear_errors(false);

    assert_eq!(0, form.get_errors(false, true)?.count());
    Ok(())
}

#[test]
fn testClearErrorsShallow() -> Result<(), Error> {
    let (form, _) = form_with_nested_errors()?;

    form.clear_errors(false);

    assert_eq!(0, form.get_errors(false, true)?.count());
    assert_eq!(1, form.get_errors(true, true)?.count());
    Ok(())
}

#[test]
fn testClearErrorsDeep() -> Result<(), Error> {
    let (form, _) = form_with_nested_errors()?;

    form.clear_errors(true);

    assert_eq!(0, form.get_errors(false, true)?.count());
    assert_eq!(0, form.get_errors(true, true)?.count());
    Ok(())
}

// Basic cases are covered in SimpleFormTest
#[test]
#[expect(clippy::similar_names, reason = "the upstream test's names")]
fn testCreateViewWithChildren() -> Result<(), Error> {
    let view = FormView::new(None);
    let type_ = MockType::new(&view);
    let field1_view = FormView::new(None);
    let type1 = MockType::new(&field1_view);
    let field2_view = FormView::new(None);
    let type2 = MockType::new(&field2_view);
    let options = arr!["a" => "Foo", "b" => "Bar"];
    let field = |name: &str, type_: &Arc<MockType>| -> Result<FormRef, Error> {
        let builder = builder(name)?;
        builder.set_type(Arc::clone(type_) as ResolvedFormTypeRef)?;
        builder.get_form()
    };
    let field1 = field("foo", &type1)?;
    let field2 = field("bar", &type2)?;

    let builder_ = compound(builder_with("form", None, options.clone())?)?;
    builder_.set_type(Arc::clone(&type_) as ResolvedFormTypeRef)?;
    let form = builder_.get_form()?;
    add(&form, &field1)?;
    add(&form, &field2)?;

    assert!(Arc::ptr_eq(&view, &form.create_view(None)?));

    // First create the view
    assert_eq!(1, type_.calls().len());
    // Then build it for the form itself
    let build_view_calls = type_.build_view_calls();
    assert_eq!(1, build_view_calls.len());
    for call in &build_view_calls {
        assert!(Arc::ptr_eq(&view, &call.view));
        assert!(Arc::ptr_eq(&form, &call.form));
        assert_same(&options, &call.options);
        assert!(call.children.is_empty());
    }

    let children = view.children();
    assert_eq!(2, children.len());
    assert_eq!("foo", children[0].0);
    assert!(Arc::ptr_eq(&field1_view, &children[0].1));
    assert_eq!("bar", children[1].0);
    assert!(Arc::ptr_eq(&field2_view, &children[1].1));
    Ok(())
}

#[test]
fn testNoClickedButtonBeforeSubmission() -> Result<(), Error> {
    assert!(create_form()?.get_clicked_button().is_none());
    Ok(())
}

/// `$this->factory->create(SubmitType::class)`.
fn submit_button() -> Result<FormRef, Error> {
    factory().create(submit_type::CLASS, Value::Null, PhpArray::new())
}

/// Whether `$actual` is the form `$expected` (`assertSame`).
#[track_caller]
fn assert_same_form(expected: &FormRef, actual: Option<FormRef>) {
    assert!(
        actual.is_some_and(|actual| Arc::ptr_eq(expected, &actual)),
        "not the same form"
    );
}

#[test]
fn testNoClickedButton() -> Result<(), Error> {
    let form = create_form()?;
    let parent_form = builder("parent")?.get_form()?;
    let nested_form = builder("nested")?.get_form()?;

    form.set_parent(Some(&parent_form))?;
    add(&form, &submit_button()?)?;
    add(&form, &nested_form)?;
    form.submit(Value::from(PhpArray::new()), true)?;

    assert!(form.get_clicked_button().is_none());
    Ok(())
}

#[test]
fn testClickedButton() -> Result<(), Error> {
    let form = create_form()?;
    let button = submit_button()?;

    add(&form, &button)?;
    form.submit(Value::from(arr!["submit" => ""]), true)?;

    assert_same_form(&button, form.get_clicked_button());
    Ok(())
}

#[test]
fn testClickedButtonFromNestedForm() -> Result<(), Error> {
    let form = create_form()?;
    let button = submit_button()?;

    let nested_form = create_form_with("nested", true)?;
    add(&nested_form, &button)?;

    add(&form, &nested_form)?;
    form.submit(Value::from(arr!["nested" => arr!["submit" => ""]]), true)?;

    assert_same_form(&button, form.get_clicked_button());
    Ok(())
}

#[test]
fn testClickedButtonFromParentForm() -> Result<(), Error> {
    let form = create_form()?;
    let button = submit_button()?;

    let parent_form = create_form_with("", true)?;
    add(&parent_form, &form)?;
    add(&parent_form, &button)?;
    parent_form.submit(Value::from(arr!["submit" => ""]), true)?;

    assert_same_form(&button, form.get_clicked_button());
    Ok(())
}

#[test]
fn testDisabledButtonIsNotSubmitted() -> Result<(), Error> {
    let button = ButtonBuilder::submit(Some("submit"), PhpArray::new())?;
    button.set_disabled(true)?;
    let submit = button.get_form()?;

    let form = create_form_with("name", true)?;
    add(&form, &create_form_with("text", false)?)?;
    add(&form, &submit)?;

    form.submit(Value::from(arr!["text" => "", "submit" => ""]), true)?;

    assert!(submit.is_disabled());
    assert_eq!(Some(false), submit.is_clicked());
    assert!(!submit.is_submitted());
    Ok(())
}

#[test]
fn testArrayTransformationFailureOnSubmit() -> Result<(), Error> {
    let form = create_form()?;
    add(&form, &simple(builder("foo")?)?.get_form()?)?;
    add(
        &form,
        &simple(builder_with("bar", None, arr!["multiple" => false])?)?.get_form()?,
    )?;

    form.submit(
        Value::from(arr!["foo" => list!["foo"], "bar" => list!["bar"]]),
        true,
    )?;

    for name in ["foo", "bar"] {
        let child = form.get(name)?;
        assert_null(&child.get_data()?);
        assert_eq!(
            Some("Submitted data was expected to be text or number, array given."),
            child
                .get_transformation_failure()
                .as_ref()
                .map(|e| e.message.as_str())
        );
    }
    Ok(())
}

// The tests that submit requests.

/// `requestMethodProvider()`.
const REQUEST_METHODS: [&str; 4] = ["POST", "PUT", "DELETE", "PATCH"];

/// `UPLOAD_ERR_OK`.
const UPLOAD_ERR_OK: i64 = 0;

/// `new Request($query, $request, [], [], $files, $server)` as a value.
fn request(query: PhpArray, request: PhpArray, files: PhpArray, method: &str) -> Value {
    let request = Request::new(Parameters {
        query,
        request,
        files,
        server: arr!["REQUEST_METHOD" => method],
        ..Parameters::default()
    })
    .unwrap_or_else(|error| panic!("request: {error:?}"));
    RequestObject::value(Handle::new(request))
}

/// `tempnam(sys_get_temp_dir(), 'sf')` with the content `zaza`; the file
/// is removed when the value is dropped (`unlink($path)`).
struct TempFile(std::path::PathBuf);

impl TempFile {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("sf-form-{}-{name}", std::process::id()));
        std::fs::write(&path, "zaza").unwrap_or_else(|error| panic!("tempnam: {error}"));
        Self(path)
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `assertEquals(new UploadedFile($path, 'upload.png', 'image/png',
/// UPLOAD_ERR_OK), $actual)`.
#[track_caller]
fn assert_uploaded_file(path: &str, actual: &Value) {
    let file = actual
        .as_object()
        .and_then(|object| object.downcast_ref::<UploadedFile>());
    let Some(file) = file else {
        panic!("{actual:?} is not an UploadedFile");
    };
    assert_eq!(path.as_bytes(), file.get_pathname());
    assert_eq!(b"upload.png", file.get_client_original_name().as_bytes());
    assert_eq!(b"image/png", file.get_client_mime_type().as_bytes());
    assert_eq!(UPLOAD_ERR_OK, file.get_error());
}

/// `getBuilder($name)->setMethod($method)->setCompound(true)
/// ->setDataMapper(new DataMapper())->setRequestHandler(new
/// HttpFoundationRequestHandler())->getForm()` with simple children.
fn request_form(name: &str, method: &str, children: &[&str]) -> Result<FormRef, Error> {
    let builder = compound(builder(name)?)?;
    builder.set_method(method)?;
    builder.set_request_handler(Arc::new(HttpFoundationRequestHandler::default()))?;
    let form = builder.get_form()?;
    for child in children {
        add(
            &form,
            &builder_with(child, None, PhpArray::new())?.get_form()?,
        )?;
    }
    Ok(form)
}

#[test]
fn testFileUpload() -> Result<(), Error> {
    let form = create_form()?;
    let req_handler: RequestHandlerRef = Arc::new(HttpFoundationRequestHandler::default());
    for name in ["foo", "bar"] {
        let child = builder(name)?;
        child.set_request_handler(Arc::clone(&req_handler))?;
        add(&form, &child.get_form()?)?;
    }

    let file = UploadedFile::new(
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/compound_form_test.rs"),
        "upload.png",
        Some(PhpString::from("image/png")),
        Some(UPLOAD_ERR_OK),
        false,
    )
    .unwrap_or_else(|error| panic!("uploaded file: {error:?}"));
    form.submit(
        Value::from(arr!["foo" => "Foo", "bar" => Value::new_object(file)]),
        true,
    )?;

    let failure = form.get("bar")?.get_transformation_failure();
    assert_eq!(
        Some("Submitted data was expected to be text or number, file upload given."),
        failure.as_ref().map(|failure| failure.message.as_str())
    );
    assert!(matches!(form.get("bar")?.get_data()?, Value::Null));
    Ok(())
}

#[test]
fn testSubmitDoesNotAddExtraFieldForNullValues() -> Result<(), Error> {
    let form = create_form()?;
    let factory = forms::create_form_factory_builder().get_form_factory();

    let child = factory.create_named(
        "file",
        "Symfony\\Component\\Form\\Extension\\Core\\Type\\FileType",
        Value::Null,
        arr!["auto_initialize" => false],
    )?;

    add(&form, &child)?;
    form.submit(Value::from(arr!["file" => Value::Null]), false)?;

    assert_eq!(0, form.get_extra_data().len());
    Ok(())
}

#[test]
fn testSubmitGetRequest() -> Result<(), Error> {
    let values = arr![
        "author" => arr!["firstName" => "Bernhard", "lastName" => "Schussek"],
    ];

    let request = request(values, PhpArray::new(), PhpArray::new(), "GET");

    let form = request_form("author", "GET", &["firstName", "lastName"])?;

    form.handle_request(&request)?;

    assert_equals(
        &Value::from("Bernhard"),
        &form.offset_get("firstName")?.get_data()?,
    );
    assert_equals(
        &Value::from("Schussek"),
        &form.offset_get("lastName")?.get_data()?,
    );
    Ok(())
}

#[test]
fn testSubmitGetRequestWithEmptyRootFormName() -> Result<(), Error> {
    let values = arr![
        "firstName" => "Bernhard",
        "lastName" => "Schussek",
        "extra" => "data",
    ];

    let request = request(values, PhpArray::new(), PhpArray::new(), "GET");

    let form = request_form("", "GET", &["firstName", "lastName"])?;

    form.handle_request(&request)?;

    assert_equals(
        &Value::from("Bernhard"),
        &form.offset_get("firstName")?.get_data()?,
    );
    assert_equals(
        &Value::from("Schussek"),
        &form.offset_get("lastName")?.get_data()?,
    );
    assert_equals(
        &Value::from(arr!["extra" => "data"]),
        &Value::from(form.get_extra_data()),
    );
    Ok(())
}

#[test]
fn testSubmitPostOrPutRequest() -> Result<(), Error> {
    for method in REQUEST_METHODS {
        let path = TempFile::new(&format!("post-or-put-{method}"));
        let values = arr![
            "author" => arr![
                "name" => "Bernhard",
                "image" => arr!["filename" => "foobar.png"],
            ],
        ];

        let files = arr![
            "author" => arr![
                "error" => arr!["image" => UPLOAD_ERR_OK],
                "name" => arr!["image" => "upload.png"],
                "size" => arr!["image" => Value::Null],
                "tmp_name" => arr!["image" => path.path()],
                "type" => arr!["image" => "image/png"],
            ],
        ];

        let request = request(PhpArray::new(), values, files, method);

        let form = request_form("author", method, &["name", "image"])?;

        form.handle_request(&request)?;

        assert_equals(
            &Value::from("Bernhard"),
            &form.offset_get("name")?.get_data()?,
        );
        assert_uploaded_file(&path.path(), &form.offset_get("image")?.get_data()?);
    }
    Ok(())
}

/// `$_FILES['image']` of an uploaded `upload.png` at `path`.
fn image_files(path: &TempFile) -> PhpArray {
    arr![
        "image" => arr![
            "error" => UPLOAD_ERR_OK,
            "name" => "upload.png",
            "size" => Value::Null,
            "tmp_name" => path.path(),
            "type" => "image/png",
        ],
    ]
}

#[test]
fn testSubmitPostOrPutRequestWithEmptyRootFormName() -> Result<(), Error> {
    for method in REQUEST_METHODS {
        let path = TempFile::new(&format!("empty-root-{method}"));

        let values = arr!["name" => "Bernhard", "extra" => "data"];

        let request = request(PhpArray::new(), values, image_files(&path), method);

        let form = request_form("", method, &["name", "image"])?;

        form.handle_request(&request)?;

        assert_equals(
            &Value::from("Bernhard"),
            &form.offset_get("name")?.get_data()?,
        );
        assert_uploaded_file(&path.path(), &form.offset_get("image")?.get_data()?);
        assert_equals(
            &Value::from(arr!["extra" => "data"]),
            &Value::from(form.get_extra_data()),
        );
    }
    Ok(())
}

#[test]
fn testSubmitPostOrPutRequestWithSingleChildForm() -> Result<(), Error> {
    for method in REQUEST_METHODS {
        let path = TempFile::new(&format!("single-child-{method}"));

        let request = request(PhpArray::new(), PhpArray::new(), image_files(&path), method);

        let builder = builder_with("image", None, arr!["allow_file_upload" => true])?;
        builder.set_method(method)?;
        builder.set_request_handler(Arc::new(HttpFoundationRequestHandler::default()))?;
        let form = builder.get_form()?;

        form.handle_request(&request)?;

        assert_uploaded_file(&path.path(), &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testSubmitPostOrPutRequestWithSingleChildFormUploadedFile() -> Result<(), Error> {
    for method in REQUEST_METHODS {
        let _path = TempFile::new(&format!("single-child-uploaded-{method}"));

        let values = arr!["name" => "Bernhard"];

        let request = request(PhpArray::new(), values, PhpArray::new(), method);

        let builder = builder("name")?;
        builder.set_method(method)?;
        builder.set_request_handler(Arc::new(HttpFoundationRequestHandler::default()))?;
        let form = builder.get_form()?;

        form.handle_request(&request)?;

        assert_equals(&Value::from("Bernhard"), &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testMapDateTimeObjectsWithEmptyArrayDataUsingDataMapper() -> Result<(), Error> {
    let mut accessor_builder = PropertyAccess::create_property_accessor_builder();
    let property_accessor = accessor_builder
        .enable_exception_on_invalid_index()
        .get_property_accessor();
    let builder = factory().create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
    builder.set_data_mapper(Some(Arc::new(DataMapper::new(Some(Arc::new(
        PropertyPathAccessor::new(Some(Arc::new(property_accessor))),
    )))) as DataMapperRef))?;
    builder.add(
        BuilderChild::from("date"),
        Some(date_type::CLASS),
        arr![
            "auto_initialize" => false,
            "format" => "dd/MM/yyyy",
            "html5" => false,
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "single_text",
        ],
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from(arr!["date" => "04/08/2022"]), true)?;

    let utc = match DateTimeZone::new("UTC") {
        Ok(zone) => zone,
        Err(error) => panic!("UTC: {error:?}"),
    };
    let date = match DateTimeImmutable::new("2022-08-04", Some(&utc)) {
        Ok(date) => DateTime::object(date),
        Err(error) => panic!("2022-08-04: {error:?}"),
    };
    assert_equals(&Value::from(arr!["date" => date]), &form.get_data()?);
    Ok(())
}
