//! Port of Symfony\Bundle\FrameworkBundle\Tests\Controller\AbstractControllerTest.php,
//! of ControllerHelperTest.php (the same tests, run on a `ControllerHelper`)
//! and of TestAbstractController.php (the controller of the tests, which
//! checks the services of its container against
//! `getSubscribedServices()`).
//!
//! Each test runs for both controllers (`#[values]`). PHPUnit mocks are
//! Rust implementations of the interfaces (the HTTP kernel, the token
//! storage, the authorization checker, the CSRF token manager), or
//! service objects whose methods count their calls (the router, the
//! serializer, Twig, the form factory, forms). Where the test builds a
//! real `Twig\Environment`, a `Form` or a `FormView`, a service object of
//! that class stands in: the controller only calls their methods by name.
//!
//! Upstream: symfony/framework-bundle Tests/Controller/AbstractControllerTest.php Tests/Controller/ControllerHelperTest.php Tests/Controller/TestAbstractController.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use php2rs_rustfony_framework_bundle::controller::abstract_controller::ABSOLUTE_PATH;
use php2rs_rustfony_framework_bundle::controller::{AbstractController, ControllerHelper, Error};
use rstest::rstest;
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::container_interface::{ContainerInterface, InvalidBehavior};
use symfony_dependency_injection::parameter_bag::ParameterBag;
use symfony_dependency_injection::parameter_bag::container_bag_object::ContainerBagObject;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dependency_injection::{ErrorKind, Result as DiResult};
use symfony_http_foundation::binary_file_response::FileArgument;
use symfony_http_foundation::exception::Class as HttpClass;
use symfony_http_foundation::file::File;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::header_utils::{DISPOSITION_ATTACHMENT, DISPOSITION_INLINE};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session::Session;
use symfony_http_foundation::session::flash::flash_bag::FlashBag;
use symfony_http_foundation::session::flash::flash_bag_interface::FlashBagInterface;
use symfony_http_foundation::session::storage::mock_array_session_storage::MockArraySessionStorage;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{HttpClass as KernelHttpClass, Throwable};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::HttpKernelObject;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::authentication::token::storage::TokenStorageInterface;
use symfony_security_core::authentication::token::storage::token_storage::TokenStorageObject;
use symfony_security_core::authentication::token::username_password_token::UsernamePasswordToken;
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationCheckerInterface, AuthorizationCheckerObject,
};
use symfony_security_core::authorization::voter::voter_interface::{ACCESS_DENIED, Vote};
use symfony_security_core::exception::Class as SecurityClass;
use symfony_security_core::user::UserRef;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_csrf::csrf_token::CsrfToken;
use symfony_security_csrf::csrf_token_manager_interface::CsrfTokenManagerInterface;
use symfony_security_csrf::values::token_manager_value;
use symfony_web_link::{GenericLinkProvider, HttpHeaderSerializer, Link};

/// `static::class` of `TestAbstractController`.
const TEST_ABSTRACT_CONTROLLER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Controller\\TestAbstractController";

/// `static::class` of `ControllerHelperTest`'s anonymous subclass.
const CONTROLLER_HELPER_SUBCLASS: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Controller\\ControllerHelper@anonymous";

/// The controller a test runs on.
#[derive(Debug, Clone, Copy)]
enum Kind {
    /// `AbstractControllerTest`: `new TestAbstractController()`.
    Abstract,
    /// `ControllerHelperTest`: `new class extends ControllerHelper`.
    Helper,
}

/// `createController()`.
struct TestController {
    kind: Kind,
    controller: AbstractController,
    helper: Option<ControllerHelper>,
}

fn create_controller(kind: Kind) -> TestController {
    let class = match kind {
        Kind::Abstract => TEST_ABSTRACT_CONTROLLER,
        Kind::Helper => CONTROLLER_HELPER_SUBCLASS,
    };
    TestController {
        kind,
        controller: AbstractController::new(class),
        helper: None,
    }
}

impl TestController {
    /// `setContainer($container)`: `TestAbstractController` first checks
    /// that each service is one of `getSubscribedServices()`, of its type;
    /// the helper's subclass calls `parent::__construct($container)`.
    fn set_container(&mut self, container: &Arc<Container>) {
        match self.kind {
            Kind::Abstract => {
                check_subscribed_services(container);
                self.controller.set_container(container.clone());
            }
            Kind::Helper => {
                self.helper = Some(ControllerHelper::with_class(
                    CONTROLLER_HELPER_SUBCLASS,
                    container.clone(),
                ));
            }
        }
    }

