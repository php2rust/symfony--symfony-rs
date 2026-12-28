//! Port of DataMapperTest.php.
//!
//! The tests with `DateTime` data, `DateType`, `TextType` or `FormType`
//! wait for those types.
//!
//! Upstream: symfony/form Tests/Extension/Core/DataMapper/DataMapperTest.php

use std::any::Any;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyStore,
};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_form::data_mapper_interface::DataMapperInterface;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::data_accessor::property_path_accessor::PropertyPathAccessor;
use php2rs_rustfony_form::extension::core::data_mapper::DataMapper;
use php2rs_rustfony_form::extension::core::types::{date_type, form_type, text_type};
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::form_config_interface::{FormConfigBuilderInterface, FormConfigRef};
use php2rs_rustfony_form::form_error_iterator::FormErrorIterator;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryInterface;
use php2rs_rustfony_form::form_interface::{Child, FormInterface, FormRef};
use php2rs_rustfony_form::{Callable, Form, FormConfigBuilder, FormErrorRef, FormViewRef};
use symfony_event_dispatcher::EventDispatcher;
use symfony_property_access::{PropertyAccess, PropertyPath};

use crate::common::assert_equals;
use crate::fixtures::classes::{self, READONLY_PERSON, assert_object_equals};

/// `new PropertyPath($path)`.
fn path(path: &str) -> Result<Option<PropertyPath>, Error> {
    PropertyPath::new(path)
        .map(Some)
        .map_err(|e| Error::php(e.to_thrown()))
}

/// `new FormConfigBuilder($name, $dataClass, $this->dispatcher, $options)`.
fn config_with(
    name: Option<&str>,
    data_class: Option<&str>,
    options: PhpArray,
) -> Result<Arc<FormConfigBuilder>, Error> {
    Ok(Arc::new(FormConfigBuilder::new(
        name,
        data_class,
        Arc::new(EventDispatcher::new()),
        options,
    )?))
}

/// `new FormConfigBuilder($name, $dataClass, $this->dispatcher)`.
fn config(name: Option<&str>, data_class: Option<&str>) -> Result<Arc<FormConfigBuilder>, Error> {
    config_with(name, data_class, PhpArray::new())
}

/// `new Form($config)`.
fn form(config: &Arc<FormConfigBuilder>) -> Result<FormRef, Error> {
    Ok(Form::new(Arc::clone(config) as FormConfigRef)?)
}

/// `new \stdClass()` with the properties.
fn std_class(properties: PhpArray) -> Value {
    php2rs_compatibility_tools::value::object::StdClass::object(properties)
}

/// `$object->$name`.
fn property(object: &Value, name: &str) -> Value {
    crate::common::property(object, name)
}

/// The `stdClass` config with the `engine` property path and `byReference`.
fn engine_config(by_reference: bool) -> Result<Arc<FormConfigBuilder>, Error> {
    let config = config(Some("name"), Some("stdClass"))?;
    config.set_by_reference(by_reference)?;
    config.set_property_path(path("engine")?)?;
    Ok(config)
}

/// `SubmittedForm` and `NotSynchronizedForm`: a form that says it is
/// submitted, and maybe not synchronized.
struct SubmittedForm {
    inner: FormRef,
    synchronized: bool,
}

impl SubmittedForm {
    /// `new SubmittedForm($config)`.
    fn submitted(config: &Arc<FormConfigBuilder>) -> Result<FormRef, Error> {
        Ok(Arc::new(Self {
            inner: form(config)?,
            synchronized: true,
        }))
    }

    /// `new NotSynchronizedForm($config)`.
    fn not_synchronized(config: &Arc<FormConfigBuilder>) -> Result<FormRef, Error> {
        Ok(Arc::new(Self {
            inner: form(config)?,
            synchronized: false,
        }))
    }
}

impl FormInterface for SubmittedForm {
    fn set_parent(&self, parent: Option<&FormRef>) -> Result<(), Error> {
        self.inner.set_parent(parent)
    }

    fn get_parent(&self) -> Option<FormRef> {
        self.inner.get_parent()
    }

