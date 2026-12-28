//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\DataCollectorTest.php,
//! with its fixtures `CloneVarDataCollector` and `WithPublicObjectProperty`.
//!
//! The `...AsReference...` tests assign a PHP reference, and the
//! `...InDestruct` ones need `__destruct()`; neither exists here.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/DataCollectorTest.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{ClassInfo, PropertyInfo, PropertyStore};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, PhpString, Value};
use php2rs_rustfony_http_kernel::data_collector::{DataCollector, DataCollectorInterface};
use php2rs_rustfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use php2rs_rustfony_http_kernel::throwable_object::throwable_value;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_var_dumper::{Data, VarCloner};

/// `CloneVarDataCollector`.
struct CloneVarDataCollector {
    base: DataCollector,
    var_to_clone: Value,
}

impl CloneVarDataCollector {
    fn new(var_to_clone: Value) -> Self {
        Self {
            base: DataCollector::new(),
            var_to_clone,
        }
    }

    fn get_data(&self) -> Data {
        Data::from_value(&self.base.data).unwrap().clone()
    }
}

impl DataCollectorInterface for CloneVarDataCollector {
    fn collect(
        &mut self,
        _request: &Request,
        _response: &Response,
        _exception: Option<&Throwable>,
    ) {
        let var = self.var_to_clone.clone();
        self.base.data = self.base.clone_var(&var).to_value();
    }

    fn get_name(&self) -> String {
        "clone_var".to_owned()
    }

    fn reset(&mut self) {
        self.base.reset();
    }
}

/// `WithPublicObjectProperty`.
#[derive(Debug)]
struct WithPublicObjectProperty(PropertyStore);

impl WithPublicObjectProperty {
    fn info() -> &'static ClassInfo {
        static INFO: LazyLock<ClassInfo> = LazyLock::new(|| {
            ClassInfo::new("Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\WithPublicObjectProperty")
                .property(
                    PropertyInfo::new("parent")
                        .typed("?Symfony\\Component\\HttpKernel\\Tests\\Fixtures\\WithPublicObjectProperty")
                        .default_value(Value::Null),
                )
        });
        &INFO
    }

    fn new() -> Arc<Self> {
        Arc::new(Self(PropertyStore::new(Self::info())))
    }
}

impl PhpObject for WithPublicObjectProperty {
    fn class(&self) -> &str {
        &Self::info().name
    }

    fn properties(&self) -> PhpArray {
        self.0.to_array()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(Self::info())
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.0)
    }
}

fn collect(c: &mut CloneVarDataCollector) {
    let response = Response::new(None::<PhpString>, 200, ResponseHeaderBag::empty()).unwrap();
    c.collect(&Request::default(), &response, None);
}

#[test]
fn testCloneVarStringWithScheme() {
    let mut c = CloneVarDataCollector::new(Value::from("scheme://foo"));
    collect(&mut c);
    let mut cloner = VarCloner::default();

    assert_eq!(
        cloner.clone_var_filtered(&Value::from("scheme://foo"), 0),
        c.get_data()
    );
}

#[test]
fn testCloneVarExistingFilePath() {
    let file =
        std::env::temp_dir().join(format!("clone_var_data_collector_{}", std::process::id()));
    std::fs::write(&file, b"").unwrap();
    let file_path = file.to_string_lossy().into_owned();
    let mut c = CloneVarDataCollector::new(Value::Array(PhpArray::list([Value::from(
        file_path.as_str(),
    )])));
    collect(&mut c);

    assert!(
        c.get_data()
            .get(&Key::Int(0))
            .identical(&Value::String(PhpString::from(file_path.as_str())))
    );
    std::fs::remove_file(file).unwrap();
}

#[test]
fn testClassPublicObjectProperty() {
    let parent = WithPublicObjectProperty::new();
    let child = WithPublicObjectProperty::new();
    child.0.set("parent", Value::Object(parent));

    let mut c = CloneVarDataCollector::new(Value::Object(child));
    collect(&mut c);

    assert!(!matches!(
        c.get_data().get(&Key::from("parent")),
        Value::Null
    ));
}

#[test]
fn testCloneVarKeepsPreviousExceptions() {
    let logic = PhpException::new(PhpClass::LogicException, "baz").throwable();
    let type_error = PhpException::new(PhpClass::TypeError, "bar")
        .with_previous(logic)
        .throwable();
    let exception = PhpException::new(PhpClass::RuntimeException, "foo")
        .with_previous(type_error)
        .throwable();
    let parent = WithPublicObjectProperty::new();
    parent
        .0
        .set("parent", Value::Object(WithPublicObjectProperty::new()));
    let object = WithPublicObjectProperty::new();
    object.0.set("parent", Value::Object(parent));

    let mut c = CloneVarDataCollector::new(Value::Array(PhpArray::list([
        throwable_value(&exception),
        Value::Object(object),
    ])));
    collect(&mut c);

    let data = c.get_data();
    let seek = |data: &Data, key: &[u8]| {
        data.seek(&Key::from_bytes(key))
            .unwrap_or_else(|| panic!("no {}", String::from_utf8_lossy(key)))
    };
    let exception = data.seek(&Key::Int(0)).unwrap();
    let previous = seek(&exception, b"\0Exception\0previous");

    assert_eq!(Value::from("bar"), previous.get(&Key::from("message")));
    assert_eq!(
        Value::from("baz"),
        seek(&previous, b"\0Error\0previous").get(&Key::from("message"))
    );
    let object = data.seek(&Key::Int(1)).unwrap();
    assert!(!seek(&object, b"parent").isset(&Key::from("parent")));
}