    /// The controller, to call its methods (`__call()` for
    /// `TestAbstractController`'s protected ones).
    fn c(&self) -> &AbstractController {
        match &self.helper {
            Some(helper) => helper,
            None => &self.controller,
        }
    }
}

/// `TestAbstractController::setContainer()`'s checks.
fn check_subscribed_services(container: &Arc<Container>) {
    let expected = AbstractController::get_subscribed_services();
    for id in container.get_service_ids() {
        if id == "service_container" {
            continue;
        }
        let Some((_, class)) = expected.iter().find(|(e, _)| *e == id) else {
            panic!(
                "UnexpectedValueException: Service \"{id}\" is not expected, as declared by \"Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController::getSubscribedServices()\"."
            );
        };
        let class = &class[1..];
        let service = container
            .get(&id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap_or(Value::Null);
        assert!(
            service
                .as_object()
                .is_some_and(|object| object.instance_of(class)),
            "UnexpectedValueException: Service \"{id}\" is expected to be an instance of \"{class}\", as declared by \"Symfony\\Bundle\\FrameworkBundle\\Controller\\AbstractController::getSubscribedServices()\"."
        );
    }
}

fn new_container() -> Arc<Container> {
    Container::new(None)
}

fn set(container: &Container, id: &str, service: Value) {
    container.set(id, Some(service)).unwrap();
}

fn string(s: &str) -> Value {
    Value::String(PhpString::from(s))
}

/// `$a === $b` for two objects.
fn same_object(a: &Value, b: &Value) -> bool {
    match (a.as_object(), b.as_object()) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// A call counter: `expects($this->once())` checks it is 1.
#[derive(Clone, Default)]
struct Calls(Arc<AtomicUsize>);

impl Calls {
    fn hit(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// A mock service object of `interface` whose `method` returns what
/// `answer` gives for the arguments, counting its calls.
fn mock(
    interface: &str,
    method: &str,
    calls: &Calls,
    answer: impl Fn(&[Value]) -> Value + Send + Sync + 'static,
) -> ServiceObject {
    let calls = calls.clone();
    ServiceObject::new(format!("Mock_{}", interface.rsplit('\\').next().unwrap()))
        .implements(interface)
        .method(method, move |_, arguments| -> DiResult<Value> {
            calls.hit();
            Ok(answer(arguments))
        })
}

/// This file, for the file tests (`__FILE__`).
fn this_file() -> Vec<u8> {
    concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/controller/abstract_controller_test.rs"
    )
    .as_bytes()
    .to_vec()
}

const THIS_FILE_NAME: &str = "abstract_controller_test.rs";

fn header(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name, None)
        .map(|v| v.to_string_lossy().into_owned())
}

/// The checks of the file tests: a 200, the content type when one is set,
/// and the disposition with `name`.
fn assert_file_response(response: &Response, disposition: &str, name: &str) {
    assert!(response.binary_file().is_some());
    assert_eq!(200, response.get_status_code());
    if let Some(content_type) = header(response, "content-type") {
        assert_eq!("text/x-php", content_type);
    }
    let content_disposition = header(response, "content-disposition").unwrap();
    assert!(content_disposition.contains(disposition));
    assert!(content_disposition.contains(name));
}

/// This protects the default subscribed core services against accidental
/// modification.
#[rstest]
fn testSubscribedServices(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let mut subscribed = match kind {
        Kind::Abstract => AbstractController::get_subscribed_services(),
        Kind::Helper => ControllerHelper::get_subscribed_services(),
    };
    let mut expected_services = vec![
        ("router", "?Symfony\\Component\\Routing\\RouterInterface"),
        (
            "request_stack",
            "?Symfony\\Component\\HttpFoundation\\RequestStack",
        ),
        (
            "http_kernel",
            "?Symfony\\Component\\HttpKernel\\HttpKernelInterface",
        ),
        (
            "serializer",
            "?Symfony\\Component\\Serializer\\SerializerInterface",
        ),
        (
            "security.authorization_checker",
            "?Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface",
        ),
        ("twig", "?Twig\\Environment"),
        (
            "form.factory",
            "?Symfony\\Component\\Form\\FormFactoryInterface",
        ),
        (
            "parameter_bag",
            "?Symfony\\Component\\DependencyInjection\\ParameterBag\\ContainerBagInterface",
        ),
        (
            "security.token_storage",
            "?Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface",
        ),
        (
            "security.csrf.token_manager",
            "?Symfony\\Component\\Security\\Csrf\\CsrfTokenManagerInterface",
        ),
        (
            "web_link.http_header_serializer",
            "?Symfony\\Component\\WebLink\\HttpHeaderSerializer",
        ),
    ];

    // assertEquals() on arrays with string keys: the order does not count.
    subscribed.sort();
    expected_services.sort_unstable();
    let subscribed: Vec<(&str, &str)> = subscribed
        .iter()
        .map(|(id, class)| (*id, class.as_str()))
        .collect();
    assert_eq!(
        expected_services, subscribed,
        "Subscribed core services in AbstractController have changed"
    );
}

#[rstest]
fn testGetParameter(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let container = Container::new(Some(ParameterBag::frozen(
        php_array!["foo" => "bar"],
        Vec::new(),
        Vec::new(),
    )));
    let bag: Arc<dyn ContainerInterface> = container.clone();
    set(
        &container,
        "parameter_bag",
        Value::Object(ContainerBagObject::new(bag)),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    assert_eq!(string("bar"), controller.c().get_parameter("foo").unwrap());
}

#[rstest]
fn testMissingParameterBag(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let container = new_container();

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let Err(Error::DependencyInjection(e)) = controller.c().get_parameter("foo") else {
        panic!("expected a ServiceNotFoundException");
    };
    assert!(matches!(e.kind(), ErrorKind::ServiceNotFound));
    assert!(
        e.message()
            .contains("::getParameter()\" method is missing a parameter bag")
    );
}

/// The kernel mock of `testForward`: the response is the sub request's
/// format and locale.
struct ForwardKernel(Calls);

impl HttpKernelInterface for ForwardKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        self.0.hit();
        let content = request.with_mut(|request| {
            let format = request
                .get_request_format(None)
                .unwrap()
                .unwrap_or_default();
            format!(
                "{}--{}",
                format.to_string_lossy(),
                request.get_locale().to_string_lossy()
            )
        });
        Ok(Handle::new(
            Response::new(Some(content), 200, ResponseHeaderBag::empty()).unwrap(),
        ))
    }
}

#[rstest]
fn testForward(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let mut request = Request::create("/").unwrap();
    request.set_locale("fr");
    request.set_request_format(Some(PhpString::from("xml")));

    let request_stack = RequestStack::new([]);
    request_stack.push(Handle::new(request));

    let calls = Calls::default();
    let kernel = HttpKernelObject::new(
        "Mock_HttpKernelInterface",
        Arc::new(ForwardKernel(calls.clone())),
    );

    let container = new_container();
    set(
        &container,
        "request_stack",
        RequestStackObject::value(request_stack),
    );
    set(&container, "http_kernel", kernel.into_value());

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let response = controller
        .c()
        .forward("a_controller", PhpArray::new(), PhpArray::new())
        .unwrap();
    assert_eq!(
        Some(PhpString::from("xml--fr")),
        response.with(|r| r.get_content().cloned())
    );
    assert_eq!(1, calls.count());
}

/// `$this->createMock(TokenStorage::class)` whose `getToken()` returns
/// `token`, once.
#[derive(Default)]
struct TokenStorageMock {
    token: Option<TokenRef>,
    calls: Calls,
}

impl TokenStorageInterface for TokenStorageMock {
    fn get_token(&self) -> Result<Option<TokenRef>, symfony_security_core::Error> {
        self.calls.hit();
        Ok(self.token.clone())
    }

    fn set_token(&self, _: Option<TokenRef>) -> Result<(), symfony_security_core::Error> {
        Ok(())
    }
}

/// `getContainerWithTokenStorage($token)`, and the call counter of
/// `getToken()`.
fn get_container_with_token_storage(token: Option<TokenRef>) -> (Arc<Container>, Calls) {
    let calls = Calls::default();
    let token_storage = TokenStorageMock {
        token,
        calls: calls.clone(),
    };

    let container = new_container();
    set(
        &container,
        "security.token_storage",
        TokenStorageObject::value("Mock_TokenStorage", Arc::new(token_storage)),
    );

    (container, calls)
}

#[rstest]
fn testGetUser(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some("user"), Some("pass"), Vec::new(), true).unwrap());
    let token: TokenRef = Arc::new(
        UsernamePasswordToken::new(user.clone(), "default", vec!["ROLE_USER".to_owned()]).unwrap(),
    );

    let mut controller = create_controller(kind);
    let (container, calls) = get_container_with_token_storage(Some(token));
    controller.set_container(&container);

    let got = controller.c().get_user().unwrap().unwrap();
    assert!(Arc::ptr_eq(&got, &user));
    assert_eq!(1, calls.count());
}