    fn add(&self, child: Child, type_: Option<&str>, options: &PhpArray) -> Result<(), Error> {
        self.inner.add(child, type_, options)
    }

    fn get(&self, name: &str) -> Result<FormRef, Error> {
        self.inner.get(name)
    }

    fn has(&self, name: &str) -> bool {
        self.inner.has(name)
    }

    fn remove(&self, name: &str) -> Result<(), Error> {
        self.inner.remove(name)
    }

    fn all(&self) -> Vec<(String, FormRef)> {
        self.inner.all()
    }

    fn php_clone(&self) -> FormRef {
        Arc::new(Self {
            inner: self.inner.php_clone(),
            synchronized: self.synchronized,
        })
    }

    fn get_errors(&self, deep: bool, flatten: bool) -> Result<FormErrorIterator, Error> {
        self.inner.get_errors(deep, flatten)
    }

    fn set_data(&self, model_data: Value) -> Result<(), Error> {
        self.inner.set_data(model_data)
    }

    fn get_data(&self) -> Result<Value, Error> {
        self.inner.get_data()
    }

    fn get_norm_data(&self) -> Result<Value, Error> {
        self.inner.get_norm_data()
    }

    fn get_view_data(&self) -> Result<Value, Error> {
        self.inner.get_view_data()
    }

    fn get_extra_data(&self) -> PhpArray {
        self.inner.get_extra_data()
    }

    fn get_config(&self) -> FormConfigRef {
        self.inner.get_config()
    }

    fn is_submitted(&self) -> bool {
        true
    }

    fn get_name(&self) -> String {
        self.inner.get_name()
    }

    fn get_property_path(&self) -> Option<PropertyPath> {
        self.inner.get_property_path()
    }

    fn add_error(&self, error: FormErrorRef) -> Result<(), Error> {
        self.inner.add_error(error)
    }

    fn is_valid(&self) -> Result<bool, Error> {
        self.inner.is_valid()
    }

    fn is_required(&self) -> bool {
        self.inner.is_required()
    }

    fn is_disabled(&self) -> bool {
        self.inner.is_disabled()
    }

    fn is_empty(&self) -> Result<bool, Error> {
        self.inner.is_empty()
    }

    fn is_synchronized(&self) -> bool {
        self.synchronized
    }

    fn get_transformation_failure(&self) -> Option<Error> {
        self.inner.get_transformation_failure()
    }

    fn initialize(&self) -> Result<(), Error> {
        self.inner.initialize()
    }

    fn handle_request(&self, request: &Value) -> Result<(), Error> {
        self.inner.handle_request(request)
    }

    fn submit(&self, submitted_data: Value, clear_missing: bool) -> Result<(), Error> {
        self.inner.submit(submitted_data, clear_missing)
    }

    fn get_root(&self) -> FormRef {
        self.inner.get_root()
    }

    fn is_root(&self) -> bool {
        self.inner.is_root()
    }

    fn create_view(&self, parent: Option<&FormViewRef>) -> Result<FormViewRef, Error> {
        self.inner.create_view(parent)
    }

    fn clear_errors(&self, deep: bool) -> bool {
        self.inner.clear_errors(deep)
    }

