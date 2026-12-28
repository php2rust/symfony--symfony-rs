//! Port of Symfony\Component\Form\Tests\Extension\DataCollector\FormDataCollectorTest.php.
//!
//! `spl_object_id()` is [`form_id`], the address of the form.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/DataCollector/FormDataCollectorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::core_extension::core_extension;
use php2rs_rustfony_form::extension::core::types::{collection_type, form_type, text_type};
use php2rs_rustfony_form::extension::data_collector::form_data_extractor::form_id;
use php2rs_rustfony_form::extension::data_collector::{FormDataCollector, FormDataExtractor};
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_interface::Child;
use php2rs_rustfony_form::resolved_form_type_factory::ResolvedFormTypeFactory;
use php2rs_rustfony_form::{
    Callable, FormError, FormFactory, FormRef, FormRegistry, FormView, FormViewRef,
};

use crate::common::{array, assert_equals};

/// `setUp()`.
struct Fixture {
    data_collector: FormDataCollector,
    factory: FormFactoryRef,
    form: FormRef,
    child_form: FormRef,
    view: FormViewRef,
    child_view: FormViewRef,
}

impl Fixture {
    fn new() -> Result<Self, Error> {
        let factory: FormFactoryRef = FormFactory::new(Arc::new(FormRegistry::new(
            vec![Arc::new(core_extension())],
            Arc::new(ResolvedFormTypeFactory),
        )));
        let form = create_form(&factory, "name")?;
        let child_form = create_child_form(&factory, "child", false)?;
        Ok(Self {
            data_collector: FormDataCollector::new(Arc::new(FormDataExtractor::new())),
            factory,
            form,
            child_form,
            view: FormView::new(None),
            child_view: FormView::new(None),
        })
    }

    /// `$this->dataCollector->getData()` without its closures.
    fn data(&self) -> Value {
        remove_closures(&self.data_collector.get_data())
    }
}

/// `createForm($name)`.
fn create_form(factory: &FormFactoryRef, name: &str) -> Result<FormRef, Error> {
    factory
        .create_named_builder(name, form_type::CLASS, Value::Null, PhpArray::new())?
        .get_form()
}

/// `createChildForm($name, $compound)`.
fn create_child_form(
    factory: &FormFactoryRef,
    name: &str,
    compound: bool,
) -> Result<FormRef, Error> {
    let mut options = PhpArray::new();
    options.insert("auto_initialize", Value::Bool(false));
    options.insert("compound", Value::Bool(compound));
    factory
        .create_named_builder(name, form_type::CLASS, Value::Null, options)?
        .get_form()
}

fn add(parent: &FormRef, child: &FormRef) -> Result<(), Error> {
    parent.add(Child::Form(Arc::clone(child)), None, &PhpArray::new())
}

/// `removeClosures($data)`: every `\Closure` is `'(closure)'`.
fn remove_closures(data: &Value) -> Value {
    match data {
        Value::Array(array) => {
            let mut result = PhpArray::new();
            for (key, value) in array.iter() {
                result.insert(key.clone(), remove_closures(value));
            }
            Value::Array(result)
        }
        Value::Object(object) if object.instance_of("Closure") => Value::from("(closure)"),
        other => other.clone(),
    }
}

/// `self::removeClosures($form->getConfig()->getOptions())`.
fn resolved_options(form: &FormRef) -> Value {
    remove_closures(&Value::Array(form.get_config().get_options()))
}

fn empty() -> Value {
    Value::Array(PhpArray::new())
}

/// The configuration data of a form of `FormType`.
fn config(form: &FormRef, id: &str, name: &str) -> Vec<(&'static str, Value)> {
    vec![
        ("id", Value::from(id)),
        ("name", Value::from(name)),
        ("type_class", Value::from(form_type::CLASS)),
        ("synchronized", Value::Bool(true)),
        ("passed_options", empty()),
        ("resolved_options", resolved_options(form)),
    ]
}

fn assoc(entries: Vec<(&str, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from_bytes(key.as_bytes()), value);
    }
    Value::Array(array)
}

/// `['forms' => $forms, 'forms_by_hash' => $byHash, 'nb_errors' => 0]`.
fn expected(forms: Vec<(&str, Value)>, by_hash: Vec<(&FormRef, Value)>) -> Value {
    let mut forms_by_hash = PhpArray::new();
    for (form, data) in by_hash {
        forms_by_hash.insert(Key::Int(form_id(form)), data);
    }
    array([
        ("forms", assoc(forms)),
        ("forms_by_hash", Value::Array(forms_by_hash)),
        ("nb_errors", Value::Int(0)),
    ])
}