#[rstest]
fn testGetUserWithEmptyTokenStorage(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let mut controller = create_controller(kind);
    let (container, calls) = get_container_with_token_storage(None);
    controller.set_container(&container);

    assert!(controller.c().get_user().unwrap().is_none());
    assert_eq!(1, calls.count());
}

#[rstest]
fn testGetUserWithEmptyContainer(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let mut controller = create_controller(kind);
    controller.set_container(&new_container());

    let Err(Error::Logic(message)) = controller.c().get_user() else {
        panic!("expected a LogicException");
    };
    assert!(message.contains("The SecurityBundle is not registered in your application."));
}

#[rstest]
fn testJson(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let mut controller = create_controller(kind);
    controller.set_container(&new_container());

    let response = controller
        .c()
        .json(
            Value::Array(PhpArray::new()),
            200,
            Vec::new(),
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(&PhpString::from("[]"), response.get_content());
}

/// A serializer mock whose `serialize()` checks its arguments and
/// returns `json`.
fn serializer_mock(data: Value, context: PhpArray, json: &str, calls: &Calls) -> Value {
    let json = json.to_owned();
    mock(
        "Symfony\\Component\\Serializer\\SerializerInterface",
        "serialize",
        calls,
        move |arguments| {
            assert_eq!(
                [data.clone(), string("json"), Value::Array(context.clone())],
                arguments
            );
            string(&json)
        },
    )
    .into_value()
}

#[rstest]
fn testJsonWithSerializer(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let container = new_container();

    let calls = Calls::default();
    let serializer = serializer_mock(
        Value::Array(PhpArray::new()),
        php_array!["json_encode_options" => 15],
        "[]",
        &calls,
    );
    set(&container, "serializer", serializer);

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let response = controller
        .c()
        .json(
            Value::Array(PhpArray::new()),
            200,
            Vec::new(),
            &PhpArray::new(),
        )
        .unwrap();
    assert_eq!(&PhpString::from("[]"), response.get_content());
    assert_eq!(1, calls.count());
}

#[rstest]
fn testJsonWithSerializerContextOverride(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let container = new_container();

    let calls = Calls::default();
    let serializer = serializer_mock(
        Value::Array(PhpArray::new()),
        php_array!["json_encode_options" => 0, "other" => "context"],
        "[]",
        &calls,
    );
    set(&container, "serializer", serializer);

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let mut response = controller
        .c()
        .json(
            Value::Array(PhpArray::new()),
            200,
            Vec::new(),
            &php_array!["json_encode_options" => 0, "other" => "context"],
        )
        .unwrap();
    assert_eq!(&PhpString::from("[]"), response.get_content());
    // JSON_FORCE_OBJECT
    response.set_encoding_options(16).unwrap();
    assert_eq!(&PhpString::from("{}"), response.get_content());
    assert_eq!(1, calls.count());
}

#[rstest]
fn testJsonNull(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let mut controller = create_controller(kind);
    controller.set_container(&new_container());

    let response = controller
        .c()
        .json(Value::Null, 200, Vec::new(), &PhpArray::new())
        .unwrap();
    assert_eq!(&PhpString::from("null"), response.get_content());
}

#[rstest]
fn testJsonNullWithSerializer(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let container = new_container();

    let calls = Calls::default();
    let serializer = serializer_mock(
        Value::Null,
        php_array!["json_encode_options" => 15],
        "null",
        &calls,
    );
    set(&container, "serializer", serializer);

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let response = controller
        .c()
        .json(Value::Null, 200, Vec::new(), &PhpArray::new())
        .unwrap();
    assert_eq!(&PhpString::from("null"), response.get_content());
    assert_eq!(1, calls.count());
}

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

fn this_file_object() -> FileArgument {
    FileArgument::File(Arc::new(File::new(this_file(), true).unwrap()))
}

#[rstest]
fn testFile(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let container = new_container();
    set(
        &container,
        "http_kernel",
        HttpKernelObject::new("Stub_HttpKernelInterface", Arc::new(StubKernel)).into_value(),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let response = controller
        .c()
        .file(this_file_object(), None, DISPOSITION_ATTACHMENT)
        .unwrap();
    assert_file_response(&response, DISPOSITION_ATTACHMENT, THIS_FILE_NAME);
}

#[rstest]
fn testFileAsInline(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);

    let response = controller
        .c()
        .file(this_file_object(), None, DISPOSITION_INLINE)
        .unwrap();

    assert_file_response(&response, DISPOSITION_INLINE, THIS_FILE_NAME);
}

#[rstest]
fn testFileWithOwnFileName(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);

    let file_name = "test.php";
    let response = controller
        .c()
        .file(this_file_object(), Some(file_name), DISPOSITION_ATTACHMENT)
        .unwrap();

    assert_file_response(&response, DISPOSITION_ATTACHMENT, file_name);
}

