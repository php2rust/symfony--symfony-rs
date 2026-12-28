//! The classes `ApiAttributesTest.php` declares: the controllers of the
//! `ApiAttributesTest` test case as the program a kernel's controller
//! resolver finds (`symfony_http_kernel::program`), and the classes they
//! map and return (`QueryString`, `Filter`, `RequestBody`, `Product`,
//! `RequestBodyWithUploadedFile`).
//! Each class is declared in symfony-type-info's class table with its
//! promoted constructor, its validator attributes are declared to
//! symfony-validator, and the serializer creates its objects through
//! `symfony_serializer::php::register_class`; an object keeps its
//! property values in a [`PropertyStore`].
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ApiAttributesTest.php

use std::fmt;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::iteration::Generator;
use php2rs_compatibility_tools::value::reflection::{
    ClassInfo, MethodInfo, ParameterInfo, PropertyInfo, PropertyKind, PropertyStore, Visibility,
};
use php2rs_compatibility_tools::value::{
    Handle, Key, Object, PhpArray, PhpObject, PhpString, Thrown, Value, php_array,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry as DiRegistry};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_http_foundation::file_bag::uploaded_file;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::json_response::JsonResponse;
use symfony_http_foundation::request_object::RequestObject;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::{Controller, ControllerResult, Parameter, as_request};
use symfony_http_kernel::controller_resolver::{Class, ClassRegistry, Method};
use symfony_http_kernel::exception::{PhpClass, PhpException, Throwable};
use symfony_http_kernel::map_payload_attribute::{MapQueryString, MapRequestPayload};
use symfony_http_kernel::program::Program;
use symfony_http_kernel::serialize_attribute::Serialize;
use symfony_type_info::class_table::{self, ClassKind, ClassSource};
use symfony_validator::php::attribute::{self, Argument, Attribute, ClassAttributes};

/// The namespace of the test file.
const NAMESPACE: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\";

const ASSERT: &str = "Symfony\\Component\\Validator\\Constraints\\";

/// `$name::class` of a class of the test file.
fn class(name: &str) -> String {
    format!("{NAMESPACE}{name}")
}

/// A declared class.
struct Model {
    info: ClassInfo,
    promoted: Vec<String>,
    /// The default values of the properties.
    defaults: Vec<(String, Value)>,
}

/// `UploadedFile::class`.
const UPLOADED_FILE: &str = "Symfony\\Component\\HttpFoundation\\File\\UploadedFile";

/// An object of a declared class.
struct Declared {
    model: Arc<Model>,
    store: PropertyStore,
}

impl fmt::Debug for Declared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Declared")
            .field("class", &self.model.info.name)
            .field("properties", &self.store.to_array())
            .finish()
    }
}

impl PhpObject for Declared {
    fn class(&self) -> &str {
        &self.model.info.name
    }

    fn properties(&self) -> PhpArray {
        self.store.to_array()
    }

    fn property_store(&self) -> Option<&PropertyStore> {
        Some(&self.store)
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&self.model.info)
    }

    fn instance_of(&self, class: &str) -> bool {
        self.model.info.is_a(class)
    }

    fn methods(&self) -> Vec<String> {
        vec!["__construct".to_owned()]
    }

    /// `__construct()` assigns the promoted parameters.
    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        if !name.eq_ignore_ascii_case("__construct") {
            return None;
        }
        for (name, value) in self.model.promoted.iter().zip(arguments) {
            self.store.set(name, value.clone());
        }
        Some(Ok(Value::Null))
    }
}

/// `class $name { public function __construct(public readonly $ty $name,
/// ...) {} }`: each promoted parameter is (type, name, attributes).
fn declare_class(name: &str, parameters: Vec<(&str, &str, Vec<Attribute>)>) {
    let mut info = ClassInfo::new(&class(name));
    let mut constructor = MethodInfo::new("__construct");
    let mut attributes = ClassAttributes::default();
    let mut promoted = Vec::new();
    for (ty, parameter, parameter_attributes) in parameters {
        let mut property = PropertyInfo::new(parameter)
            .visibility(Visibility::Public)
            .typed(ty);
        property.kind = PropertyKind::Readonly;
        info.name.clone_into(&mut property.class);
        info = info.property(property);
        constructor = constructor.parameter(ParameterInfo::new(parameter).typed(ty));
        if !parameter_attributes.is_empty() {
            attributes
                .properties
                .push((parameter.to_owned(), parameter_attributes));
        }
        promoted.push(parameter.to_owned());
    }
    info = info.method(constructor);
    let model = Arc::new(Model {
        info,
        promoted,
        defaults: Vec::new(),
    });
    let source = ClassSource {
        promoted_properties: model.promoted.clone(),
        ..ClassSource::default()
    };
    class_table::declare_with_source(model.info.clone(), ClassKind::Class, source);
    attribute::declare(&model.info.name, attributes);
    // `class_exists()` of the object mapper
    let promoted: Vec<&str> = model.promoted.iter().map(String::as_str).collect();
    symfony_object_mapper::php::declare(
        symfony_object_mapper::php::UserClass::new(model.info.clone())
            .promoted(&promoted)
            .body(
                "__construct",
                symfony_object_mapper::php::Body::rust(|_, _| Ok(Value::Null)),
            ),
    );
    register(model);
}