fn get(value: &Value, key: &str) -> Value {
    match value {
        Value::Array(array) => array.get(&Key::from(key)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn has(value: &Value, key: &str) -> bool {
    matches!(value, Value::Array(array) if array.get(&Key::from(key)).is_some())
}

fn count(value: &Value) -> usize {
    match value {
        Value::Array(array) => array.len(),
        _ => 0,
    }
}

#[test]
fn testBuildPreliminaryFormTree() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    add(&t.form, &t.child_form)?;

    t.data_collector.collect_configuration(&t.form)?;
    t.data_collector.collect_default_data(&t.form)?;
    t.data_collector.collect_submitted_data(&t.form)?;
    t.data_collector.build_preliminary_form_tree(&t.form);

    let mut child_form_data = config(&t.child_form, "name_child", "child");
    child_form_data.extend([
        (
            "default_data",
            array([("norm", Value::Null), ("view", Value::from(""))]),
        ),
        (
            "submitted_data",
            array([("norm", Value::Null), ("view", Value::from(""))]),
        ),
        ("errors", empty()),
        ("children", empty()),
    ]);
    let child_form_data = assoc(child_form_data);

    let mut form_data = config(&t.form, "name", "name");
    form_data.extend([
        ("default_data", array([("norm", Value::Null)])),
        ("submitted_data", array([("norm", Value::Null)])),
        ("errors", empty()),
        ("has_children_error", Value::Bool(false)),
        ("children", array([("child", child_form_data.clone())])),
    ]);
    let form_data = assoc(form_data);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![(&t.form, form_data), (&t.child_form, child_form_data)],
        ),
        &t.data(),
    );
    Ok(())
}

#[test]
fn testBuildMultiplePreliminaryFormTrees() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    let form1 = create_form(&t.factory, "form1")?;
    let form2 = create_form(&t.factory, "form2")?;

    t.data_collector.collect_configuration(&form1)?;
    t.data_collector.collect_configuration(&form2)?;
    t.data_collector.build_preliminary_form_tree(&form1);

    let mut form1_data = config(&form1, "form1", "form1");
    form1_data.push(("children", empty()));
    let form1_data = assoc(form1_data);

    assert_equals(
        &expected(
            vec![("form1", form1_data.clone())],
            vec![(&form1, form1_data.clone())],
        ),
        &t.data(),
    );

    t.data_collector.build_preliminary_form_tree(&form2);

    let mut form2_data = config(&form2, "form2", "form2");
    form2_data.push(("children", empty()));
    let form2_data = assoc(form2_data);

    assert_equals(
        &expected(
            vec![("form1", form1_data.clone()), ("form2", form2_data.clone())],
            vec![(&form1, form1_data), (&form2, form2_data)],
        ),
        &t.data(),
    );
    Ok(())
}

#[test]
fn testBuildSamePreliminaryFormTreeMultipleTimes() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    t.data_collector.collect_configuration(&t.form)?;
    t.data_collector.build_preliminary_form_tree(&t.form);

    let mut form_data = config(&t.form, "name", "name");
    form_data.push(("children", empty()));
    let form_data = assoc(form_data);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![(&t.form, form_data)],
        ),
        &t.data(),
    );

    t.data_collector.collect_default_data(&t.form)?;
    t.data_collector.build_preliminary_form_tree(&t.form);

    let mut form_data = config(&t.form, "name", "name");
    form_data.extend([
        ("default_data", array([("norm", Value::Null)])),
        ("submitted_data", empty()),
        ("children", empty()),
    ]);
    let form_data = assoc(form_data);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![(&t.form, form_data)],
        ),
        &t.data(),
    );
    Ok(())
}

#[test]
fn testBuildPreliminaryFormTreeWithoutCollectingAnyData() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    t.data_collector.build_preliminary_form_tree(&t.form);

    let form_data = array([("children", empty())]);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![(&t.form, form_data)],
        ),
        &t.data(),
    );
    Ok(())
}