#[rstest]
fn testFileWithOwnFileNameAsInline(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);

    let file_name = "test.php";
    let response = controller
        .c()
        .file(this_file_object(), Some(file_name), DISPOSITION_INLINE)
        .unwrap();

    assert_file_response(&response, DISPOSITION_INLINE, file_name);
}

#[rstest]
fn testFileFromPath(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);

    let response = controller
        .c()
        .file_attachment(FileArgument::Path(this_file()))
        .unwrap();

    assert_file_response(&response, DISPOSITION_ATTACHMENT, THIS_FILE_NAME);
}

#[rstest]
fn testFileFromPathWithCustomizedFileName(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);

    let response = controller
        .c()
        .file(
            FileArgument::Path(this_file()),
            Some("test.php"),
            DISPOSITION_ATTACHMENT,
        )
        .unwrap();

    assert_file_response(&response, DISPOSITION_ATTACHMENT, "test.php");
}

#[rstest]
fn testFileWhichDoesNotExist(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);

    let result = controller.c().file(
        FileArgument::Path(b"some-file.txt".to_vec()),
        Some("test.php"),
        DISPOSITION_ATTACHMENT,
    );

    let Err(Error::HttpFoundation(e)) = result else {
        panic!("expected a FileNotFoundException");
    };
    assert!(matches!(e.class(), HttpClass::FileNotFound));
}