/// Declares how the serializer creates the objects of `model`.
fn register(model: Arc<Model>) {
    let name = model.info.name.clone();
    symfony_serializer::php::register_class(
        &name,
        Arc::new(move || {
            let store = PropertyStore::new(&model.info);
            for (name, value) in &model.defaults {
                store.set(name, value.clone());
            }
            Arc::new(Declared {
                model: Arc::clone(&model),
                store,
            }) as Object
        }),
    );
}

/// `RequestBodyWithUploadedFile`: public properties with default values,
/// and no constructor.
fn declare_request_body_with_uploaded_file() {
    let mut info = ClassInfo::new(&class("RequestBodyWithUploadedFile"));
    let mut defaults = Vec::new();
    for (ty, name, default) in [
        ("string", "title", Value::from("")),
        (&*format!("?{UPLOADED_FILE}"), "image", Value::Null),
        ("array", "gallery", Value::Array(PhpArray::new())),
        ("mixed", "nickname", Value::Null),
    ] {
        let mut property = PropertyInfo::new(name)
            .visibility(Visibility::Public)
            .typed(ty);
        info.name.clone_into(&mut property.class);
        property.default = Some(default.clone());
        info = info.property(property);
        defaults.push((name.to_owned(), default));
    }
    let source = ClassSource {
        // `PhpDocExtractor` reads the use statements in the file.
        file_name: Some(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../upstream/symfony/framework-bundle/Tests/Functional/ApiAttributesTest.php"
            )
            .to_owned(),
        ),
        uses: vec![("UploadedFile".to_owned(), UPLOADED_FILE.to_owned())],
        property_doc_comments: vec![(
            "gallery".to_owned(),
            "/** @var list<UploadedFile> */".to_owned(),
        )],
        ..ClassSource::default()
    };
    class_table::declare_with_source(info.clone(), ClassKind::Class, source);
    let mut attributes = ClassAttributes::default();
    attributes.properties.push((
        "nickname".to_owned(),
        vec![constraint("Length").named("max", Argument::Value(Value::Int(3)))],
    ));
    attribute::declare(&info.name, attributes);
    register(Arc::new(Model {
        info,
        promoted: Vec::new(),
        defaults,
    }));
}

fn constraint(name: &str) -> Attribute {
    Attribute::new(&format!("{ASSERT}{name}"))
}

/// Declares the classes once.
pub fn declare() {
    static DECLARED: Once = Once::new();
    DECLARED.call_once(|| {
        declare_class(
            "QueryString",
            vec![(&class("Filter"), "filter", vec![constraint("Valid")])],
        );
        declare_class(
            "Filter",
            vec![
                ("string", "status", vec![]),
                (
                    "int",
                    "quantity",
                    vec![constraint("LessThan").named("value", Argument::Value(Value::Int(10)))],
                ),
            ],
        );
        declare_class(
            "RequestBody",
            vec![
                (
                    "string",
                    "comment",
                    vec![
                        constraint("NotBlank"),
                        constraint("Length").named("min", Argument::Value(Value::Int(10))),
                    ],
                ),
                ("bool", "approved", vec![]),
            ],
        );
        declare_class(
            "Product",
            vec![
                ("int", "id", vec![]),
                ("string", "name", vec![]),
                ("DateTimeImmutable", "createdAt", vec![]),
            ],
        );
        declare_class(
            "ProductSummary",
            vec![("int", "id", vec![]), ("string", "name", vec![])],
        );
        declare_request_body_with_uploaded_file();
        // `list()`'s `@return` tag, which the type resolver reads
        class_table::declare_with_source(
            ClassInfo::new(&class("WithSerializeAndStreamAttributesController")),
            ClassKind::Class,
            ClassSource {
                method_doc_comments: vec![(
                    "list".to_owned(),
                    "/**\n     * @return list<Product>\n     */".to_owned(),
                )],
                ..ClassSource::default()
            },
        );
    });
}