    fn class(&self) -> &'static str {
        if self.synchronized {
            "Symfony\\Component\\Form\\Tests\\Extension\\Core\\DataMapper\\SubmittedForm"
        } else {
            "Symfony\\Component\\Form\\Tests\\Extension\\Core\\DataMapper\\NotSynchronizedForm"
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `Tests\Fixtures\TypehintedPropertiesCar`: two typed public properties
/// that start uninitialized.
#[derive(Debug)]
struct TypehintedPropertiesCar {
    info: ClassInfo,
    store: PropertyStore,
}

impl TypehintedPropertiesCar {
    const CLASS: &'static str =
        "Symfony\\Component\\Form\\Tests\\Fixtures\\TypehintedPropertiesCar";

    /// `new TypehintedPropertiesCar()`.
    fn object() -> Value {
        let info = ClassInfo::new(Self::CLASS)
            .property(PropertyInfo::new("engine").typed("?string"))
            .property(PropertyInfo::new("color").typed("?string"));
        let store = PropertyStore::new(&info);
        Value::new_object(Self { info, store })
    }
}

impl PhpObject for TypehintedPropertiesCar {
    fn class(&self) -> &'static str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }
}

/// `DummyPerson`: a private name with a getter `myName()` and the setters
/// `rename()` and `setName()`.
#[derive(Debug)]
struct DummyPerson {
    name: Mutex<String>,
    info: ClassInfo,
}

impl DummyPerson {
    /// `new DummyPerson($name)`.
    fn object(name: &str) -> Value {
        let one = |method: &str| MethodInfo::new(method).parameter(ParameterInfo::new("name"));
        let info = ClassInfo::new(DUMMY_PERSON)
            .method(MethodInfo::new("__construct").parameter(ParameterInfo::new("name")))
            .method(MethodInfo::new("myName").returns("string"))
            .method(one("rename").returns("void"))
            .method(one("setName").returns("void"));
        Value::new_object(Self {
            name: Mutex::new(name.to_owned()),
            info,
        })
    }

    /// `$person->myName()`.
    fn my_name(person: &Value) -> Value {
        person
            .as_object()
            .and_then(|person| person.call_method("myName", &[]))
            .and_then(Result::ok)
            .unwrap_or(Value::Null)
    }
}

/// `DummyPerson::class`.
const DUMMY_PERSON: &str =
    "Symfony\\Component\\Form\\Tests\\Extension\\Core\\DataMapper\\DummyPerson";

impl PhpObject for DummyPerson {
    fn class(&self) -> &'static str {
        DUMMY_PERSON
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        ["__construct", "myName", "rename", "setName"]
            .map(str::to_owned)
            .to_vec()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.info)
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let mut stored = self.name.lock().ok()?;
        match name.to_ascii_lowercase().as_str() {
            "myname" => Some(Ok(Value::from(stored.as_str()))),
            "rename" | "setname" => {
                let name = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .map_or_default(|name| name.to_string_lossy().into_owned());
                *stored = name;
                Some(Ok(Value::Null))
            }
            _ => None,
        }
    }
}

/// `$this->mapper`.
fn mapper() -> DataMapper {
    DataMapper::default()
}

#[test]
fn testMapDataToFormsPassesObjectRefIfByReference() -> Result<(), Error> {
    let engine = std_class(PhpArray::new());
    let car = std_class(arr!["engine" => engine.clone()]);

    let form = form(&engine_config(true)?)?;

    mapper().map_data_to_forms(&car, &[Arc::clone(&form)])?;

    assert!(engine.identical(&form.get_data()?));
    Ok(())
}

#[test]
fn testMapDataToFormsPassesObjectCloneIfNotByReference() -> Result<(), Error> {
    let engine = std_class(arr!["brand" => "Rolls-Royce"]);
    let car = std_class(arr!["engine" => engine.clone()]);

    let form = form(&engine_config(false)?)?;

    mapper().map_data_to_forms(&car, &[Arc::clone(&form)])?;

    assert!(!engine.identical(&form.get_data()?));
    assert_equals(&engine, &form.get_data()?);
    Ok(())
}

#[test]
fn testMapDataToFormsIgnoresEmptyPropertyPath() -> Result<(), Error> {
    let car = std_class(PhpArray::new());

    let config = config(None, Some("stdClass"))?;
    config.set_by_reference(true)?;
    let form = form(&config)?;

    assert!(form.get_property_path().is_none());

    mapper().map_data_to_forms(&car, &[Arc::clone(&form)])?;

    assert!(matches!(form.get_data()?, Value::Null));
    Ok(())
}

#[test]
fn testMapDataToFormsIgnoresUnmapped() -> Result<(), Error> {
    let car = std_class(arr!["engine" => std_class(PhpArray::new())]);

    let config = engine_config(true)?;
    config.set_mapped(false)?;
    let form = form(&config)?;

    mapper().map_data_to_forms(&car, &[Arc::clone(&form)])?;

    assert!(matches!(form.get_data()?, Value::Null));
    Ok(())
}