/// An authorization checker mock: `isGranted()` runs `answer`, counting
/// its calls.
type IsGranted = dyn Fn(&Value, &Value, Option<&mut AccessDecision>) -> bool + Send + Sync;

struct CheckerMock {
    calls: Calls,
    answer: Box<IsGranted>,
}

impl AuthorizationCheckerInterface for CheckerMock {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, symfony_security_core::Error> {
        self.calls.hit();
        Ok((self.answer)(attribute, subject, access_decision))
    }
}

fn checker_container(
    answer: impl Fn(&Value, &Value, Option<&mut AccessDecision>) -> bool + Send + Sync + 'static,
) -> (Arc<Container>, Calls) {
    let calls = Calls::default();
    let checker = CheckerMock {
        calls: calls.clone(),
        answer: Box::new(answer),
    };
    let container = new_container();
    set(
        &container,
        "security.authorization_checker",
        AuthorizationCheckerObject::value("Mock_AuthorizationCheckerInterface", Arc::new(checker)),
    );
    (container, calls)
}

#[rstest]
fn testIsGranted(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let (container, calls) = checker_container(|_, _, _| true);

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    assert!(
        controller
            .c()
            .is_granted(&string("foo"), &Value::Null)
            .unwrap()
    );
    assert_eq!(1, calls.count());
}

#[rstest]
fn testdenyAccessUnlessGranted(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let (container, calls) = checker_container(|_, _, access_decision| {
        let access_decision = access_decision.expect("an AccessDecision");
        let mut vote = Vote::default();
        vote.result = ACCESS_DENIED;
        vote.add_reason("Why should I.");
        access_decision.votes.push(vote);
        false
    });

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let Err(Error::Security(e)) =
        controller
            .c()
            .deny_access_unless_granted(&string("foo"), &Value::Null, None)
    else {
        panic!("expected an AccessDeniedException");
    };
    let SecurityClass::AccessDenied(denied) = &e.class else {
        panic!("expected an AccessDeniedException");
    };
    assert_eq!("Access Denied. Why should I.", e.message);
    assert!(!denied.access_decision.as_ref().unwrap().is_granted);
    assert_eq!(1, calls.count());
}