/// `new $name(...$arguments)` of a class of the test file.
fn new(name: &str, arguments: &[Value]) -> Value {
    declare();
    let object = symfony_serializer::php::new_instance_args(
        &class(name),
        &PhpArray::list(arguments.iter().cloned()),
    )
    .unwrap_or_else(|e| panic!("new {name}: {e:?}"));
    Value::Object(object)
}

/// `$object->$name` (`null` when unset or not an object).
fn get(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|o| o.property_store())
        .and_then(|s| s.get(name))
        .unwrap_or(Value::Null)
}

fn response(
    result: Result<Response, symfony_http_foundation::exception::Error>,
) -> Result<ControllerResult, Throwable> {
    let response = result.map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(response)))
}

/// `new JsonResponse($data)`.
fn json(data: PhpArray) -> Result<ControllerResult, Throwable> {
    let response = JsonResponse::new(Value::Array(data), 200, Vec::<(&str, &str)>::new(), false)
        .map_err(|e| Arc::new(e) as Throwable)?;
    Ok(ControllerResult::Response(Handle::new(Response::from(
        response,
    ))))
}

/// `new Response($content, $status)`.
fn plain(content: &str, status: i64) -> Result<ControllerResult, Throwable> {
    response(Response::new(
        Some(PhpString::from(content)),
        status,
        ResponseHeaderBag::empty(),
    ))
}

/// The request an argument holds.
fn request_of(value: &Value) -> Option<RequestHandle> {
    as_request(value).or_else(|| RequestObject::handle(value))
}

/// `"$value"` of a scalar.
fn string(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// The query string controllers: `['filter' => ['status' => ...,
/// 'quantity' => ...]]` of the query (a 204 for the nullable one without).
fn query_string_action(
    nullable: bool,
) -> impl Fn(&Value, &[Value]) -> Result<ControllerResult, Throwable> {
    move |_, arguments| {
        let query = arguments.first().cloned().unwrap_or_default();
        if nullable && query.is_null() {
            return plain("", 204);
        }
        let filter = get(&query, "filter");
        json(php_array![
            "filter" => php_array![
                "status" => get(&filter, "status"),
                "quantity" => get(&filter, "quantity"),
            ],
        ])
    }
}

/// The request payload controllers: the body as JSON when the request
/// prefers it, else as XML (a 204 for the nullable one without body).
fn request_action(
    nullable: bool,
    body_position: usize,
) -> impl Fn(&Value, &[Value]) -> Result<ControllerResult, Throwable> {
    move |_, arguments| {
        let body = arguments.get(body_position).cloned().unwrap_or_default();
        let request = arguments
            .get(1 - body_position)
            .and_then(request_of)
            .ok_or_else(|| {
                PhpException::new(PhpClass::TypeError, "no request".to_owned()).throwable()
            })?;
        let format = request
            .with_mut(|r| r.get_preferred_format(Some("json")))
            .map_err(|e| Arc::new(e) as Throwable)?;
        if format.is_some_and(|f| f.as_bytes() == b"json") {
            if nullable && body.is_null() {
                return plain("", 204);
            }
            return json(php_array![
                "comment" => get(&body, "comment"),
                "approved" => get(&body, "approved"),
            ]);
        }
        plain(
            &format!(
                "<response>\n    <comment>{}</comment>\n    <approved>{}</approved>\n</response>",
                string(&get(&body, "comment")),
                string(&get(&body, "approved")),
            ),
            200,
        )
    }
}

/// `WithMapRequestWithUploadedFilesController::__invoke()`: the title and
/// the client's names of the files.
fn uploaded_files_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    let body = arguments.first().cloned().unwrap_or_default();
    let name = |file: &Value| {
        uploaded_file(file).map_or(Value::Null, |f| {
            Value::String(f.get_client_original_name().clone())
        })
    };
    let gallery = get(&body, "gallery");
    let gallery = gallery.as_array().cloned().unwrap_or_default();
    json(php_array![
        "title" => get(&body, "title"),
        "image" => name(&get(&body, "image")),
        "gallery" => Value::Array(PhpArray::list(gallery.values().map(name))),
    ])
}