#[test]
fn testMapDataToFormsIgnoresUninitializedProperties() -> Result<(), Error> {
    let engine_form = form(&config(Some("engine"), None)?)?;
    let color_form = form(&config(Some("color"), None)?)?;

    let car = TypehintedPropertiesCar::object();
    if let Some(store) = car.as_object().and_then(|car| car.property_store()) {
        store.set("engine", Value::from("BMW"));
    }

    mapper().map_data_to_forms(&car, &[Arc::clone(&engine_form), Arc::clone(&color_form)])?;

    assert!(property(&car, "engine").identical(&engine_form.get_data()?));
    assert!(matches!(color_form.get_data()?, Value::Null));
    Ok(())
}

/// The `engine` config with the default data `$default`.
fn default_data_form(default: &Value) -> Result<FormRef, Error> {
    let config = engine_config(true)?;
    config.set_data(default.clone())?;
    form(&config)
}

#[test]
fn testMapDataToFormsSetsDefaultDataIfPassedDataIsNull() -> Result<(), Error> {
    let default = std_class(PhpArray::new());
    let form = default_data_form(&default)?;

    mapper().map_data_to_forms(&Value::Null, &[Arc::clone(&form)])?;

    assert!(default.identical(&form.get_data()?));
    Ok(())
}

#[test]
fn testMapDataToFormsSetsDefaultDataIfPassedDataIsEmptyArray() -> Result<(), Error> {
    let default = std_class(PhpArray::new());
    let form = default_data_form(&default)?;

    mapper().map_data_to_forms(&Value::from(PhpArray::new()), &[Arc::clone(&form)])?;

    assert!(default.identical(&form.get_data()?));
    Ok(())
}

#[test]
fn testMapFormsToDataWritesBackIfNotByReference() -> Result<(), Error> {
    let mut car = std_class(arr!["engine" => std_class(PhpArray::new())]);
    let engine = std_class(arr!["brand" => "Rolls-Royce"]);

    let config = engine_config(false)?;
    config.set_data(engine.clone())?;
    let form = SubmittedForm::submitted(&config)?;

    mapper().map_forms_to_data(&[form], &mut car)?;

    assert_equals(&engine, &property(&car, "engine"));
    assert!(!engine.identical(&property(&car, "engine")));
    Ok(())
}

#[test]
fn testMapFormsToDataWritesBackIfByReferenceButNoReference() -> Result<(), Error> {
    let mut car = std_class(arr!["engine" => std_class(PhpArray::new())]);
    let engine = std_class(PhpArray::new());

    let config = engine_config(true)?;
    config.set_data(engine.clone())?;
    let form = SubmittedForm::submitted(&config)?;

    mapper().map_forms_to_data(&[form], &mut car)?;

    assert!(engine.identical(&property(&car, "engine")));
    Ok(())
}

#[test]
fn testMapFormsToDataWritesBackIfByReferenceAndReference() -> Result<(), Error> {
    let car = std_class(arr!["engine" => "BMW"]);

    let config = config(Some("engine"), None)?;
    config.set_by_reference(true)?;
    config.set_property_path(path("engine")?)?;
    config.set_data(Value::from("Rolls-Royce"))?;
    let form = SubmittedForm::submitted(&config)?;

    if let Some(object) = car.as_object() {
        object.set_property(b"engine", Value::from("Rolls-Royce"));
    }

    let mut data = car.clone();
    mapper().map_forms_to_data(&[form], &mut data)?;

    assert!(Value::from("Rolls-Royce").identical(&property(&car, "engine")));
    Ok(())
}

/// A car whose engine is `$initialEngine`, and a form for the engine
/// path with the data `$engine`, made by `make`.
fn ignored_case(
    configure: impl FnOnce(&FormConfigBuilder) -> Result<(), Error>,
    make: impl FnOnce(&Arc<FormConfigBuilder>) -> Result<FormRef, Error>,
) -> Result<(), Error> {
    let initial_engine = std_class(PhpArray::new());
    let mut car = std_class(arr!["engine" => initial_engine.clone()]);
    let engine = std_class(PhpArray::new());

    let config = engine_config(true)?;
    config.set_data(engine)?;
    configure(&config)?;
    let form = make(&config)?;

    mapper().map_forms_to_data(&[form], &mut car)?;

    assert!(initial_engine.identical(&property(&car, "engine")));
    Ok(())
}

