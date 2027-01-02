//! Port of Symfony\Component\ErrorHandler\Tests\ErrorRenderer\SerializerErrorRendererTest.php.
//!
//! `SerializerErrorRenderer` is ported in this crate (it needs
//! symfony-serializer and http-kernel's service objects); a closure for
//! `$format` is a `Format::Callable`. The service constructors are
//! checked too.
//!
//! Upstream: symfony/error-handler Tests/ErrorRenderer/SerializerErrorRendererTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use php2rs_rustfony_framework_bundle::serializer_error_renderer::{
    CLASS, Format, SerializerErrorRenderer,
};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::Implementation;
use symfony_error_handler::error_renderer::html_error_renderer::Debug;
use symfony_error_handler::{ErrorRendererInterface, FlattenException};
use symfony_http_kernel::exception::{HttpArgs, HttpException};
use symfony_http_kernel::services::ErrorRendererObject;
use symfony_http_kernel::throwable_object::ErrorView;
use symfony_serializer::component_object::ComponentObject;
use symfony_serializer::encoder::JsonEncoder;
use symfony_serializer::encoder::xml_encoder::XmlEncoder;
use symfony_serializer::normalizer::{
    NormalizerInterface, ProblemNormalizer, SupportedTypes, SupportedTypesInterface,
};
use symfony_serializer::serializer::Serializer;
use symfony_serializer::{Component, Context, SerializerComponent};
use symfony_twig_bridge::error_renderer::TwigErrorRenderer;
use symfony_twig_bridge::service::{EnvironmentObject, FilesystemLoaderObject};

fn as_string(renderer: &SerializerErrorRenderer, exception: &Thrown) -> String {
    let flatten = renderer.render(exception).unwrap();
    flatten.get_as_string().to_string_lossy().into_owned()
}

#[test]
fn testDefaultContent() {
    let serializer = Serializer::new(Vec::new(), Vec::new(), PhpArray::new()).unwrap();
    let error_renderer = SerializerErrorRenderer::new(
        serializer as Component,
        Format::Fixed("html".to_owned()),
        None,
        symfony_error_handler::error_renderer::html_error_renderer::Debug::Bool(false),
    );

    assert!(
        as_string(&error_renderer, &Thrown::new("RuntimeException", "", 0))
            .contains("<h2>The server returned a \"500 Internal Server Error\".</h2>")
    );
}

#[test]
fn testSerializerContent() {
    let exception = Thrown::new("RuntimeException", "Foo", 0);
    let serializer = Serializer::new(
        vec![Arc::new(ProblemNormalizer::new(false, PhpArray::new(), None)) as Component],
        vec![Arc::new(JsonEncoder::default()) as Component],
        PhpArray::new(),
    )
    .unwrap();
    let error_renderer = SerializerErrorRenderer::new(
        serializer as Component,
        Format::Callable(Arc::new(|_| Ok("json".to_owned()))),
        None,
        symfony_error_handler::error_renderer::html_error_renderer::Debug::Bool(false),
    );

    assert_eq!(
        (
            PROBLEM.to_owned(),
            Some(Value::from("application/problem+json"))
        ),
        rendered(&error_renderer, &exception)
    );
}

/// The problem document of a `RuntimeException`.
const PROBLEM: &str = "{\"type\":\"https:\\/\\/tools.ietf.org\\/html\\/rfc2616#section-10\",\"title\":\"An error occurred\",\"status\":500,\"detail\":\"Internal Server Error\"}";

/// The text and the `Content-Type` header.
fn rendered(renderer: &SerializerErrorRenderer, exception: &Thrown) -> (String, Option<Value>) {
    let flatten = renderer.render(exception).unwrap();
    (
        flatten.get_as_string().to_string_lossy().into_owned(),
        flatten
            .get_headers()
            .get(&Key::from("Content-Type"))
            .cloned(),
    )
}

/// `new SerializerErrorRenderer(new Serializer($normalizers,
/// [$encoder]), $format)`.
fn renderer(
    normalizers: Vec<Component>,
    encoder: Component,
    format: &str,
) -> SerializerErrorRenderer {
    SerializerErrorRenderer::new(
        Serializer::new(normalizers, vec![encoder], PhpArray::new()).unwrap() as Component,
        Format::Fixed(format.to_owned()),
        None,
        symfony_error_handler::error_renderer::html_error_renderer::Debug::Bool(false),
    )
}

fn problem_normalizer() -> Component {
    Arc::new(ProblemNormalizer::new(false, PhpArray::new(), None))
}

#[test]
fn testProblemFormatIsRenderedAsJson() {
    let error_renderer = renderer(
        vec![problem_normalizer()],
        Arc::new(JsonEncoder::default()),
        "problem",
    );

    assert_eq!(
        (
            PROBLEM.to_owned(),
            Some(Value::from("application/problem+json"))
        ),
        rendered(&error_renderer, &Thrown::new("RuntimeException", "Foo", 0))
    );
}

/// The normalizer that gives the message only.
#[derive(Debug)]
struct MessageNormalizer;

