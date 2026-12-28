//! Port of Extension/Core/EventListener/ResizeFormListenerTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/EventListener/ResizeFormListenerTest.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{ArrayIterator, ArrayObject};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::callback_transformer::CallbackTransformer;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::core::event_listener::{DeleteEmpty, ResizeFormListener};
use php2rs_rustfony_form::extension::core::types::text_type;
use php2rs_rustfony_form::form_builder_interface::{
    BuilderChild, FormBuilderInterface, FormBuilderRef,
};
use php2rs_rustfony_form::form_config_interface::FormConfigBuilderInterface;
use php2rs_rustfony_form::form_event::{FormEvent, Kind};
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use php2rs_rustfony_form::form_registry::register_type;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use php2rs_rustfony_form::{FormBuilder, FormRef};
use symfony_event_dispatcher::EventDispatcher;

use crate::common::{assert_equals, assert_exception};
use crate::fixtures::array_collection::ArrayCollectionObject;

/// `NestedType`: a `name` child.
#[derive(Debug, Default, Clone, Copy)]
struct NestedType;

impl NestedType {
    const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Extension\\Core\\EventListener\\NestedType";
}

impl FormTypeInterface for NestedType {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = options;
        builder.add(BuilderChild::from("name"), None, PhpArray::new())?;
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `setUp()`: the factory, and the builder (`$this->builder`).
struct Setup {
    factory: FormFactoryRef,
    builder: Arc<FormBuilder>,
}

impl Setup {
    fn new() -> Result<Self, Error> {
        let factory: FormFactoryRef = FormFactoryBuilder::new(false).get_form_factory();
        let builder = get_builder(&factory, "name")?;
        builder.set_compound(true)?;
        builder.set_data_mapper(Some(Arc::new(DataMapper::default())))?;
        Ok(Self { factory, builder })
    }

    /// `$this->builder->add($this->getBuilder($name))`.
    fn add_builder(&self, name: &str) -> Result<(), Error> {
        let child: FormBuilderRef = get_builder(&self.factory, name)?;
        self.builder
            .add(BuilderChild::Builder(child), None, PhpArray::new())?;
        Ok(())
    }

    /// `$this->builder->getForm()`.
    fn form(&self) -> Result<FormRef, Error> {
        self.builder.get_form()
    }
}

/// `getBuilder($name)`.
fn get_builder(factory: &FormFactoryRef, name: &str) -> Result<Arc<FormBuilder>, Error> {
    FormBuilder::new(
        Some(name),
        None,
        Arc::new(EventDispatcher::new()),
        Arc::clone(factory),
        PhpArray::new(),
    )
}

/// `new ResizeFormListener(TextType::class, [], $allowAdd, $allowDelete)`.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the arguments of the PHP constructor"
)]
fn listener(allow_add: bool, allow_delete: bool) -> ResizeFormListener {
    ResizeFormListener::new(
        text_type::CLASS,
        PhpArray::new(),
        allow_add,
        allow_delete,
        DeleteEmpty::Bool(false),
        None,
        false,
    )
}

/// `['attr' => ['maxlength' => 10]]`.
fn maxlength_options() -> PhpArray {
    arr!["attr" => arr!["maxlength" => 10]]
}

/// `$form->get($name)->getData()`.
fn child_data(form: &FormRef, name: &str) -> Result<Value, Error> {
    form.get(name)?.get_data()
}

/// `assertArrayNotHasKey($key, $data)` for an `ArrayAccess` object.
#[track_caller]
fn assert_object_has_no_key(data: &Value, key: i64) {
    let exists = data
        .as_object()
        .and_then(|object| object.offset_exists(&Value::Int(key)))
        .is_some_and(|exists| exists.unwrap_or(false));
    assert!(!exists, "the data has the key {key}");
}