#[test]
fn testBuildFinalFormTree() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    add(&t.form, &t.child_form)?;
    t.view.set_child("child", Arc::clone(&t.child_view));

    t.data_collector.collect_configuration(&t.form)?;
    t.data_collector.collect_default_data(&t.form)?;
    t.data_collector.collect_submitted_data(&t.form)?;
    t.data_collector.collect_view_variables(&t.view);
    t.data_collector.build_final_form_tree(&t.form, &t.view);

    let view_vars = array([("attr", empty()), ("value", Value::Null)]);

    let mut child_form_data = config(&t.child_form, "name_child", "child");
    child_form_data.extend([
        (
            "default_data",
            array([("norm", Value::Null), ("view", Value::from(""))]),
        ),
        (
            "submitted_data",
            array([("norm", Value::Null), ("view", Value::from(""))]),
        ),
        ("errors", empty()),
        ("view_vars", view_vars.clone()),
        ("children", empty()),
    ]);
    let child_form_data = assoc(child_form_data);

    let mut form_data = config(&t.form, "name", "name");
    form_data.extend([
        ("default_data", array([("norm", Value::Null)])),
        ("submitted_data", array([("norm", Value::Null)])),
        ("errors", empty()),
        ("view_vars", view_vars),
        ("has_children_error", Value::Bool(false)),
        ("children", array([("child", child_form_data.clone())])),
    ]);
    let form_data = assoc(form_data);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![(&t.form, form_data), (&t.child_form, child_form_data)],
        ),
        &t.data(),
    );
    Ok(())
}

#[test]
fn testSerializeWithFormAddedMultipleTimes() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    let form1 = create_form(&t.factory, "form1")?;
    let form2 = create_form(&t.factory, "form2")?;
    let child1 = create_child_form(&t.factory, "child1", false)?;

    let form1_view = FormView::new(None);
    let form2_view = FormView::new(None);
    let child1_view = FormView::new(None);
    child1_view.set_var(
        "is_selected",
        Callable::new(|arguments| {
            let choice = arguments.first().cloned().unwrap_or(Value::Null);
            let values = match arguments.get(1) {
                Some(Value::Array(values)) => values.clone(),
                _ => PhpArray::new(),
            };
            Ok(Value::Bool(
                values.iter().any(|(_, v)| v.identical(&choice)),
            ))
        })
        .to_value(),
    );

    add(&form1, &child1)?;
    add(&form2, &child1)?;

    form1_view.set_child("child1", Arc::clone(&child1_view));
    form2_view.set_child("child1", Arc::clone(&child1_view));

    t.data_collector.collect_configuration(&form1)?;
    t.data_collector.collect_default_data(&form1)?;
    t.data_collector.collect_submitted_data(&form1)?;
    t.data_collector.collect_view_variables(&form1_view);
    t.data_collector.build_final_form_tree(&form1, &form1_view);

    t.data_collector.collect_configuration(&form2)?;
    t.data_collector.collect_default_data(&form2)?;
    t.data_collector.collect_submitted_data(&form2)?;
    t.data_collector.collect_view_variables(&form2_view);
    t.data_collector.build_final_form_tree(&form2, &form2_view);

    // serialize($this->dataCollector)
    t.data_collector.serialize();
    Ok(())
}

#[test]
fn testFinalFormReliesOnFormViewStructure() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    let child1 = create_child_form(&t.factory, "first", false)?;
    add(&t.form, &child1)?;
    let child2 = create_child_form(&t.factory, "second", false)?;
    add(&t.form, &child2)?;

    t.view.set_child("second", Arc::clone(&t.child_view));

    t.data_collector.build_preliminary_form_tree(&t.form);

    let child1_data = array([("children", empty())]);
    let child2_data = array([("children", empty())]);

    let form_data = array([(
        "children",
        array([
            ("first", child1_data.clone()),
            ("second", child2_data.clone()),
        ]),
    )]);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![
                (&t.form, form_data),
                (&child1, child1_data.clone()),
                (&child2, child2_data.clone()),
            ],
        ),
        &t.data(),
    );

    t.data_collector.build_final_form_tree(&t.form, &t.view);

    let form_data = array([(
        "children",
        array([
            // "first" not present in FormView
            ("second", child2_data.clone()),
        ]),
    )]);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![
                (&t.form, form_data),
                (&child1, child1_data),
                (&child2, child2_data),
            ],
        ),
        &t.data(),
    );
    Ok(())
}