impl SupportedTypesInterface for MessageNormalizer {
    fn get_supported_types(&self, _: Option<&str>) -> SupportedTypes {
        vec![(FlattenException::CLASS.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for MessageNormalizer {
    fn normalize(
        &self,
        data: &Value,
        _: Option<&str>,
        _: &Context,
    ) -> symfony_serializer::Result<Value> {
        let message = data
            .as_object()
            .and_then(|object| object.downcast_ref::<FlattenException>())
            .map_or(Value::Null, |e| Value::String(e.get_message().clone()));
        Ok(Value::Array(php_array!["message" => message]))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _: Option<&str>,
        _: &Context,
    ) -> symfony_serializer::Result<bool> {
        Ok(data
            .as_object()
            .is_some_and(|object| object.instance_of(FlattenException::CLASS)))
    }
}

impl SerializerComponent for MessageNormalizer {
    fn debug_type(&self) -> String {
        "NormalizerInterface@anonymous".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }
}

#[test]
fn testCustomNormalizerKeepsJsonContentType() {
    let error_renderer = renderer(
        vec![Arc::new(MessageNormalizer), problem_normalizer()],
        Arc::new(JsonEncoder::default()),
        "json",
    );

    assert_eq!(
        (
            "{\"message\":\"Foo\"}".to_owned(),
            Some(Value::from("application/json"))
        ),
        rendered(&error_renderer, &Thrown::new("RuntimeException", "Foo", 0))
    );
}

#[test]
fn testXmlContentType() {
    let error_renderer = renderer(
        vec![problem_normalizer()],
        Arc::new(XmlEncoder::default()),
        "xml",
    );

    let (text, content_type) =
        rendered(&error_renderer, &Thrown::new("RuntimeException", "Foo", 0));
    assert!(text.contains("<response><type>"), "{text}");
    assert_eq!(Some(Value::from("text/xml")), content_type);
}

/// `provideVaryHeaders()`.
#[rstest]
#[case("json", PhpArray::new(), "Accept")]
#[case("json", php_array!["Vary" => "X-Tenant"], "X-Tenant, Accept")]
#[case("json", php_array!["vary" => "X-Tenant"], "X-Tenant, Accept")]
#[case("html", php_array!["vary" => "X-Tenant"], "X-Tenant, Accept")]
#[case(
    "json",
    php_array!["Vary" => php_array!["Origin", "Accept-Encoding"]],
    "Origin, Accept-Encoding, Accept"
)]
#[case("json", php_array!["Vary" => "Origin, Accept"], "Origin, Accept")]
#[case("json", php_array!["Vary" => "accept"], "accept")]
#[case("json", php_array!["Vary" => "*"], "*")]
#[case("json", php_array!["Vary" => ""], "Accept")]
fn testVaryHeaderKeepsAcceptWhenTheExceptionSetsOne(
    #[case] format: &str,
    #[case] headers: PhpArray,
    #[case] expected: &str,
) {
    // new NotFoundHttpException('', null, 0, $headers)
    let exception = Thrown::new(
        "Symfony\\Component\\HttpKernel\\Exception\\NotFoundHttpException",
        "",
        0,
    )
    .with_property("statusCode", Value::Int(404))
    .with_property("headers", Value::Array(headers));
    let serializer = Serializer::new(
        vec![Arc::new(ProblemNormalizer::new(false, PhpArray::new(), None)) as Component],
        vec![Arc::new(JsonEncoder::default()) as Component],
        PhpArray::new(),
    )
    .unwrap();
    let error_renderer = SerializerErrorRenderer::new(
        serializer as Component,
        Format::Fixed(format.to_owned()),
        None,
        symfony_error_handler::error_renderer::html_error_renderer::Debug::Bool(false),
    );

    let flatten = error_renderer.render(&exception).unwrap();

    let vary: Vec<_> = flatten
        .get_headers()
        .iter()
        .filter(|(name, _)| name.bytes().eq_ignore_ascii_case(b"vary"))
        .map(|(_, value)| value.clone())
        .collect();
    assert_eq!(vec![Value::from(expected)], vary);
}

fn call(implementation: Option<&Implementation>, arguments: &PhpArray) -> Value {
    implementation
        .expect("an implementation")
        .call(arguments)
        .unwrap()
}

#[test]
fn the_service_constructor_takes_the_preferred_format_closure_and_a_json_header() {
    use symfony_http_foundation::request::Request;
    use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
    use symfony_http_foundation::request_stack_object::RequestStackObject;

    let registry = php2rs_rustfony_framework_bundle::run_time_classes();
    let class = registry.class(CLASS).unwrap();
    let stack = RequestStack::default();
    let mut request = Request::create("/").unwrap();
    request.set_request_format(Some(PhpString::from("json")));
    stack.push(RequestHandle::new(request));
    let get_preferred_format = class
        .methods
        .iter()
        .find(|m| m.name == "getPreferredFormat")
        .and_then(|m| m.implementation.as_ref());
    let format = call(
        get_preferred_format,
        &php_array![RequestStackObject::value(stack)],
    );
    let serializer = Serializer::new(
        vec![Arc::new(ProblemNormalizer::new(false, PhpArray::new(), None)) as Component],
        vec![Arc::new(JsonEncoder::default()) as Component],
        PhpArray::new(),
    )
    .unwrap();
    let renderer = call(
        class.constructor.as_ref(),
        &php_array![
            ComponentObject::value(serializer as Component),
            format,
            Value::Null,
            true
        ],
    );
    let renderer = ErrorRendererObject::of(&renderer).unwrap();

    let flatten = renderer
        .render(&Thrown::new("RuntimeException", "Foo", 0))
        .unwrap();
    let headers = flatten.get_headers();
    assert_eq!(
        Some(&Value::from("application/problem+json")),
        headers.get(&"Content-Type".into())
    );
    assert_eq!(Some(&Value::from("Accept")), headers.get(&"Vary".into()));
    assert_eq!(
        Some(&Value::from("Foo")),
        headers.get(&"X-Debug-Exception".into())
    );
    assert!(flatten.get_as_string().as_bytes().starts_with(b"{\"type\""));
}

/// `serializer.php`'s `error_handler.error_renderer.serializer`: its
/// fallback is an inline lazy `Closure::fromCallable()` adapter of
/// `error_renderer.default`, which renders when the format has no encoder.
#[test]
fn the_lazy_fallback_adapter_renders_through_the_default_renderer() {
    use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};
    use symfony_http_kernel::services::{ERROR_RENDERER_INTERFACE, HTML_ERROR_RENDERER};

    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(
        php2rs_rustfony_framework_bundle::run_time_classes(),
    ));
    builder
        .register("error_renderer.default", Some(HTML_ERROR_RENDERER))
        .unwrap()
        .set_arguments(php_array![false]);
    builder
        .register(
            "serializer",
            Some("Symfony\\Component\\Serializer\\Serializer"),
        )
        .unwrap();
    let fallback = Definition::new(Some(ERROR_RENDERER_INTERFACE), PhpArray::new());
    fallback
        .set_factory(php_array!["Closure", "fromCallable"])
        .set_lazy(true)
        .set_arguments(php_array![php_array![
            Reference::new("error_renderer.default"),
            "render"
        ]]);
    builder
        .register("error_renderer.serializer", Some(CLASS))
        .unwrap()
        .set_public(true)
        .set_arguments(php_array![
            Reference::new("serializer"),
            "xml",
            fallback.to_value(),
            false
        ]);
    builder.compile(false).unwrap();
    let shared = Arc::new(std::sync::Mutex::new(builder));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));

    let renderer = shared
        .lock()
        .unwrap()
        .get("error_renderer.serializer", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let renderer = ErrorRendererObject::of(&renderer).unwrap();
    let flatten = renderer
        .render(&Thrown::new("RuntimeException", "Foo", 0))
        .unwrap();
    assert!(
        flatten
            .get_as_string()
            .to_string_lossy()
            .contains("<h2>The server returned a \"500 Internal Server Error\".</h2>")
    );
}

