//! Port of Symfony\Component\HttpKernel\Tests\CacheWarmer\SerializeControllerResultCacheWarmerTest.php.
//!
//! Upstream: symfony/http-kernel Tests/CacheWarmer/SerializeControllerResultCacheWarmerTest.php

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyKind,
};
use php2rs_compatibility_tools::value::url::rawurlencode;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_kernel::controller::{Controller, ControllerResult};
use php2rs_rustfony_http_kernel::event::ControllerEvent;
use php2rs_rustfony_http_kernel::http_kernel::HttpKernelInterface;
use php2rs_rustfony_http_kernel::serialize_attribute::{self, Serialize};
use php2rs_rustfony_http_kernel::serialize_controller_result_attribute_listener::{
    SerializeControllerResultAttributeListener, TypeCache,
};
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface as _};
use rstest::rstest;
use symfony_bundle_test::VarDir;
use symfony_cache::cache_warmer::serialize_controller_result_cache_warmer::SerializeControllerResultCacheWarmer;
use symfony_cache::{NullAdapter, PhpArrayAdapter};
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_json_streamer::JsonStreamWriter;
use symfony_object_mapper::php::{self as php_classes, Body, UserClass};
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_type_info::{Type, TypeValue};

use crate::serialize_controller_result_listener_test::{
    kernel, on_view, streamed_content, type_resolver, unexpected, view_event_of,
};

const PRODUCT: &str = "Symfony\\Component\\HttpKernel\\Tests\\CacheWarmer\\StreamedProduct";
const CONTROLLER: &str = "Symfony\\Component\\HttpKernel\\Tests\\CacheWarmer\\StreamingController";
const CLASS_LEVEL: &str =
    "Symfony\\Component\\HttpKernel\\Tests\\CacheWarmer\\ClassLevelStreamingController";

/// The return types of `StreamingController`'s methods.
const METHODS: [(&str, Option<&str>); 5] = [
    ("list", Some("array")),
    ("mapped", Some("array")),
    ("serialized", Some(PRODUCT)),
    ("untyped", None),
    ("notAnnotated", Some(PRODUCT)),
];

/// Declares `StreamedProduct` and the return types of the controllers.
fn declare_classes() {
    static DECLARED: LazyLock<()> = LazyLock::new(|| {
        let mut product = ClassInfo::new(PRODUCT).method(
            MethodInfo::new("__construct").parameter(ParameterInfo::new("id").typed("int")),
        );
        product.properties = vec![PropertyInfo {
            class: PRODUCT.to_owned(),
            kind: PropertyKind::Readonly,
            ..PropertyInfo::new("id").typed("int")
        }];
        class_table::declare_with_source(
            product.clone(),
            ClassKind::Class,
            ClassSource {
                promoted_properties: vec!["id".to_owned()],
                ..ClassSource::default()
            },
        );
        php_classes::declare(
            UserClass::new(product)
                .promoted(&["id"])
                .body("__construct", Body::Statements(Vec::new())),
        );

        let controller =
            METHODS
                .iter()
                .fold(ClassInfo::new(CONTROLLER), |class, (name, return_type)| {
                    class.method(match return_type {
                        Some(return_type) => MethodInfo::new(name).returns(return_type),
                        None => MethodInfo::new(name),
                    })
                });
        class_table::declare_with_source(
            controller,
            ClassKind::Class,
            ClassSource {
                method_doc_comments: vec![(
                    "list".to_owned(),
                    "/**\n     * @return list<StreamedProduct>\n     */".to_owned(),
                )],
                ..ClassSource::default()
            },
        );
        class_table::declare_with_source(
            ClassInfo::new(CLASS_LEVEL)
                .method(MethodInfo::new("__invoke").returns(PRODUCT))
                .method(MethodInfo::new("serialized").returns(PRODUCT)),
            ClassKind::Class,
            ClassSource::default(),
        );
    });
    LazyLock::force(&DECLARED);
}

/// `#[Serialize(...$arguments)]`.
fn serialize(arguments: PhpArray) -> Vec<AttributeMetadata> {
    vec![AttributeMetadata {
        class: serialize_attribute::CLASS.to_owned(),
        arguments,
    }]
}

fn method(name: &str, attributes: Vec<AttributeMetadata>) -> MethodMetadata {
    MethodMetadata {
        attributes,
        ..MethodMetadata::public(name)
    }
}

