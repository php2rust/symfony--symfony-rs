//! Port of Symfony\Component\Form\Tests\Extension\HtmlSanitizer\Type\TextTypeHtmlSanitizerExtensionTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Tests/Extension/HtmlSanitizer/Type/TextTypeHtmlSanitizerExtensionTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::abstract_extension::AbstractExtension;
use php2rs_rustfony_form::exception::{Class, Error};
use php2rs_rustfony_form::extension::core::core_extension::CoreLoader;
use php2rs_rustfony_form::extension::core::types::{form_type, text_type};
use php2rs_rustfony_form::extension::html_sanitizer::{
    HtmlSanitizerInterface, SanitizerContainer, html_sanitizer_extension,
};
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;

use crate::common::array;

/// `$this->createMock(HtmlSanitizerInterface::class)` that expects
/// `sanitize('foobar')` once and returns `$output`.
#[derive(Debug)]
struct MockSanitizer {
    output: &'static str,
    inputs: Mutex<Vec<String>>,
}

impl MockSanitizer {
    fn new(output: &'static str) -> Arc<Self> {
        Arc::new(Self {
            output,
            inputs: Mutex::new(Vec::new()),
        })
    }

    /// `expects($this->once())->with('foobar')`.
    fn verify(&self) {
        let inputs = self.inputs.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(vec!["foobar".to_owned()], *inputs);
    }
}

impl HtmlSanitizerInterface for MockSanitizer {
    fn sanitize(&self, input: &str) -> String {
        self.inputs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(input.to_owned());
        self.output.to_owned()
    }
}

/// `new ServiceLocator(['foo' => ..., 'bar' => ...])`.
struct Sanitizers {
    foo: Arc<MockSanitizer>,
    bar: Arc<MockSanitizer>,
}

impl SanitizerContainer for Sanitizers {
    fn get(&self, id: &str) -> Result<Arc<dyn HtmlSanitizerInterface>, Error> {
        match id {
            "foo" => Ok(self.foo.clone()),
            "bar" => Ok(self.bar.clone()),
            _ => Err(Error::new(
                Class::InvalidArgument,
                format!("Service \"{id}\" not found."),
            )),
        }
    }
}

/// `setUp()` with `getExtensions()`: the core extension and
/// `HtmlSanitizerExtension` with the `foo` and `bar` sanitizers, `foo` by
/// default.
fn factory(
    foo_sanitizer: &Arc<MockSanitizer>,
    bar_sanitizer: &Arc<MockSanitizer>,
) -> FormFactoryRef {
    let mut builder = FormFactoryBuilder::new(true);
    builder.add_extension(Arc::new(AbstractExtension::new(CoreLoader::new(
        None, None, None,
    ))));
    builder.add_extension(Arc::new(html_sanitizer_extension(
        Arc::new(Sanitizers {
            foo: Arc::clone(foo_sanitizer),
            bar: Arc::clone(bar_sanitizer),
        }),
        "foo",
    )));
    builder.get_form_factory()
}

/// `['data' => $value]`.
fn data(value: Value) -> Value {
    array([("data", value)])
}

/// The options of the `data` field.
fn options(entries: &[(&str, Value)]) -> PhpArray {
    let mut options = PhpArray::new();
    for (key, value) in entries {
        options.insert(*key, value.clone());
    }
    options
}

/// A form with a `data` text field with `$options`, submitted with
/// `['data' => 'foobar']`: its data.
fn submit(factory: &FormFactoryRef, options: PhpArray) -> Result<Value, Error> {
    let builder = factory.create_builder(form_type::CLASS, data(Value::Null), PhpArray::new())?;
    builder.add(BuilderChild::from("data"), Some(text_type::CLASS), options)?;
    let form = builder.get_form()?;
    form.submit(data(Value::from("foobar")), true)?;
    form.get_data()
}

#[test]
fn testSanitizer() -> Result<(), Error> {
    let foo_sanitizer = MockSanitizer::new("foo");
    let bar_sanitizer = MockSanitizer::new("bar");
    let factory = factory(&foo_sanitizer, &bar_sanitizer);

    let actual = submit(&factory, options(&[("sanitize_html", Value::Bool(true))]))?;

    assert!(data(Value::from("foo")).identical(&actual), "{actual:?}");

    let actual = submit(
        &factory,
        options(&[
            ("sanitize_html", Value::Bool(true)),
            ("sanitizer", Value::from("bar")),
        ]),
    )?;

    assert!(data(Value::from("bar")).identical(&actual), "{actual:?}");

    foo_sanitizer.verify();
    bar_sanitizer.verify();
    Ok(())
}