#[test]
fn testMapFormsToDataIgnoresUnmapped() -> Result<(), Error> {
    ignored_case(|config| config.set_mapped(false), SubmittedForm::submitted)
}

#[test]
fn testMapFormsToDataIgnoresUnsubmittedForms() -> Result<(), Error> {
    ignored_case(|_| Ok(()), form)
}

#[test]
fn testMapFormsToDataIgnoresEmptyData() -> Result<(), Error> {
    let initial_engine = std_class(PhpArray::new());
    let mut car = std_class(arr!["engine" => initial_engine.clone()]);

    let config = engine_config(true)?;
    config.set_data(Value::Null)?;
    let form = form(&config)?;

    mapper().map_forms_to_data(&[form], &mut car)?;

    assert!(initial_engine.identical(&property(&car, "engine")));
    Ok(())
}

#[test]
fn testMapFormsToDataIgnoresUnsynchronized() -> Result<(), Error> {
    ignored_case(|_| Ok(()), SubmittedForm::not_synchronized)
}

#[test]
fn testMapFormsToDataIgnoresDisabled() -> Result<(), Error> {
    ignored_case(|config| config.set_disabled(true), SubmittedForm::submitted)
}

#[test]
fn testMapFormsToUninitializedProperties() -> Result<(), Error> {
    let mut car = TypehintedPropertiesCar::object();
    let config = config(Some("engine"), None)?;
    config.set_data(Value::from("BMW"))?;
    let form = SubmittedForm::submitted(&config)?;

    mapper().map_forms_to_data(&[form], &mut car)?;

    assert!(Value::from("BMW").identical(&property(&car, "engine")));
    Ok(())
}

/// `provideDate()`: `new \DateTime()` and `new \DateTimeImmutable()`,
/// each with a clone.
fn provide_date() -> [(Value, Value); 2] {
    let now = php2rs_compatibility_tools::date::DateTimeImmutable::now();
    [
        (DateTime::object(now.clone()), DateTime::object(now.clone())),
        (Value::new_object(now.clone()), Value::new_object(now)),
    ]
}

#[test]
fn testMapFormsToDataDoesNotChangeEqualDateTimeInstance() -> Result<(), Error> {
    for (published_at, published_at_value) in provide_date() {
        let mut article = Value::from(arr!["publishedAt" => published_at_value.clone()]);

        let class = published_at
            .as_object()
            .map_or_default(|o| o.class().to_owned());
        let config = config(Some("publishedAt"), Some(&class))?;
        config.set_by_reference(false)?;
        config.set_property_path(path("[publishedAt]")?)?;
        config.set_data(published_at)?;
        let form = SubmittedForm::submitted(&config)?;

        mapper().map_forms_to_data(&[form], &mut article)?;

        let stored = article
            .as_array()
            .and_then(|article| {
                article
                    .get(&php2rs_compatibility_tools::value::Key::from("publishedAt"))
                    .cloned()
            })
            .unwrap_or(Value::Null);
        assert!(published_at_value.identical(&stored));
    }
    Ok(())
}

#[test]
fn testMapDataToFormsUsingGetCallbackOption() -> Result<(), Error> {
    let initial_name = "John Doe";
    let person = DummyPerson::object(initial_name);

    let config = config_with(
        Some("name"),
        None,
        arr!["getter" => Callable::new(|arguments| {
            Ok(arguments.first().map_or(Value::Null, DummyPerson::my_name))
        })
        .to_value()],
    )?;
    let form = form(&config)?;

    mapper().map_data_to_forms(&person, &[Arc::clone(&form)])?;

    assert!(Value::from(initial_name).identical(&form.get_data()?));
    Ok(())
}