#[test]
fn testChildViewsCanBeWithoutCorrespondingChildForms() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    // don't add $this->childForm to $this->form!

    t.view.set_child("child", Arc::clone(&t.child_view));

    // explicitly call collectConfiguration(), since $this->childForm is not
    // contained in the form tree
    t.data_collector.collect_configuration(&t.form)?;
    t.data_collector.collect_configuration(&t.child_form)?;
    t.data_collector.build_final_form_tree(&t.form, &t.view);

    let child_form_data = array([
        // no "config" key
        ("children", empty()),
    ]);

    let mut form_data = config(&t.form, "name", "name");
    form_data.push(("children", array([("child", child_form_data)])));
    let form_data = assoc(form_data);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![
                (&t.form, form_data),
                // no child entry
            ],
        ),
        &t.data(),
    );
    Ok(())
}

#[test]
fn testChildViewsWithoutCorrespondingChildFormsMayBeExplicitlyAssociated() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    // don't add $this->childForm to $this->form!

    t.view.set_child("child", Arc::clone(&t.child_view));

    // but associate the two
    t.data_collector
        .associate_form_with_view(&t.child_form, &t.child_view);

    // explicitly call collectConfiguration(), since $this->childForm is not
    // contained in the form tree
    t.data_collector.collect_configuration(&t.form)?;
    t.data_collector.collect_configuration(&t.child_form)?;
    t.data_collector.build_final_form_tree(&t.form, &t.view);

    let mut child_form_data = config(&t.child_form, "child", "child");
    child_form_data.push(("children", empty()));
    let child_form_data = assoc(child_form_data);

    let mut form_data = config(&t.form, "name", "name");
    form_data.push(("children", array([("child", child_form_data.clone())])));
    let form_data = assoc(form_data);

    assert_equals(
        &expected(
            vec![("name", form_data.clone())],
            vec![(&t.form, form_data), (&t.child_form, child_form_data)],
        ),
        &t.data(),
    );
    Ok(())
}

#[test]
fn testCollectSubmittedDataCountsErrors() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    let form1 = create_form(&t.factory, "form1")?;
    let child_form1 = create_child_form(&t.factory, "child1", false)?;
    let form2 = create_form(&t.factory, "form2")?;

    add(&form1, &child_form1)?;

    form1.add_error(FormError::message("foo"))?;
    child_form1.add_error(FormError::message("bar"))?;
    child_form1.add_error(FormError::message("bam"))?;
    form2.add_error(FormError::message("baz"))?;

    t.data_collector.collect_submitted_data(&form1)?;

    let data = t.data_collector.get_data();
    assert!(get(&data, "nb_errors").identical(&Value::Int(3)));

    t.data_collector.collect_submitted_data(&form2)?;

    let data = t.data_collector.get_data();
    assert!(get(&data, "nb_errors").identical(&Value::Int(4)));
    Ok(())
}

#[test]
#[expect(clippy::similar_names, reason = "the names of the upstream test")]
fn testCollectSubmittedDataExpandedFormsErrors() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    let child1_form = create_child_form(&t.factory, "child1", true)?;
    let child11_form = create_child_form(&t.factory, "child11", false)?;
    let child2_form = create_child_form(&t.factory, "child2", true)?;
    let child21_form = create_child_form(&t.factory, "child21", false)?;

    add(&child1_form, &child11_form)?;
    add(&child2_form, &child21_form)?;
    add(&t.form, &child1_form)?;
    add(&t.form, &child2_form)?;

    child11_form.add_error(FormError::message("foo"))?;

    t.data_collector.collect_submitted_data(&t.form)?;
    t.data_collector.build_preliminary_form_tree(&t.form);

    let data = t.data_collector.get_data();
    let form_data = get(&get(&data, "forms"), "name");
    let child1_data = get(&get(&form_data, "children"), "child1");
    let child11_data = get(&get(&child1_data, "children"), "child11");
    let child2_data = get(&get(&form_data, "children"), "child2");
    let child21_data = get(&get(&child2_data, "children"), "child21");

    assert!(get(&form_data, "has_children_error").identical(&Value::Bool(true)));
    assert!(get(&child1_data, "has_children_error").identical(&Value::Bool(true)));
    assert!(
        !has(&child11_data, "has_children_error"),
        "The leaf data does not contains \"has_children_error\" property."
    );
    assert!(get(&child2_data, "has_children_error").identical(&Value::Bool(false)));
    assert!(
        !has(&child21_data, "has_children_error"),
        "The leaf data does not contains \"has_children_error\" property."
    );
    Ok(())
}