/// `provideDenyAccessUnlessGrantedSetsAttributesAsArray()`.
#[rstest]
#[case::string_attribute(string("foo"))]
#[case::array_attribute(Value::Array(php_array![1, 3, 3, 7]))]
#[case::object_attribute(php2rs_compatibility_tools::value::object::StdClass::object(php_array!["foo" => "bar"]))]
fn testdenyAccessUnlessGrantedSetsAttributesAsArray(
    #[values(Kind::Abstract, Kind::Helper)] kind: Kind,
    #[case] attribute: Value,
) {
    let (container, _) = checker_container(|_, _, _| false);

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let result = controller
        .c()
        .deny_access_unless_granted(&attribute, &Value::Null, None);
    let Err(Error::Security(e)) = result else {
        panic!("there was no exception to check");
    };
    let SecurityClass::AccessDenied(denied) = &e.class else {
        panic!("expected an AccessDeniedException");
    };
    // assertSame(): an object attribute is the same object.
    assert_eq!(1, denied.attributes.len());
    assert_eq!(attribute, denied.attributes[0]);
    if attribute.as_object().is_some() {
        assert!(same_object(&attribute, &denied.attributes[0]));
    }
}

/// A Twig mock whose `render()` returns `'bar'`, checking its arguments
/// with `check`.
fn twig_mock(calls: &Calls, check: impl Fn(&[Value]) + Send + Sync + 'static) -> Value {
    mock("Twig\\Environment", "render", calls, move |arguments| {
        check(arguments);
        string("bar")
    })
    .into_value()
}

#[rstest]
fn testRenderViewTwig(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let calls = Calls::default();
    let container = new_container();
    set(&container, "twig", twig_mock(&calls, |_| {}));

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    assert_eq!(
        PhpString::from("bar"),
        controller.c().render_view("foo", PhpArray::new()).unwrap()
    );
    assert_eq!(1, calls.count());
}

#[rstest]
fn testRenderTwig(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let calls = Calls::default();
    let container = new_container();
    set(&container, "twig", twig_mock(&calls, |_| {}));

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    assert_eq!(
        Some(&PhpString::from("bar")),
        controller
            .c()
            .render("foo", &PhpArray::new(), None)
            .unwrap()
            .get_content()
    );
    assert_eq!(1, calls.count());
}

/// `new FormView()`: a stand-in object of the class.
fn form_view() -> Value {
    ServiceObject::new("Symfony\\Component\\Form\\FormView").into_value()
}

/// A `FormInterface` mock: `createView()` returns `view`; `isSubmitted()`
/// and `isValid()` return `submitted` and `valid`. Each method counts its
/// calls.
struct FormMock {
    value: Value,
    create_view: Calls,
    is_submitted: Calls,
    is_valid: Calls,
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the two answers of the mock"
)]
fn form_mock(view: &Value, submitted: bool, valid: bool) -> FormMock {
    let create_view = Calls::default();
    let is_submitted = Calls::default();
    let is_valid = Calls::default();
    let value = {
        let view = view.clone();
        let (c, s, v) = (create_view.clone(), is_submitted.clone(), is_valid.clone());
        ServiceObject::new("Mock_FormInterface")
            .implements("Symfony\\Component\\Form\\FormInterface")
            .method("createView", move |_, _| -> DiResult<Value> {
                c.hit();
                Ok(view.clone())
            })
            .method("isSubmitted", move |_, _| -> DiResult<Value> {
                s.hit();
                Ok(Value::Bool(submitted))
            })
            .method("isValid", move |_, _| -> DiResult<Value> {
                v.hit();
                Ok(Value::Bool(valid))
            })
            .into_value()
    };
    FormMock {
        value,
        create_view,
        is_submitted,
        is_valid,
    }
}

/// The check of the Twig mock of the form tests: `with('foo', ['bar' =>
/// $formView])`.
fn render_with_form_view(view: &Value) -> impl Fn(&[Value]) + Send + Sync + 'static {
    let view = view.clone();
    move |arguments| {
        assert_eq!(string("foo"), arguments[0]);
        let Value::Array(parameters) = &arguments[1] else {
            panic!("parameters must be an array");
        };
        assert_eq!(1, parameters.len());
        assert!(same_object(
            &view,
            parameters.get(&Key::from("bar")).unwrap()
        ));
    }
}