#[test]
fn testMapFormsToDataUsingSetCallbackOption() -> Result<(), Error> {
    let mut person = DummyPerson::object("John Doe");

    let config = config_with(
        Some("name"),
        None,
        arr!["setter" => Callable::new(|arguments| {
            if let (Some(Value::Object(person)), Some(name)) = (arguments.first(), arguments.get(1)) {
                person.call_method("rename", std::slice::from_ref(name));
            }
            Ok(Value::Null)
        })
        .to_value()],
    )?;
    config.set_data(Value::from("Jane Doe"))?;
    let form = SubmittedForm::submitted(&config)?;

    mapper().map_forms_to_data(&[form], &mut person)?;

    assert!(Value::from("Jane Doe").identical(&DummyPerson::my_name(&person)));
    Ok(())
}

/// `new \DateTime($text, new \DateTimeZone($zone))`.
fn date_time_in_zone(text: &str, zone: &str) -> Value {
    let zone = match DateTimeZone::new(zone) {
        Ok(zone) => zone,
        Err(error) => panic!("{zone}: {error:?}"),
    };
    match DateTimeImmutable::new(text, Some(&zone)) {
        Ok(date) => DateTime::object(date),
        Err(error) => panic!("{text}: {error:?}"),
    }
}

#[test]
fn testMapFormsToDataMapsDateTimeInstanceToArrayIfNotSetBefore() -> Result<(), Error> {
    let mut builder = PropertyAccess::create_property_accessor_builder();
    let property_accessor = builder
        .enable_exception_on_invalid_index()
        .get_property_accessor();
    let form = FormFactoryBuilder::new(false)
        .get_form_factory()
        .create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
    form.set_data_mapper(Some(Arc::new(DataMapper::new(Some(Arc::new(
        PropertyPathAccessor::new(Some(Arc::new(property_accessor))),
    ))))))?;
    form.add(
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
    let form = form.get_form()?;

    form.submit(Value::from(arr!["date" => "04/08/2022"]), true)?;

    assert_equals(
        &Value::from(arr!["date" => date_time_in_zone("2022-08-04", "UTC")]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testMapFormToDataWithOnlyGetterConfigured() -> Result<(), Error> {
    let person = DummyPerson::object("foo");
    // The fixture class is declared in the test file.
    php2rs_rustfony_form::php::declare_class(DUMMY_PERSON);
    let form = FormFactoryBuilder::new(false)
        .get_form_factory()
        .create_builder(form_type::CLASS, person.clone(), PhpArray::new())?;
    form.add(
        BuilderChild::from("name"),
        Some(text_type::CLASS),
        arr![
            "getter" => Callable::new(|arguments| {
                Ok(arguments.first().map_or(Value::Null, DummyPerson::my_name))
            })
            .to_value(),
        ],
    )?;
    let form = form.get_form()?;
    form.submit(Value::from(arr!["name" => "bar"]), true)?;

    assert!(Value::from("bar").identical(&DummyPerson::my_name(&person)));
    Ok(())
}

/// A generator can be read only once; the port takes the forms as a
/// slice.
#[test]
fn testMapFormsToDataAcceptsFormsThatCanBeIteratedOnlyOnce() -> Result<(), Error> {
    let new_person = |name: &str| classes::new(READONLY_PERSON, list![name]);
    let builder = FormFactoryBuilder::new(false)
        .get_form_factory()
        .create_builder(
            form_type::CLASS,
            new_person("Bernhard"),
            arr!["data_class" => READONLY_PERSON],
        )?;
    builder.add(
        BuilderChild::from("name"),
        Some(text_type::CLASS),
        PhpArray::new(),
    )?;
    let form = builder.get_form()?;
    form.submit(Value::from(arr!["name" => "Fabien"]), true)?;
    let mut person = new_person("Bernhard");

    let forms: Vec<FormRef> = form.all().into_iter().map(|(_, child)| child).collect();
    DataMapper::default().map_forms_to_data(&forms, &mut person)?;

    assert_object_equals(&new_person("Fabien"), &person);
    Ok(())
}