#[test]
fn testReset() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    let form = create_form(&t.factory, "my_form")?;

    t.data_collector.build_preliminary_form_tree(&form);
    t.data_collector.collect_submitted_data(&form)?;

    assert!(count(&get(&t.data_collector.get_data(), "forms")) > 0);
    assert!(count(&get(&t.data_collector.get_data(), "forms_by_hash")) > 0);

    t.data_collector.reset();

    assert!(
        array([
            ("forms", empty()),
            ("forms_by_hash", empty()),
            ("nb_errors", Value::Int(0)),
        ])
        .identical(&t.data_collector.get_data())
    );
    Ok(())
}

#[test]
fn testResetReleasesTheCollectedForms() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    let builder =
        t.factory
            .create_named_builder("form", form_type::CLASS, Value::Null, PhpArray::new())?;
    builder.add(
        BuilderChild::from("name"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    let form = builder.get_form()?;
    form.submit(array([("name", Value::from("value"))]), true)?;
    let view = form.create_view(None)?;

    t.data_collector.collect_configuration(&form)?;
    t.data_collector.collect_submitted_data(&form)?;
    t.data_collector.collect_view_variables(&view);
    t.data_collector.build_final_form_tree(&form, &view);

    let form_reference = Arc::downgrade(&form);
    drop((builder, form, view));

    t.data_collector.reset();

    assert!(form_reference.upgrade().is_none());
    Ok(())
}

#[test]
fn testCollectMissingDataFromChildFormAddedOnFormEvents() -> Result<(), Error> {
    let mut t = Fixture::new()?;
    let mut options = PhpArray::new();
    options.insert("entry_type", Value::from(text_type::CLASS));
    options.insert("allow_add", Value::Bool(true));
    // data is locked and modelData (null) is different to the
    // configured data, so modifications of the configured data
    // won't be allowed at this point. It also means *_SET_DATA
    // events won't dispatched either. Therefore, no child form
    // is created during the mapping of data to the form.
    options.insert("data", Value::Array(PhpArray::list([Value::from("foo")])));
    let builder = t.factory.create_named_builder(
        "root",
        form_type::CLASS,
        array([("items", Value::Null)]),
        PhpArray::new(),
    )?;
    builder.add(
        BuilderChild::from("items"),
        Some(collection_type::CLASS),
        options,
    )?;
    let form = builder.get_form()?;

    t.data_collector.collect_configuration(&form)?;
    t.data_collector.build_preliminary_form_tree(&form);
    let data = t.data_collector.get_data();
    assert_eq!(
        2,
        count(&get(&data, "forms_by_hash")),
        "only \"root\" and \"items\" forms were collected, the \"items\" children do not exist yet."
    );

    let forms_by_hash = |data: &Value| match get(data, "forms_by_hash") {
        Value::Array(array) => array.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    for form_data in forms_by_hash(&data) {
        assert!(!has(&form_data, "default_data"));
    }

    t.data_collector.collect_default_data(&form)?;
    t.data_collector.build_preliminary_form_tree(&form);
    let data = t.data_collector.get_data();
    assert_eq!(
        3,
        count(&get(&data, "forms_by_hash")),
        "extracted missing configuration of the \"items\" children [\"0\" => foo]."
    );
    assert!(
        Value::Array(PhpArray::list([Value::from("foo")]))
            .identical(&form.get("items")?.get_data()?)
    );

    for form_data in forms_by_hash(&data) {
        assert!(has(&form_data, "default_data"));
    }

    form.submit(
        array([(
            "items",
            Value::Array(PhpArray::list([Value::from("foo"), Value::from("bar")])),
        )]),
        true,
    )?;
    t.data_collector.collect_submitted_data(&form)?;
    t.data_collector.build_preliminary_form_tree(&form);
    let data = t.data_collector.get_data();
    assert_eq!(
        4,
        count(&get(&data, "forms_by_hash")),
        "extracted missing configuration of the \"items\" children [\"1\" => bar]."
    );
    assert!(
        Value::Array(PhpArray::list([Value::from("foo"), Value::from("bar")]))
            .identical(&form.get("items")?.get_data()?)
    );

    for form_data in forms_by_hash(&data) {
        assert!(has(&form_data, "default_data"));
    }
    Ok(())
}