#[rstest]
fn testRenderViewWithForm(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let form_view = form_view();
    let form = form_mock(&form_view, false, false);

    let calls = Calls::default();
    let container = new_container();
    set(
        &container,
        "twig",
        twig_mock(&calls, render_with_form_view(&form_view)),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let content = controller
        .c()
        .render_view("foo", php_array!["bar" => form.value.clone()])
        .unwrap();

    assert_eq!(PhpString::from("bar"), content);
    assert_eq!(1, form.create_view.count());
    assert_eq!(1, calls.count());
}

#[rstest]
fn testRenderWithFormSubmittedAndInvalid(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let form_view = form_view();
    let form = form_mock(&form_view, true, false);

    let calls = Calls::default();
    let container = new_container();
    set(
        &container,
        "twig",
        twig_mock(&calls, render_with_form_view(&form_view)),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let response = controller
        .c()
        .render("foo", &php_array!["bar" => form.value.clone()], None)
        .unwrap();

    assert_eq!(422, response.get_status_code());
    assert_eq!(Some(&PhpString::from("bar")), response.get_content());
    assert_eq!(1, form.create_view.count());
    assert_eq!(1, form.is_submitted.count());
    assert_eq!(1, form.is_valid.count());
    assert_eq!(1, calls.count());
}

#[rstest]
fn testStreamTwig(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    // new Environment(new ArrayLoader()): stream() only keeps it for the
    // callback.
    let container = new_container();
    set(
        &container,
        "twig",
        ServiceObject::new("Twig\\Environment")
            .implements("Twig\\Environment")
            .into_value(),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let response = controller.c().stream("foo", PhpArray::new(), None).unwrap();
    assert!(response.stream().is_some());
}

/// A router mock whose `generate()` returns `'/foo'`.
fn router_mock(calls: &Calls) -> Value {
    mock(
        "Symfony\\Component\\Routing\\RouterInterface",
        "generate",
        calls,
        |_| string("/foo"),
    )
    .into_value()
}

#[rstest]
fn testRedirectToRoute(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let calls = Calls::default();
    let container = new_container();
    set(&container, "router", router_mock(&calls));

    let mut controller = create_controller(kind);
    controller.set_container(&container);
    let response = controller
        .c()
        .redirect_to_route("foo", PhpArray::new(), 302)
        .unwrap();

    assert_eq!(&PhpString::from("/foo"), response.get_target_url());
    assert_eq!(302, response.get_status_code());
    assert_eq!(1, calls.count());
}

/// A mock session storage stands for PHP's native one: upstream runs the
/// test in a separate process for it.
#[rstest]
fn testAddFlash(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let flash_bag = Arc::new(FlashBag::default());
    let session = Session::new(
        Arc::new(MockArraySessionStorage::new("MOCKSESSID", None)),
        None,
        Some(flash_bag.clone()),
        None,
    )
    .unwrap();

    let mut request = Request::default();
    request.set_session(Arc::new(session));
    let request_stack = RequestStack::new([]);
    request_stack.push(Handle::new(request));

    let container = new_container();
    set(
        &container,
        "request_stack",
        RequestStackObject::value(request_stack),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);
    controller.c().add_flash("foo", string("bar")).unwrap();

    assert_eq!(
        php_array!["bar"],
        flash_bag.get("foo", PhpArray::new()).unwrap()
    );
}

#[rstest]
fn testCreateAccessDeniedException(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);

    let e = controller
        .c()
        .create_access_denied_exception("Access Denied.", None);
    assert!(matches!(e.class, SecurityClass::AccessDenied(_)));
}

/// A CSRF token manager mock whose `isTokenValid()` returns `true`.
#[derive(Debug, Default)]
struct TokenManagerMock(Mutex<usize>);

impl CsrfTokenManagerInterface for TokenManagerMock {
    fn get_token(
        &self,
        token_id: &str,
    ) -> Result<CsrfToken, symfony_security_csrf::exception::Error> {
        Ok(CsrfToken::new(token_id, None))
    }

    fn refresh_token(
        &self,
        token_id: &str,
    ) -> Result<CsrfToken, symfony_security_csrf::exception::Error> {
        Ok(CsrfToken::new(token_id, None))
    }

    fn remove_token(
        &self,
        _: &str,
    ) -> Result<Option<String>, symfony_security_csrf::exception::Error> {
        Ok(None)
    }

    fn is_token_valid(
        &self,
        _: &CsrfToken,
    ) -> Result<bool, symfony_security_csrf::exception::Error> {
        *self.0.lock().unwrap() += 1;
        Ok(true)
    }
}

#[rstest]
fn testIsCsrfTokenValid(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let token_manager = Arc::new(TokenManagerMock::default());

    let container = new_container();
    set(
        &container,
        "security.csrf.token_manager",
        token_manager_value(token_manager.clone()),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    assert!(
        controller
            .c()
            .is_csrf_token_valid("foo", Some("bar"))
            .unwrap()
    );
    assert_eq!(1, *token_manager.0.lock().unwrap());
}

#[rstest]
fn testGenerateUrl(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let calls = Calls::default();
    let container = new_container();
    set(&container, "router", router_mock(&calls));

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    assert_eq!(
        PhpString::from("/foo"),
        controller
            .c()
            .generate_url("foo", PhpArray::new(), ABSOLUTE_PATH)
            .unwrap()
    );
    assert_eq!(1, calls.count());
}

#[rstest]
fn testRedirect(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);
    let response = controller.c().redirect("https://dunglas.fr", 301).unwrap();

    assert_eq!(
        &PhpString::from("https://dunglas.fr"),
        response.get_target_url()
    );
    assert_eq!(301, response.get_status_code());
}

#[rstest]
fn testCreateNotFoundException(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let controller = create_controller(kind);

    let e = controller.c().create_not_found_exception("Not Found", None);
    assert!(matches!(e.class(), KernelHttpClass::NotFound));
}

/// A form factory mock whose `method` returns `result`.
fn form_factory_mock(method: &str, result: &Value, calls: &Calls) -> Value {
    let result = result.clone();
    mock(
        "Symfony\\Component\\Form\\FormFactoryInterface",
        method,
        calls,
        move |_| result.clone(),
    )
    .into_value()
}

#[rstest]
fn testCreateForm(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    // new Form($config): a stand-in object of the class.
    let form = ServiceObject::new("Symfony\\Component\\Form\\Form")
        .implements("Symfony\\Component\\Form\\FormInterface")
        .into_value();

    let calls = Calls::default();
    let container = new_container();
    set(
        &container,
        "form.factory",
        form_factory_mock("create", &form, &calls),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let created = controller
        .c()
        .create_form("foo", Value::Null, PhpArray::new())
        .unwrap();
    assert!(same_object(&form, &created));
    assert_eq!(1, calls.count());
}

#[rstest]
fn testCreateFormBuilder(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let form_builder = ServiceObject::new("Stub_FormBuilderInterface")
        .implements("Symfony\\Component\\Form\\FormBuilderInterface")
        .into_value();

    let calls = Calls::default();
    let container = new_container();
    set(
        &container,
        "form.factory",
        form_factory_mock("createBuilder", &form_builder, &calls),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let created = controller
        .c()
        .create_form_builder(string("foo"), PhpArray::new())
        .unwrap();
    assert!(same_object(&form_builder, &created));
    assert_eq!(1, calls.count());
}

#[rstest]
fn testCreateFormFlowBuilder(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let form_flow_builder = ServiceObject::new("Stub_FormFlowBuilderInterface")
        .implements("Symfony\\Component\\Form\\Flow\\FormFlowBuilderInterface")
        .into_value();

    let calls = Calls::default();
    let container = new_container();
    set(
        &container,
        "form.factory",
        form_factory_mock("createBuilder", &form_flow_builder, &calls),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let created = controller
        .c()
        .create_form_flow_builder(string("foo"), PhpArray::new())
        .unwrap();
    assert!(same_object(&form_flow_builder, &created));
    assert_eq!(1, calls.count());
}

#[rstest]
fn testAddLink(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let request = Handle::new(Request::default());
    let link1 = Arc::new(Link::new(Some("mercure"), "https://demo.mercure.rocks"));
    let link2 = Arc::new(Link::new(Some("self"), "https://example.com/foo"));

    let controller = create_controller(kind);
    controller.c().add_link(&request, link1.clone());
    controller.c().add_link(&request, link2.clone());

    let links = request.with(|request| {
        GenericLinkProvider::of(&request.attributes().get("_links", Value::Null))
            .unwrap()
            .get_links()
    });
    assert!(links.iter().any(|link| Arc::ptr_eq(link, &link1)));
    assert!(links.iter().any(|link| Arc::ptr_eq(link, &link2)));
}

#[rstest]
fn testSendEarlyHints(#[values(Kind::Abstract, Kind::Helper)] kind: Kind) {
    let container = new_container();
    set(
        &container,
        "web_link.http_header_serializer",
        HttpHeaderSerializer::new().value(),
    );

    let mut controller = create_controller(kind);
    controller.set_container(&container);

    let response = controller
        .c()
        .send_early_hints(
            [
                Link::new(None, "/style.css").with_attribute("as", "stylesheet"),
                Link::new(None, "/script.js").with_attribute("as", "script"),
            ],
            None,
        )
        .unwrap();

    assert_eq!(
        Some("</style.css>; rel=\"preload\"; as=\"stylesheet\",</script.js>; rel=\"preload\"; as=\"script\"".to_owned()),
        header(&response, "Link")
    );
}