#[test]
fn testPostSetDataResizesForm() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("0")?;
    setup.add_builder("1")?;
    setup
        .builder
        .add_event_subscriber(Arc::new(ResizeFormListener::new(
            text_type::CLASS,
            maxlength_options(),
            false,
            false,
            DeleteEmpty::Bool(false),
            None,
            false,
        )))?;

    let form = setup.form()?;

    assert!(form.has("0"));

    // initialize the form
    form.set_data(Value::from(arr![1 => "string", 2 => "string"]))?;

    assert!(!form.has("0"));
    assert!(form.has("1"));
    assert!(form.has("2"));

    assert!(Value::from("string").identical(&child_data(&form, "1")?));
    assert!(Value::from("string").identical(&child_data(&form, "2")?));
    Ok(())
}

#[test]
fn testPostSetDataRequiresArrayOrTraversable() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup
        .builder
        .add_event_subscriber(Arc::new(listener(false, false)))?;
    let form = setup.form()?;

    assert_exception(
        "UnexpectedTypeException",
        form.set_data(Value::from("no array or traversable")),
    );
    Ok(())
}

#[test]
fn testPostSetDataDealsWithNullData() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup
        .builder
        .add_event_subscriber(Arc::new(listener(false, false)))?;
    let form = setup.form()?;
    form.set_data(Value::Null)?;

    assert_eq!(0, form.count());
    Ok(())
}

/// The model transformer from a JSON text to an array.
fn json_transformer() -> Arc<CallbackTransformer> {
    Arc::new(CallbackTransformer::new(
        |value| {
            let json = value.to_php_string().unwrap_or_default();
            Ok(
                php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false)
                    .unwrap_or_default(),
            )
        },
        |value| {
            Ok(
                php2rs_compatibility_tools::value::json::encode(value, 0, 512)
                    .map_or(Value::Bool(false), |encoded| {
                        encoded.json.map_or(Value::Bool(false), Value::from)
                    }),
            )
        },
    ))
}

#[test]
fn testPostSetDataResizesFormFromViewData() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup
        .builder
        .add_model_transformer(json_transformer(), false)?;
    setup
        .builder
        .add_event_subscriber(Arc::new(listener(false, false)))?;

    let form = setup.form()?;
    form.set_data(Value::from(r#"{"1":"first","2":"second"}"#))?;

    assert_eq!(2, form.count());
    assert!(Value::from("first").identical(&child_data(&form, "1")?));
    assert!(Value::from("second").identical(&child_data(&form, "2")?));
    Ok(())
}

#[test]
fn testPreSubmitResizesUpIfAllowAdd() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("0")?;
    setup
        .builder
        .add_event_subscriber(Arc::new(ResizeFormListener::new(
            text_type::CLASS,
            maxlength_options(),
            true,
            false,
            DeleteEmpty::Bool(false),
            None,
            false,
        )))?;

    let form = setup.form()?;

    assert!(form.has("0"));
    assert!(!form.has("1"));

    form.submit(Value::from(arr![0 => "string", 1 => "string"]), true)?;

    assert!(form.has("0"));
    assert!(form.has("1"));
    Ok(())
}

#[test]
fn testPreSubmitResizesDownIfAllowDelete() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("0")?;
    setup.add_builder("1")?;
    setup
        .builder
        .add_event_subscriber(Arc::new(listener(false, true)))?;

    let form = setup.form()?;
    // initialize the form
    form.set_data(Value::from(arr![0 => "string", 1 => "string"]))?;

    assert!(form.has("0"));
    assert!(form.has("1"));

    form.submit(Value::from(arr![0 => "string"]), true)?;

    assert!(form.has("0"));
    assert!(!form.has("1"));
    Ok(())
}

// fix for https://github.com/symfony/symfony/pull/493
#[test]
fn testPreSubmitRemovesZeroKeys() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("0")?;

    let form = setup.form()?;
    let event = FormEvent::new(Kind::Form, Arc::clone(&form), Value::from(PhpArray::new()));
    let listener = listener(false, true);
    listener.pre_submit(&event)?;

    assert!(!form.has("0"));
    Ok(())
}

#[test]
fn testPreSubmitDoesNothingIfNotAllowAddNorAllowDelete() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("0")?;
    setup.add_builder("1")?;

    let data = Value::from(arr![0 => "string", 2 => "string"]);
    let form = setup.form()?;
    let event = FormEvent::new(Kind::Form, Arc::clone(&form), data);
    let listener = listener(false, false);
    listener.pre_submit(&event)?;

    assert!(form.has("0"));
    assert!(form.has("1"));
    assert!(!form.has("2"));
    Ok(())
}