/// `TwigErrorRendererTest::testCustomErrorTemplateIsHtmlWhenTheSerializerDoesNotSupportTheRequestedFormat`
/// of symfony/twig-bridge, with the template in a file.
#[test]
fn testCustomErrorTemplateIsHtmlWhenTheSerializerDoesNotSupportTheRequestedFormat() {
    let root = std::env::temp_dir().join(format!("sf-css-error-{}", std::process::id()));
    std::fs::create_dir_all(root.join("Exception")).unwrap();
    std::fs::write(
        root.join("Exception/error.html.twig"),
        "<h1>Page Not Found</h1>",
    )
    .unwrap();
    let loader = Value::new_object(FilesystemLoaderObject::new(Vec::new(), None).unwrap());
    let path = Value::from(root.to_string_lossy().as_ref());
    let add_path = loader.as_object().unwrap();
    add_path
        .call_method("addPath", &[path, Value::from("Twig")])
        .unwrap()
        .unwrap();
    let twig = EnvironmentObject::new(loader, PhpArray::new());
    twig.with_environment(|environment| {
        environment.interpret_templates(true);
        Ok(())
    })
    .unwrap();
    let serializer = Serializer::new(
        vec![Arc::new(ProblemNormalizer::new(false, PhpArray::new(), None)) as Component],
        vec![Arc::new(JsonEncoder::default()) as Component],
        PhpArray::new(),
    )
    .unwrap();
    let error_renderer = SerializerErrorRenderer::new(
        serializer as Component,
        Format::Fixed("css".to_owned()),
        Some(Arc::new(TwigErrorRenderer::new(
            twig,
            None,
            Debug::Bool(false),
        ))),
        Debug::Bool(false),
    );

    let exception = error_renderer
        .render(&ErrorView(&HttpException::not_found(HttpArgs::default())))
        .unwrap();

    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        PhpString::from("<h1>Page Not Found</h1>"),
        exception.get_as_string()
    );
    assert_eq!(
        Some(&Value::from("text/html; charset=UTF-8")),
        exception.get_headers().get(&Key::from("Content-Type"))
    );
}
