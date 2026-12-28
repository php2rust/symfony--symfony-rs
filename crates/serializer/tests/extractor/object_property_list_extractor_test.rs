//! ObjectPropertyListExtractorTest.php at symfony/serializer. The PHPUnit
//! mock of `PropertyListExtractorInterface` is [`PropertyListMock`]: it
//! checks its arguments and counts its calls. Upstream's `['bar' => true]`
//! context has no key that the typed property-info context keeps, so a
//! context with one option set stands for it.
//!
//! Upstream: symfony/serializer Tests/Extractor/ObjectPropertyListExtractorTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_serializer::extractor::{
    ObjectPropertyListExtractor, ObjectPropertyListExtractorInterface,
};
use php2rs_rustfony_serializer::php::Callback;
use symfony_property_info::{Context, PropertyListExtractor};
use symfony_type_info::Exception;

/// `createMock(PropertyListExtractorInterface::class)` expecting one
/// `getProperties($class, $context)` call.
struct PropertyListMock {
    class: String,
    context: Context,
    calls: AtomicUsize,
}

impl PropertyListMock {
    fn new(class: &str, context: Context) -> Arc<Self> {
        Arc::new(Self {
            class: class.to_owned(),
            context,
            calls: AtomicUsize::new(0),
        })
    }
}

impl PropertyListExtractor for PropertyListMock {
    fn get_properties(
        &self,
        class: &str,
        context: &Context,
    ) -> Result<Option<Vec<String>>, Exception> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        assert_eq!(self.class, class);
        assert_eq!(self.context, *context);
        Ok(Some(properties()))
    }
}

fn context() -> Context {
    Context {
        enable_getter_setter_extraction: Some(true),
        ..Context::default()
    }
}

fn properties() -> Vec<String> {
    vec!["prop1".to_owned(), "prop2".to_owned()]
}

#[test]
fn testGetPropertiesWithoutObjectClassResolver() {
    let object = StdClass::object(PhpArray::new());
    let object = object.as_object().unwrap();
    let mock = PropertyListMock::new("stdClass", context());

    let extractor = ObjectPropertyListExtractor::new(mock.clone(), None);
    assert_eq!(
        Some(properties()),
        extractor.get_properties(object, &context()).unwrap()
    );
    assert_eq!(1, mock.calls.load(Ordering::SeqCst));
}

#[test]
fn testGetPropertiesWithObjectClassResolver() {
    let object = StdClass::object(PhpArray::new());
    let expected = object.as_object().unwrap().clone();
    let class_resolver = Callback::object(move |arguments| {
        let argument = arguments[0].as_object().unwrap();
        assert!(Arc::ptr_eq(&expected, argument));
        Ok(Value::from("foo"))
    });
    let mock = PropertyListMock::new("foo", context());

    let extractor = ObjectPropertyListExtractor::new(mock.clone(), Some(class_resolver));
    assert_eq!(
        Some(properties()),
        extractor
            .get_properties(object.as_object().unwrap(), &context())
            .unwrap()
    );
    assert_eq!(1, mock.calls.load(Ordering::SeqCst));
}