/// `new SerializeControllerResultCacheWarmer([StreamingController::class,
/// ClassLevelStreamingController::class], $this->dir.'/types.php',
/// TypeResolver::create())`, warmed up: the file.
fn warm_up(dir: &VarDir) -> String {
    declare_classes();
    std::fs::create_dir_all(dir.path()).unwrap();

    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(CONTROLLER)
            .with_method(method("list", serialize(php_array!["stream" => true])))
            .with_method(method(
                "mapped",
                serialize(php_array!["map" => PRODUCT, "stream" => true]),
            ))
            .with_method(method("serialized", serialize(PhpArray::new())))
            .with_method(method("untyped", serialize(php_array!["stream" => true])))
            .with_method(method("notAnnotated", Vec::new())),
    );
    let mut class_level = ClassMetadata::class(CLASS_LEVEL)
        .with_method(method("__invoke", Vec::new()))
        .with_method(method("serialized", serialize(PhpArray::new())));
    class_level.attributes = serialize(php_array!["stream" => true]);
    registry.add_class(class_level);

    let file = format!("{}/types.php", dir.path());
    SerializeControllerResultCacheWarmer::new(
        Arc::new(registry),
        vec![CONTROLLER.to_owned(), CLASS_LEVEL.to_owned()],
        file.clone(),
        Some(type_resolver()),
    )
    .warm_up(&dir.path(), Some(&dir.path()))
    .unwrap();
    file
}

#[test]
fn testWarmUpResolvesTheReturnTypeOfTheControllersWhoseResultIsStreamedWithoutMapping() {
    let dir = VarDir::new();
    let pool = PhpArrayAdapter::new(warm_up(&dir), NullAdapter::new());
    let item = |method: &str| {
        pool.get_item(rawurlencode(method.as_bytes()).as_ref())
            .unwrap()
    };
    let type_of = |method: &str| {
        item(method)
            .get()
            .as_object()
            .and_then(|object| object.downcast_ref::<TypeValue>().cloned())
            .map(|type_| type_.0)
    };

    assert_eq!(
        Some(Type::list(Some(Type::object_of(PRODUCT))).unwrap()),
        type_of(&format!("{CONTROLLER}::list"))
    );
    assert_eq!(
        Some(Type::object_of(PRODUCT)),
        type_of(&format!("{CLASS_LEVEL}::__invoke"))
    );

    for method in ["mapped", "serialized", "untyped", "notAnnotated"] {
        assert!(
            !item(&format!("{CONTROLLER}::{method}")).is_hit(),
            "{method}"
        );
    }
    assert!(!item(&format!("{CLASS_LEVEL}::serialized")).is_hit());
}

/// `new StreamedProduct($id)`.
fn product(id: i64) -> Value {
    declare_classes();
    Value::Object(php_classes::new_instance(PRODUCT, &[Value::Int(id)]).unwrap())
}

#[rstest]
#[case::method(
    CONTROLLER,
    "list",
    "array",
    Value::Array(PhpArray::list([product(1)])),
    "[{\"id\":1}]"
)]
#[case::invokable(CLASS_LEVEL, "__invoke", PRODUCT, product(2), "{\"id\":2}")]
fn testTheListenerUsesTheWarmedUpType(
    #[case] class: &str,
    #[case] method: &str,
    #[case] return_type: &str,
    #[case] controller_result: Value,
    #[case] expected_content: &str,
) {
    let dir = VarDir::new();
    let file = warm_up(&dir);

    let mut reflection = MethodInfo::new(method).returns(return_type);
    class.clone_into(&mut reflection.class);
    let controller = Controller::new(|_| Ok(ControllerResult::Value(Value::Null)))
        .with_name(format!("{class}::{method}"))
        .with_reflection(reflection);
    let request = RequestHandle::new(Request::default());
    let view_event = view_event_of(
        controller_result,
        &request,
        ControllerEvent::new(
            kernel(),
            controller,
            request.clone(),
            Some(<dyn HttpKernelInterface>::MAIN_REQUEST),
        ),
    );

    let type_cache: Arc<dyn TypeCache> =
        Arc::new(PhpArrayAdapter::create(file, NullAdapter::new()));
    let listener = SerializeControllerResultAttributeListener::new(None)
        .with_stream_writer(Arc::new(JsonStreamWriter::create(Vec::new(), None)) as Arc<_>)
        .with_type_resolver(unexpected())
        .with_type_cache(type_cache);
    let attribute = Serialize {
        stream: true,
        ..Serialize::default()
    };

    assert_eq!(
        expected_content,
        streamed_content(&on_view(&listener, attribute.value(), view_event))
    );
}