/// `new Product($id, $name, new \DateTimeImmutable($createdAt))`.
fn product(id: i64, name: &str, created_at: &str) -> Result<Value, Throwable> {
    let created_at = DateTimeImmutable::new(created_at, None)
        .map_err(|e| PhpException::new(PhpClass::Exception, format!("{e:?}")).throwable())?;
    Ok(new(
        "Product",
        &[
            Value::Int(id),
            Value::from(name),
            Value::new_object(created_at),
        ],
    ))
}

fn laptop() -> Result<Value, Throwable> {
    product(101, "Laptop", "2021-12-31T12:34:56+00:00")
}

/// An action that returns a `Product`.
fn product_action(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    laptop().map(ControllerResult::Value)
}

/// An action that yields two `Product`s.
fn products_action(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    let products = [
        laptop()?,
        product(102, "Phone", "2022-01-31T12:34:56+00:00")?,
    ];
    let pairs = products
        .into_iter()
        .zip(0..)
        .map(|(product, key)| Ok((Value::Int(key), product)));
    Ok(ControllerResult::Value(Generator::object(pairs)))
}

/// `WithMapRequestPayloadAndSerializeAttributesController::__invoke()`:
/// the `Product` it gets.
#[expect(clippy::unnecessary_wraps, reason = "an action")]
fn same_product_action(_: &Value, arguments: &[Value]) -> Result<ControllerResult, Throwable> {
    Ok(ControllerResult::Value(
        arguments.first().cloned().unwrap_or_default(),
    ))
}

/// `WithVoidReturnTypeController::__invoke()`: nothing.
#[expect(clippy::unnecessary_wraps, reason = "an action")]
fn void_action(_: &Value, _: &[Value]) -> Result<ControllerResult, Throwable> {
    Ok(ControllerResult::Value(Value::Null))
}

/// `#[Serialize(map: ProductSummary::class, stream: $stream)]`.
fn serialize_summary(stream: bool) -> Value {
    Serialize {
        map: Some(class("ProductSummary")),
        stream,
        ..Serialize::default()
    }
    .value()
}

/// `WithSerializeAndStreamAttributesController`, whose three actions have
/// a declared return type.
fn declare_stream_controller(classes: &mut ClassRegistry) {
    let class_name = class("WithSerializeAndStreamAttributesController");
    let streamed = |code| {
        Serialize {
            code,
            stream: true,
            ..Serialize::default()
        }
        .value()
    };
    let method = |name: &str, attribute: Value, return_type: &str| {
        let mut reflection = MethodInfo::new(name).returns(return_type);
        reflection.class.clone_from(&class_name);
        let message =
            format!("Non-static method {class_name}::{name}() cannot be called statically");
        Controller::new(move |_| {
            Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
        })
        .with_name(format!("{class_name}::{name}"))
        .with_attributes(vec![attribute])
        .with_reflection(reflection)
    };
    let show = method("show", streamed(201), &class("Product"));
    let list = method("list", streamed(200), "iterable");
    let mapped = method("mapped", serialize_summary(true), "iterable");
    let declared = Class::new(&class_name)
        .with_method(Method::new("show", show).with_this(product_action))
        .with_method(Method::new("list", list).with_this(products_action))
        .with_method(Method::new("mapped", mapped).with_this(products_action));
    if let Err(error) = classes.declare_class(declared) {
        panic!("{class_name}: {error:?}");
    }
}