#[test]
fn testPreSubmitDealsWithNoArrayOrTraversable() -> Result<(), Error> {
    let setup = Setup::new()?;
    let data = Value::from("no array or traversable");
    let form = setup.form()?;
    let event = FormEvent::new(Kind::Form, Arc::clone(&form), data);
    let listener = listener(false, false);
    listener.pre_submit(&event)?;

    assert!(!form.has("1"));
    Ok(())
}

#[test]
fn testPreSubmitDealsWithNullData() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("1")?;

    let form = setup.form()?;
    let event = FormEvent::new(Kind::Form, Arc::clone(&form), Value::Null);
    let listener = listener(false, true);
    listener.pre_submit(&event)?;

    assert!(!form.has("1"));
    Ok(())
}

// fixes https://github.com/symfony/symfony/pull/40
#[test]
fn testPreSubmitDealsWithEmptyData() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("1")?;

    let form = setup.form()?;
    let event = FormEvent::new(Kind::Form, Arc::clone(&form), Value::from(""));
    let listener = listener(false, true);
    listener.pre_submit(&event)?;

    assert!(!form.has("1"));
    Ok(())
}

#[test]
fn testOnSubmitNormDataRemovesEntriesMissingInTheFormIfAllowDelete() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("1")?;

    let data = Value::from(arr![0 => "first", 1 => "second", 2 => "third"]);
    let form = setup.form()?;
    let mut event = FormEvent::new(Kind::Form, form, data);
    let listener = listener(false, true);
    listener.on_submit(&mut event)?;

    assert_equals(&Value::from(arr![1 => "second"]), event.get_data());
    Ok(())
}

#[test]
fn testOnSubmitNormDataDoesNothingIfNotAllowDelete() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("1")?;

    let data = Value::from(arr![0 => "first", 1 => "second", 2 => "third"]);
    let form = setup.form()?;
    let mut event = FormEvent::new(Kind::Form, form, data.clone());
    let listener = listener(false, false);
    listener.on_submit(&mut event)?;

    assert_equals(&data, event.get_data());
    Ok(())
}

#[test]
fn testOnSubmitNormDataRequiresArrayOrTraversable() -> Result<(), Error> {
    let setup = Setup::new()?;
    let data = Value::from("no array or traversable");
    let mut event = FormEvent::new(Kind::Form, setup.form()?, data);
    let listener = listener(false, false);
    assert_exception("UnexpectedTypeException", listener.on_submit(&mut event));
    Ok(())
}

#[test]
fn testOnSubmitNormDataDealsWithNullData() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("1")?;

    let mut event = FormEvent::new(Kind::Form, setup.form()?, Value::Null);
    let listener = listener(false, true);
    listener.on_submit(&mut event)?;

    assert_equals(&Value::from(PhpArray::new()), event.get_data());
    Ok(())
}

#[test]
fn testOnSubmitDealsWithDoctrineCollection() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("1")?;

    let data = ArrayCollectionObject::object(arr![0 => "first", 1 => "second", 2 => "third"]);
    let mut event = FormEvent::new(Kind::Form, setup.form()?, data);
    let listener = listener(false, true);
    listener.on_submit(&mut event)?;

    assert_object_has_no_key(event.get_data(), 0);
    assert_object_has_no_key(event.get_data(), 2);
    Ok(())
}

#[test]
fn testOnSubmitDealsWithObjectBackedIteratorAggregate() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("1")?;

    let data = Value::new_object(ArrayObject::new(
        arr![0 => "first", 1 => "second", 2 => "third"],
    ));
    let mut event = FormEvent::new(Kind::Form, setup.form()?, data);
    let listener = listener(false, true);
    listener.on_submit(&mut event)?;

    assert_object_has_no_key(event.get_data(), 0);
    assert_object_has_no_key(event.get_data(), 2);
    Ok(())
}

#[test]
fn testKeepAsListWorksWithTraversableArrayAccess() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup.add_builder("1")?;

    let data = Value::new_object(ArrayIterator::new(
        arr![0 => "first", 1 => "second", 2 => "third"],
    ));
    let mut event = FormEvent::new(Kind::Form, setup.form()?, data);
    let listener = ResizeFormListener::new(
        text_type::CLASS,
        PhpArray::new(),
        false,
        false,
        DeleteEmpty::Bool(false),
        None,
        true,
    );
    listener.on_submit(&mut event)?;

    let object = event.get_data().as_object().cloned();
    let count = object
        .as_ref()
        .and_then(|object| object.php_count())
        .and_then(Result::ok);
    assert_eq!(Some(1), count);
    // `assertArrayHasKey(0, ...)` calls `offsetExists(0)`, which is true
    // for the key with the `null` value; php-value's `offset_exists()` is
    // `isset()`, so the keys are read by traversing.
    let has_zero = object
        .and_then(|object| object.traverse())
        .and_then(Result::ok)
        .is_some_and(|pairs| pairs.iter().any(|(key, _)| key.identical(&Value::Int(0))));
    assert!(has_zero);
    Ok(())
}

#[test]
fn testOnSubmitDeleteEmptyNotCompoundEntriesIfAllowDelete() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup
        .builder
        .set_data(Value::from(arr!["0" => "first", "1" => "second"]))?;
    setup.add_builder("0")?;
    setup.add_builder("1")?;
    setup
        .builder
        .add_event_subscriber(Arc::new(ResizeFormListener::new(
            text_type::CLASS,
            PhpArray::new(),
            false,
            true,
            DeleteEmpty::Bool(true),
            None,
            false,
        )))?;

    let form = setup.form()?;

    form.submit(Value::from(arr![0 => "first", 1 => ""]), true)?;

    assert_equals(&Value::from(arr![0 => "first"]), &form.get_data()?);
    Ok(())
}

#[test]
fn testOnSubmitDeleteEmptyCompoundEntriesIfAllowDelete() -> Result<(), Error> {
    register_type(NestedType::CLASS, || Arc::new(NestedType));
    let setup = Setup::new()?;
    setup.builder.set_data(Value::from(arr![
        "0" => arr!["name" => "John"],
        "1" => arr!["name" => "Jane"],
    ]))?;
    setup.builder.add(
        BuilderChild::from("0"),
        Some(NestedType::CLASS),
        PhpArray::new(),
    )?;
    setup.builder.add(
        BuilderChild::from("1"),
        Some(NestedType::CLASS),
        PhpArray::new(),
    )?;
    // static fn ($data) => empty($data['name'])
    let callback = Callable::new(|arguments| {
        let name = match arguments.first() {
            Some(Value::Array(data)) => data.get(&Key::from("name")).cloned(),
            _ => None,
        };
        Ok(Value::Bool(!name.is_some_and(|name| name.is_truthy())))
    });
    setup
        .builder
        .add_event_subscriber(Arc::new(ResizeFormListener::new(
            NestedType::CLASS,
            PhpArray::new(),
            false,
            true,
            DeleteEmpty::Callback(callback),
            None,
            false,
        )))?;

    let form = setup.form()?;
    form.submit(
        Value::from(arr!["0" => arr!["name" => "John"], "1" => arr!["name" => ""]]),
        true,
    )?;

    assert_equals(
        &Value::from(arr!["0" => arr!["name" => "John"]]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testOnSubmitDeleteEmptyKeepsExistingEntriesOfViewData() -> Result<(), Error> {
    let setup = Setup::new()?;
    setup
        .builder
        .add_model_transformer(json_transformer(), false)?;
    setup
        .builder
        .add_event_subscriber(Arc::new(ResizeFormListener::new(
            text_type::CLASS,
            PhpArray::new(),
            true,
            false,
            DeleteEmpty::Bool(true),
            None,
            false,
        )))?;

    let form = setup.form()?;
    form.set_data(Value::from(r#"{"first":"a"}"#))?;
    form.submit(Value::from(arr!["first" => "", "second" => ""]), true)?;

    assert!(Value::from(r#"{"first":null}"#).identical(&form.get_data()?));
    Ok(())
}