/// The invokable controller class `name` with the parameters and
/// attributes of its `__invoke()`.
fn controller(
    classes: &mut ClassRegistry,
    name: &str,
    parameters: Vec<Parameter>,
    attributes: Vec<Value>,
    invoke: impl Fn(&Value, &[Value]) -> Result<ControllerResult, Throwable> + Send + Sync + 'static,
) {
    let class = class(name);
    let method = format!("{class}::__invoke");
    let message = format!("Non-static method {method}() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(&method)
    .with_parameters(parameters)
    .with_attributes(attributes);
    if let Err(error) = classes.declare_class(
        Class::new(&class).with_method(Method::new("__invoke", unbound).with_this(invoke)),
    ) {
        panic!("{name}: {error:?}");
    }
}

/// The controller names.
const CONTROLLERS: [&str; 13] = [
    "WithMapQueryStringToNullableAttributeController",
    "WithMapQueryStringToAttributeWithDefaultValueController",
    "WithMapQueryStringToNonNullableAttributeWithoutDefaultValueController",
    "WithMapRequestToNullableAttributeController",
    "WithMapRequestToAttributeWithDefaultValueController",
    "WithMapRequestToNonNullableAttributeWithoutDefaultValueController",
    "WithSerializeAttributeController",
    "WithMapRequestWithUploadedFilesController",
    "WithSerializeAndMapAttributeController",
    "WithSerializeAndMapAttributeOnGeneratorController",
    "WithMapRequestPayloadAndSerializeAttributesController",
    "WithVoidReturnTypeController",
    "WithSerializeAndStreamAttributesController",
];

/// The controllers that map, stream or return nothing.
fn declare_serialize_controllers(classes: &mut ClassRegistry) {
    controller(
        classes,
        CONTROLLERS[8],
        vec![],
        vec![serialize_summary(false)],
        product_action,
    );
    controller(
        classes,
        CONTROLLERS[9],
        vec![],
        vec![serialize_summary(false)],
        products_action,
    );
    controller(
        classes,
        CONTROLLERS[10],
        vec![
            Parameter::new("product")
                .typed(class("Product"))
                .with_attributes([MapRequestPayload::default().object()]),
        ],
        vec![Serialize::default().value()],
        same_product_action,
    );
    let class = class(CONTROLLERS[11]);
    let message = format!("Non-static method {class}::__invoke() cannot be called statically");
    let unbound = Controller::new(move |_| {
        Err(PhpException::new(PhpClass::Error, message.clone()).throwable())
    })
    .with_name(format!("{class}::__invoke"))
    .returning_void();
    if let Err(error) = classes.declare_class(
        Class::new(&class).with_method(Method::new("__invoke", unbound).with_this(void_action)),
    ) {
        panic!("{class}: {error:?}");
    }
    declare_stream_controller(classes);
}

/// The program the controllers are.
pub fn api_attributes_program() -> Program {
    declare();
    let query_string = class("QueryString");
    let request_body = class("RequestBody");
    let request = "Symfony\\Component\\HttpFoundation\\Request";
    let map_query_string = || {
        Parameter::new("query")
            .typed(&query_string)
            .with_attributes([MapQueryString::default().object()])
    };
    let map_request = || {
        Parameter::new("body")
            .typed(&request_body)
            .with_attributes([MapRequestPayload::default().object()])
    };
    let mut classes = ClassRegistry::new();
    controller(
        &mut classes,
        CONTROLLERS[0],
        vec![map_query_string().nullable()],
        vec![],
        query_string_action(true),
    );
    controller(
        &mut classes,
        CONTROLLERS[1],
        vec![map_query_string().with_default(new(
            "QueryString",
            &[new("Filter", &[Value::from("approved"), Value::Int(5)])],
        ))],
        vec![],
        query_string_action(false),
    );
    controller(
        &mut classes,
        CONTROLLERS[2],
        vec![map_query_string()],
        vec![],
        query_string_action(false),
    );
    controller(
        &mut classes,
        CONTROLLERS[3],
        vec![
            map_request().nullable(),
            Parameter::new("request").typed(request),
        ],
        vec![],
        request_action(true, 0),
    );
    controller(
        &mut classes,
        CONTROLLERS[4],
        vec![
            Parameter::new("request").typed(request),
            map_request().with_default(new(
                "RequestBody",
                &[Value::from("Hello everyone!"), Value::Bool(false)],
            )),
        ],
        vec![],
        request_action(false, 1),
    );
    controller(
        &mut classes,
        CONTROLLERS[5],
        vec![Parameter::new("request").typed(request), map_request()],
        vec![],
        request_action(false, 1),
    );
    let mut context = PhpArray::new();
    context.insert(Key::from("datetime_format"), Value::from("d.m.Y H:i:s"));
    controller(
        &mut classes,
        CONTROLLERS[6],
        vec![],
        vec![
            Serialize {
                code: 201,
                headers: php_array!["X-Custom-Header" => "abc"],
                context,
                ..Serialize::default()
            }
            .value(),
        ],
        product_action,
    );
    controller(
        &mut classes,
        CONTROLLERS[7],
        vec![
            Parameter::new("body")
                .typed(class("RequestBodyWithUploadedFile"))
                .with_attributes([MapRequestPayload::default().object()]),
        ],
        vec![],
        uploaded_files_action,
    );
    declare_serialize_controllers(&mut classes);
    Program::new(classes, Registry::default())
}

/// The container's constructors of the controllers.
pub fn register_services(registry: &mut DiRegistry) {
    for name in CONTROLLERS {
        let class = class(name);
        registry.add_implementation(
            ClassMetadata::class(&class)
                .with_constructor(move |_| Ok(ServiceObject::new(&class).into_value())),
        );
    }
}
