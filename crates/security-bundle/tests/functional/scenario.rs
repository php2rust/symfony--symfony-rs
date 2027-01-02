//! The steps of a functional test on a client of its own, as the
//! recorder runs them (`scenarios` in `data/functional/<test class>.json`):
//! requests, cookies set in the client's jar, the CSRF token storage
//! read or changed from a listener of a request (`callInRequestContext()`).
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::url::http_build_query;
use php2rs_compatibility_tools::value::{
    Handle, Key, PhpArray, PhpString, Value, base64, clock, php_array,
};
use php2rs_rustfony_security_bundle::Security;
use php2rs_rustfony_security_bundle::data_collector::SecurityDataCollector;
use php2rs_rustfony_security_bundle::login_link::firewall_aware_login_link_handler::login_link_handler_of;
use php2rs_rustfony_security_bundle::services::object::ServiceObject;
use php2rs_rustfony_security_bundle::services::{access_decision_manager_of, token_storage_of};
use serde_json::Value as Json;
use symfony_browser_kit::Error;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_browser_kit::cookie::{Cookie, Expires};
use symfony_dom_crawler::abstract_uri_element::UriElement;
use symfony_event_dispatcher::dependency_injection::{callable_of, full_dispatcher_of};
use symfony_event_dispatcher::{EventDispatcherInterface, Listener};
use symfony_expression_language::Expression;
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods as _;
use symfony_framework_bundle::test::SharedClient;
use symfony_http_foundation::header_bag::{Cookies, ResponseHeaderBag};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::session_object::SessionObject;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::{PhpClass, PhpException};
use symfony_http_kernel::profiler::services::ProfileObject;
use symfony_security_core::authentication::token::storage::TokenStorage;
use symfony_security_core::authentication::token::{TokenRef, UsernamePasswordToken};
use symfony_security_core::authorization::access_decision::AccessDecision;
use symfony_security_core::authorization::authorization_checker::{
    AuthorizationChecker, AuthorizationCheckerInterface,
};
use symfony_security_core::exception::Error as SecurityError;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::{UserRef, user_value};
use symfony_var_dumper::Data;

use super::app::{Case, data};
use super::bundles::RequestContextRunner;
use super::form_login_bundle::RequestTrackerSubscriber;
use super::security_test_bundle::UserWithoutEquatable;

/// A step of a test.
pub enum Step {
    /// `$client->request($method, $path, $parameters, [], $server)`.
    Request(&'static str, &'static str, PhpArray, PhpArray),
    /// `$client->request($method, $path, [], [], ['CONTENT_TYPE' =>
    /// 'application/json'], $content)`.
    Json(&'static str, &'static str, &'static str),
    /// `$client->getCookieJar()->set(new Cookie($name, $value,
    /// strtotime('+N seconds'), $path, $domain))`.
    Cookie(
        &'static str,
        &'static str,
        i64,
        Option<&'static str>,
        &'static str,
    ),
    /// `$client->disableReboot()`.
    DisableReboot,
    /// `security.csrf.token_storage`'s `setToken($id, $value)` during a
    /// request.
    CsrfSet(&'static str, &'static str),
    /// `security.csrf.token_storage`'s `hasToken($id)` during a request.
    CsrfHas(&'static str),
    /// `$client->getCookieJar()->get($name) !== null`.
    JarGet(&'static str),
    /// A request to `$path` pushed on the request stack, then the login
    /// link handler's `createLoginLink(new InMemoryUser($user,
    /// $password))`: whether the URL has the user, `hash=` and
    /// `expires=`.
    LoginLink(&'static str, &'static str, &'static str),
    /// `$client->request('GET', $loginLink->getUrl())` for the link of
    /// the last [`Step::LoginLink`].
    RequestLink,
    /// [`Step::RequestLink`] with the query of the link at another path.
    RequestLinkAt(&'static str),
    /// `$client->getCookieJar()->get($name)`: path, domain, secure,
    /// httpOnly and sameSite of the cookie, if the jar has it.
    JarCookie(&'static str),
    /// `$client->getCookieJar()->expire($name)`.
    Expire(&'static str),
    /// `$cookie = $client->getCookieJar()->get($name)`: whether there is
    /// one.
    SaveCookie(&'static str),
    /// `$client->getCookieJar()->set($cookie)` for the cookie of the last
    /// [`Step::SaveCookie`].
    RestoreCookie,
    /// `UserChangingUserProvider::$changePassword = true` (every scenario
    /// starts with `false`, as `RememberMeTest::setUp()`).
    ChangePassword,
    /// `$client->loginUser(new InMemoryUser($name, $password, $roles),
    /// $firewall)`.
    LoginUser(&'static str, &'static str, Vec<&'static str>, &'static str),
    /// `$service->$property = $value` on a service of the test container.
    SetProperty(&'static str, &'static str, Value),
    /// `security.helper`'s `getUser()?->getUserIdentifier()`.
    HelperUser,
    /// `addUser(new $class($name, $password, $roles))` (`true`) or
    /// `setUser($name, new $class(...))` on `security.user.provider.array`;
    /// the class is `InMemoryUser` or `UserWithoutEquatable` (`true`).
    ArrayUser(bool, bool, &'static str, &'static str, Vec<&'static str>),
    /// `SecurityTest`'s checks of the `Security` helper on a token of the
    /// storage: `testServiceIsFunctional()` (`true`) or
    /// `testUserAuthorizationChecker()`.
    HelperChecks(bool),
    /// `$client->getResponse()->headers->get($name)`.
    Header(&'static str),
    /// `$client->catchExceptions($catch)`.
    CatchExceptions(bool),
    /// `AccessTokenTest::testCasSuccess()`'s `MockHttpClient` with the CAS
    /// server's answer, set as the `HttpClientInterface` service.
    CasMock,
    /// `JsonLoginLdapTest::testDefaultJsonLdapLoginSuccess()`'s stub
    /// adapter, set as the `ExtLdap\Adapter` service.
    LdapStub,
    /// The current page's form of the button, with the fields set,
    /// submitted (`selectButton($button)->form()`, `$client->submit()`).
    Submit(&'static str, PhpArray),
    /// `$client->followRedirect()`.
    FollowRedirect,
    /// The current page's text (`getCrawler()->text(null, true)`).
    Text,
    /// The URIs of `getCrawler()->selectLink($text)->links()`.
    Links(&'static str),
    /// `$client->click($crawler->selectLink($text)->links()[$index])`.
    Click(&'static str, usize),
    /// `$client->setServerParameters($server)`.
    Server(PhpArray),
    /// `ensureKernelShutdown()`, then a new client with the server
    /// parameters (the earlier clients keep their kernel).
    NewClient(PhpArray),
    /// The steps after it go to the client of that index (`0`: the first).
    UseClient(usize),
    /// `$client->getResponse()->headers->getCacheControlDirective($name)`.
    CacheDirective(&'static str),
    /// The session usage index of `request_tracker_subscriber`'s last
    /// request.
    UsageIndex,
    /// `$client->followRedirects($follow)`.
    FollowRedirects(bool),
    /// `$client->getProfile()->getCollector('security')->getUser()`.
    ProfileUser,
    /// `LoginLinkAuthenticationTest::createLoginLink()`: as
    /// [`Step::LoginLink`], with the request taken off the stack again.
    CreateLoginLink(&'static str, &'static str, &'static str),
    /// The parts of the last login link as the remember-me cookie of that
    /// name.
    LinkAsCookie(&'static str),
    /// The parts of the remember-me cookie of that name as a login link to
    /// the path, requested with an empty jar.
    CookieAsLink(&'static str, &'static str),
    /// Whether the jar's cookie has the value of the last saved one.
    SameCookie(&'static str),
    /// `$client->getProfile()->getCollector('security')->isAuthenticated()`.
    ProfileAuthenticated,
    /// `assertCount()` on the security collector's `getAccessDecisionLog()`.
    AccessDecisions,
    /// A saved session with the attribute, whose cookie the jar gets (and
    /// [`Step::SameCookie`] compares).
    SessionCookie(&'static str, &'static str),
    /// `SecurityTest::testTokenStorageCanBeReplacedByOneWithoutUsageTracking()`:
    /// whether the untracked token storage is empty after the reset.
    ReplacedTokenStorage,
    /// The two decisions of
    /// `SecurityTest::testExpressionsDecideForTheTokenPassedToTheAccessDecisionManager()`.
    ExpressionDecisions,
    /// What the decorated checker of [`Step::ExpressionDecisions`] was
    /// asked.
    ExpressionChecks,
    /// `$client->request('GET', $path)` with a `kernel.request` listener
    /// that throws, for the error page too.
    FailingRequest(&'static str),
    /// A `kernel.request` listener that denies the main requests.
    DenyMainRequests,
    /// `$client->request($method, $path, [], [], $server, $content)`.
    Content(&'static str, &'static str, PhpArray, &'static str),
    /// What only a few tests do (`steps.rs`), as the recorder's closures.
    With(Box<dyn FnOnce(&SharedClient) -> Outcome>),
}

/// A cookie of the client's jar: path, domain, secure, httpOnly and
/// sameSite.
pub type JarCookie = (String, String, bool, bool, Option<String>);

/// A cookie of a response: name, value, path, domain, secure, httpOnly
/// and sameSite.
pub type ResponseCookie = (
    String,
    Option<String>,
    String,
    Option<String>,
    bool,
    bool,
    Option<String>,
);

/// What a step gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A step that gives nothing.
    None,
    /// A yes or no (`hasToken()`, the jar's cookie).
    Bool(bool),
    /// Several yes or no answers.
    Bools(Vec<bool>),
    /// A response: status, content, `Location`, cookies.
    Response(i64, String, Option<String>, Vec<ResponseCookie>),
    /// The request threw: class and message, outermost first.
    Thrown(Vec<(String, String)>),
    /// A cookie of the jar (none is [`Outcome::None`], as `null`).
    Jar(JarCookie),
    /// A string (a user's identifier, a page's text).
    Text(String),
    /// Strings (links' URIs).
    Texts(Vec<String>),
    /// An integer.
    Int(i64),
}

impl Outcome {
    /// The response's status.
    pub fn status(&self) -> i64 {
        match self {
            Self::Response(status, ..) => *status,
            other => panic!("not a response: {other:?}"),
        }
    }

    /// The response's content.
    pub fn content(&self) -> &str {
        match self {
            Self::Response(_, content, ..) => content,
            other => panic!("not a response: {other:?}"),
        }
    }

    /// The response's `Location` header.
    pub fn location(&self) -> Option<&str> {
        match self {
            Self::Response(_, _, location, _) => location.as_deref(),
            other => panic!("not a response: {other:?}"),
        }
    }

    /// The response's cookie `name`.
    pub fn cookie(&self, name: &str) -> Option<&ResponseCookie> {
        match self {
            Self::Response(_, _, _, cookies) => cookies.iter().find(|c| c.0 == name),
            other => panic!("not a response: {other:?}"),
        }
    }

    /// The outcome without the values that change from one run to the
    /// next: the cookies' values.
    fn stable(&self) -> Self {
        match self {
            Self::Response(status, content, location, cookies) => Self::Response(
                *status,
                content.clone(),
                location.clone(),
                cookies
                    .iter()
                    .map(|c| {
                        let mut c = c.clone();
                        c.1 = c.1.map(|_| "<value>".to_owned());
                        c
                    })
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// The response's cookies, as the recorder writes them.
fn cookies(response: &Response) -> Vec<ResponseCookie> {
    let Ok(Cookies::Flat(cookies)) = response
        .headers()
        .get_cookies(ResponseHeaderBag::COOKIES_FLAT)
    else {
        return Vec::new();
    };
    cookies
        .iter()
        .map(|c| {
            (
                c.name().to_string_lossy().into_owned(),
                c.value().map(|v| v.to_string_lossy().into_owned()),
                c.path().to_string_lossy().into_owned(),
                c.domain().map(|d| d.to_string_lossy().into_owned()),
                c.is_secure(),
                c.is_http_only(),
                c.same_site().map(|s| s.as_str().to_owned()),
            )
        })
        .collect()
}

/// The error of a request: class and message, outermost first.
pub fn chain(error: Error) -> Vec<(String, String)> {
    let mut chain = Vec::new();
    match error {
        Error::Thrown(thrown) => {
            let mut thrown = Some(&thrown);
            while let Some(t) = thrown {
                chain.push((t.class.clone(), t.message.to_string_lossy().into_owned()));
                thrown = t.previous.as_deref();
            }
        }
        other => chain.push((other.class().to_owned(), other.to_string())),
    }
    chain
}

/// `$client->request(...)`: the response, or the error.
pub fn request(
    client: &SharedClient,
    method: &str,
    path: &str,
    options: RequestOptions,
) -> Outcome {
    client.with_mut(|browser| match browser.request(method, path, options) {
        Ok(_) => {
            let response = browser.get_response().expect("getResponse");
            response.with(|r| {
                Outcome::Response(
                    r.get_status_code(),
                    r.get_content()
                        .map_or_default(|c| c.to_string_lossy().into_owned()),
                    r.headers()
                        .get("location", None)
                        .map(|l| l.to_string_lossy().into_owned()),
                    cookies(r),
                )
            })
        }
        Err(e) => Outcome::Thrown(chain(e)),
    })
}

/// A private service of the client's container, through
/// `test.service_container`.
pub fn private_service(client: &SharedClient, id: &str) -> Value {
    let container = client.with(|browser| browser.client().get_container().expect("getContainer"));
    let test_container = container
        .get("test.service_container")
        .expect("test.service_container");
    test_container
        .as_object()
        .and_then(|o| o.call_method("get", &[Value::from(id)]))
        .expect("a get() method")
        .unwrap_or_else(|e| panic!("get({id}): {e:?}"))
}

/// The steps of [`Step::LoginLink`]: the link's URL.
///
/// `pop`: the request leaves the stack again.
fn create_login_link(
    client: &SharedClient,
    path: &str,
    user: &str,
    password: &str,
    pop: bool,
) -> String {
    let stack = private_service(client, "Symfony\\Component\\HttpFoundation\\RequestStack");
    let stack = RequestStackObject::stack(&stack).expect("a request stack");
    stack.push(Handle::new(
        Request::create(path).expect("Request::create()"),
    ));
    let handler = private_service(
        client,
        "Symfony\\Component\\Security\\Http\\LoginLink\\LoginLinkHandlerInterface",
    );
    let handler = login_link_handler_of(&handler).expect("a login link handler");
    let user: UserRef =
        Arc::new(InMemoryUser::new(Some(user), Some(password), Vec::new(), true).expect("a user"));
    let url = handler
        .create_login_link(&user, None, None, &PhpArray::new())
        .expect("createLoginLink()")
        .get_url()
        .to_owned();
    if pop {
        stack.pop();
    }
    url
}

/// `callInRequestContext($client, $callable)`: `$callable` gets
/// `security.csrf.token_storage` when `request_context_runner` runs it in
/// a request to `/not-existent`, which ends that request.
fn in_request_context(
    client: &SharedClient,
    callable: impl Fn(&Value) -> Outcome + Send + Sync + 'static,
) -> Outcome {
    let container = client.with(|browser| browser.client().get_container().expect("getContainer"));
    let runner = container
        .get("request_context_runner")
        .expect("request_context_runner");
    let runner = callable_of(&runner).expect("a listener");
    let outcome = Arc::new(Mutex::new(Outcome::None));
    let result = Arc::clone(&outcome);
    runner
        .downcast_ref::<RequestContextRunner>()
        .expect("a RequestContextRunner")
        .set_callable(move || {
            let storage = container.get("security.csrf.token_storage")?;
            *result.lock().unwrap_or_else(PoisonError::into_inner) = callable(&storage);
            Ok(())
        });
    let response = request(client, "GET", "/not-existent", RequestOptions::default());
    assert!(
        matches!(response, Outcome::Response(..)),
        "the request in context: {response:?}"
    );
    outcome
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// A method of a service.
pub fn call(storage: &Value, method: &str, arguments: &[Value]) -> Value {
    let Value::Object(object) = storage else {
        panic!("the service is an object");
    };
    object
        .call_method(method, arguments)
        .expect(method)
        .expect(method)
}

/// The test case `test_case` with the root config `root_config`
/// (`createClient()`), then the steps.
pub fn run(case: &Case, test_case: &str, root_config: &str, steps: Vec<Step>) -> Vec<Outcome> {
    run_with(case, test_case, &[root_config], false, steps)
}

/// [`run`] with the kernel's `debug` option, on the root configs
/// `root_configs` (more than one: the list that `array_merge_recursive()`
/// of the options makes).
#[expect(
    clippy::too_many_lines,
    reason = "one match arm per scenario step, each a few lines"
)]
pub fn run_with(
    case: &Case,
    test_case: &str,
    root_configs: &[&str],
    debug: bool,
    steps: Vec<Step>,
) -> Vec<Outcome> {
    let root_config = match root_configs {
        [root_config] => Value::from(*root_config),
        _ => Value::Array(
            root_configs
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    (
                        Key::Int(i64::try_from(i).unwrap_or_default()),
                        Value::from(*c),
                    )
                })
                .collect(),
        ),
    };
    let options =
        php_array!["test_case" => test_case, "root_config" => root_config, "debug" => debug];
    let client = match case.create_client(&options, &PhpArray::new()) {
        Ok(client) => client,
        // A kernel that does not boot: the error is the only outcome.
        Err(error) => {
            let mut chain = Vec::new();
            let mut error = Some(&error);
            while let Some(e) = error {
                chain.push((e.class(), e.message()));
                error = e.previous();
            }
            return vec![Outcome::Thrown(chain)];
        }
    };
    let mut login_link: Option<String> = None;
    let mut saved_cookie: Option<Cookie> = None;
    let checks = Arc::new(Mutex::new(Vec::new()));
    super::steps::set_time(None);
    super::remember_me_bundle::set_change_password(false);
    super::security_test_bundle::reset_array_users();
    let mut clients = vec![client];
    let mut current = 0;
    let mut outcomes = Vec::new();
    for step in steps {
        let outcome = match step {
            Step::NewClient(server) => {
                case.ensure_kernel_shutdown().expect("ensureKernelShutdown");
                clients.push(case.create_client(&options, &server).expect("createClient"));
                current = clients.len() - 1;
                Outcome::None
            }
            Step::UseClient(index) => {
                current = index;
                Outcome::None
            }
            step => {
                let client = &clients[current];
                match step {
                    Step::Request(method, path, parameters, server) => request(
                        client,
                        method,
                        path,
                        RequestOptions {
                            parameters,
                            server,
                            ..RequestOptions::default()
                        },
                    ),
                    Step::Content(method, path, server, content) => request(
                        client,
                        method,
                        path,
                        RequestOptions {
                            server,
                            content: Some(PhpString::from(content)),
                            ..RequestOptions::default()
                        },
                    ),
                    Step::Json(method, path, content) => request(
                        client,
                        method,
                        path,
                        RequestOptions {
                            server: php_array!["CONTENT_TYPE" => "application/json"],
                            content: Some(PhpString::from(content)),
                            ..RequestOptions::default()
                        },
                    ),
                    Step::With(step) => step(client),
                    Step::DisableReboot => {
                        client.with_mut(|browser| browser.client_mut().disable_reboot());
                        Outcome::None
                    }
                    Step::CsrfSet(id, value) => {
                        in_request_context(client, move |storage| {
                            call(storage, "setToken", &[Value::from(id), Value::from(value)]);
                            Outcome::None
                        });
                        Outcome::None
                    }
                    Step::CsrfHas(id) => in_request_context(client, move |storage| {
                        Outcome::Bool(call(storage, "hasToken", &[Value::from(id)]).is_truthy())
                    }),
                    Step::JarGet(name) => Outcome::Bool(client.with_mut(|browser| {
                        browser.get_cookie_jar().get(name, "/", None).is_some()
                    })),
                    Step::LoginLink(path, user, password) => {
                        let url = create_login_link(client, path, user, password, false);
                        let outcome = Outcome::Bools(
                            [format!("user={user}").as_str(), "hash=", "expires="]
                                .iter()
                                .map(|part| url.contains(part))
                                .collect(),
                        );
                        login_link = Some(url);
                        outcome
                    }
                    Step::CreateLoginLink(path, user, password) => {
                        login_link = Some(create_login_link(client, path, user, password, true));
                        Outcome::None
                    }
                    Step::LinkAsCookie(name) => {
                        link_as_cookie(client, login_link.as_deref().expect("a login link"), name);
                        Outcome::None
                    }
                    Step::ExpressionDecisions => expression_decisions(client, &checks),
                    Step::ExpressionChecks => Outcome::Texts(
                        checks
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .clone(),
                    ),
                    Step::RequestLink => {
                        let url = login_link.clone().expect("a login link");
                        request(client, "GET", &url, RequestOptions::default())
                    }
                    Step::RequestLinkAt(path) => {
                        let link = login_link.as_deref().expect("a login link");
                        let (_, query) = link.split_once('?').expect("a query");
                        let url = format!("{path}?{query}");
                        request(client, "GET", &url, RequestOptions::default())
                    }
                    step @ (Step::Cookie(..)
                    | Step::JarCookie(_)
                    | Step::Expire(_)
                    | Step::SaveCookie(_)
                    | Step::RestoreCookie
                    | Step::CookieAsLink(..)
                    | Step::SameCookie(_)
                    | Step::SessionCookie(..)
                    | Step::ChangePassword) => jar_step(client, &step, &mut saved_cookie),
                    step => page_step(client, step),
                }
            }
        };
        outcomes.push(outcome);
    }
    outcomes
}

/// The response of the client's last request.
fn last_response(client: &SharedClient) -> Outcome {
    client.with(|browser| {
        let response = browser.get_response().expect("getResponse");
        response.with(response_outcome)
    })
}

/// A response as a step's outcome.
fn response_outcome(r: &Response) -> Outcome {
    Outcome::Response(
        r.get_status_code(),
        r.get_content()
            .map_or_default(|c| c.to_string_lossy().into_owned()),
        r.headers()
            .get("location", None)
            .map(|l| l.to_string_lossy().into_owned()),
        cookies(r),
    )
}

/// The steps that add listeners, then [`helper_step`]'s.
fn listener_step(client: &SharedClient, step: Step) -> Outcome {
    match step {
        Step::FailingRequest(path) => {
            let dispatcher = dispatcher(client);
            let fail = Listener::closure(|_, _, _| {
                let error = PhpException::new(PhpClass::RuntimeException, "Failing request.");
                Err(Box::new(error) as symfony_event_dispatcher::Throwable)
            });
            dispatcher
                .add_listener("kernel.request", fail.clone(), 0)
                .expect("addListener");
            let outcome = request(client, "GET", path, RequestOptions::default());
            dispatcher
                .remove_listener("kernel.request", &fail)
                .expect("removeListener");
            outcome
        }
        Step::DenyMainRequests => {
            let deny = Listener::closure(|event, _, _| {
                let event = event
                    .downcast_mut::<RequestEvent>()
                    .expect("a RequestEvent");
                if event.is_main_request() {
                    let denied = SecurityError::access_denied("Access Denied.");
                    return Err(Box::new(denied) as symfony_event_dispatcher::Throwable);
                }
                Ok(())
            });
            dispatcher(client)
                .add_listener("kernel.request", deny, 0)
                .expect("addListener");
            Outcome::None
        }
        step => helper_step(client, step),
    }
}

/// The steps on the client's pages, then [`listener_step`]'s.
fn page_step(client: &SharedClient, step: Step) -> Outcome {
    match step {
        Step::Submit(button, fields) => client.with_mut(|browser| {
            let form = browser
                .get_crawler()
                .expect("getCrawler")
                .select_button(button)
                .form(None, None)
                .expect("form()");
            match browser.submit(form, &fields, PhpArray::new()) {
                Ok(_) => browser
                    .get_response()
                    .expect("getResponse")
                    .with(response_outcome),
                Err(e) => Outcome::Thrown(chain(e)),
            }
        }),
        Step::FollowRedirect => {
            match client.with_mut(|browser| browser.follow_redirect().map(|_| ())) {
                Ok(()) => last_response(client),
                Err(e) => Outcome::Thrown(chain(e)),
            }
        }
        Step::FollowRedirects(follow) => {
            client.with_mut(|browser| browser.follow_redirects(follow));
            Outcome::None
        }
        Step::ProfileUser => {
            profile_security(client, |security| Outcome::Text(security.get_user()))
        }
        Step::ProfileAuthenticated => profile_security(client, |security| {
            Outcome::Bool(security.is_authenticated())
        }),
        Step::AccessDecisions => profile_security(client, |security| {
            let log = security.get_access_decision_log();
            let log = Data::from_value(&log).expect("a Data");
            Outcome::Int(log.count().expect("count()"))
        }),
        Step::Text => Outcome::Text(client.with(|browser| {
            browser
                .get_crawler()
                .expect("getCrawler")
                .text(None, true)
                .expect("text()")
        })),
        Step::Links(text) => Outcome::Texts(client.with(|browser| {
            browser
                .get_crawler()
                .expect("getCrawler")
                .select_link(text)
                .links()
                .expect("links()")
                .iter()
                .map(|link| link.get_uri().expect("getUri()"))
                .collect()
        })),
        Step::Click(text, index) => click(client, text, index),
        Step::Server(server) => {
            client.with_mut(|browser| browser.set_server_parameters(&server));
            Outcome::None
        }
        Step::CacheDirective(name) => client.with(|browser| {
            let response = browser.get_response().expect("getResponse");
            response.with(|r| match r.headers().get_cache_control_directive(name) {
                Value::Bool(b) => Outcome::Bool(b),
                Value::String(s) => Outcome::Text(s.to_string_lossy().into_owned()),
                _ => Outcome::None,
            })
        }),
        Step::UsageIndex => {
            let subscriber = client.with(|browser| {
                browser
                    .client()
                    .get_container()
                    .expect("getContainer")
                    .get("request_tracker_subscriber")
                    .expect("request_tracker_subscriber")
            });
            let subscriber = super::form_login_bundle::request_tracker_of(&subscriber)
                .expect("a RequestTrackerSubscriber");
            let request = subscriber
                .downcast_ref::<RequestTrackerSubscriber>()
                .expect("a RequestTrackerSubscriber")
                .get_last_request()
                .expect("a last request");
            let session = request.with_mut(|r| r.get_session().expect("getSession"));
            Outcome::Int(
                session
                    .as_session()
                    .expect("a Session")
                    .get_usage_index()
                    .load(std::sync::atomic::Ordering::SeqCst),
            )
        }
        step => listener_step(client, step),
    }
}

/// The steps on the client's cookie jar, and [`Step::ChangePassword`];
/// `saved_cookie` is the cookie of the last [`Step::SaveCookie`].
fn jar_step(client: &SharedClient, step: &Step, saved_cookie: &mut Option<Cookie>) -> Outcome {
    match *step {
        Step::Cookie(name, value, seconds, path, domain) => {
            let cookie = Cookie::with(
                name,
                Some(value),
                Some(Expires::Int(clock::time() + seconds)),
                path,
                domain,
                false,
                true,
                false,
                None,
            )
            .expect("a cookie");
            client.with_mut(|browser| browser.get_cookie_jar().set(cookie));
            Outcome::None
        }
        Step::JarCookie(name) => client
            .with_mut(|browser| browser.get_cookie_jar().get(name, "/", None))
            .map_or(Outcome::None, |c| {
                Outcome::Jar((
                    c.get_path().to_owned(),
                    c.get_domain().to_owned(),
                    c.is_secure(),
                    c.is_http_only(),
                    c.get_same_site().map(str::to_owned),
                ))
            }),
        Step::Expire(name) => {
            client.with_mut(|browser| browser.get_cookie_jar().expire(name, Some("/"), None));
            Outcome::None
        }
        Step::SaveCookie(name) => {
            *saved_cookie =
                client.with_mut(|browser| browser.get_cookie_jar().get(name, "/", None));
            Outcome::Bool(saved_cookie.is_some())
        }
        Step::RestoreCookie => {
            let cookie = saved_cookie.clone().expect("a saved cookie");
            client.with_mut(|browser| browser.get_cookie_jar().set(cookie));
            Outcome::None
        }
        Step::CookieAsLink(name, path) => {
            let cookie = client
                .with_mut(|browser| browser.get_cookie_jar().get(name, "/", None))
                .expect("the cookie");
            let value = cookie.get_value().to_string_lossy().into_owned();
            let [_, user, expires, hash] = value.splitn(4, ':').collect::<Vec<_>>()[..] else {
                panic!("a remember-me cookie: {value}");
            };
            let user = base64::decode(user.as_bytes());
            let query = php_array![
                "user" => Value::string(user),
                "expires" => expires,
                "hash" => hash,
            ];
            let query = http_build_query(&query, b"&").expect("a query");
            let query = String::from_utf8_lossy(&query);
            client.with_mut(|browser| browser.get_cookie_jar().clear());
            let url = format!("{path}?{query}");
            request(client, "GET", &url, RequestOptions::default())
        }
        Step::SameCookie(name) => {
            let cookie = client.with_mut(|browser| browser.get_cookie_jar().get(name, "/", None));
            Outcome::Bool(
                saved_cookie.as_ref().map(Cookie::get_value)
                    == cookie.as_ref().map(Cookie::get_value),
            )
        }
        Step::SessionCookie(attribute, value) => {
            let factory = private_service(client, "session.factory");
            let session = call(&factory, "createSession", &[]);
            let session = SessionObject::session(&session).expect("a session");
            session.set(attribute, Value::from(value)).expect("set()");
            session.save().expect("save()");
            let name = session.get_name();
            let id = session.get_id();
            let cookie = Cookie::with(
                &name,
                Some(id.as_str()),
                None,
                None,
                "localhost",
                false,
                true,
                false,
                None,
            )
            .expect("a cookie");
            *saved_cookie = Some(cookie.clone());
            client.with_mut(|browser| browser.get_cookie_jar().set(cookie));
            Outcome::None
        }
        Step::ChangePassword => {
            super::remember_me_bundle::set_change_password(true);
            Outcome::None
        }
        _ => unreachable!("not a cookie jar step"),
    }
}

/// A user of `SecurityTest`.
fn user(without_equatable: bool, name: &str, password: &str, roles: &[&str]) -> UserRef {
    let roles = roles.iter().map(|r| (*r).to_owned()).collect();
    if without_equatable {
        Arc::new(
            UserWithoutEquatable::new(Some(name), Some(password), roles, true).expect("a user"),
        )
    } else {
        Arc::new(InMemoryUser::new(Some(name), Some(password), roles, true).expect("a user"))
    }
}

/// The `Security` helper of the client's container.
fn helper(client: &SharedClient, id: &str) -> Arc<Security> {
    let container = client.with(|browser| browser.client().get_container().expect("getContainer"));
    let helper = container.get(id).expect("the security helper");
    ServiceObject::<Security>::of(&helper).expect("a Security helper")
}

/// `SecurityTest`'s steps on the security services.
fn helper_step(client: &SharedClient, step: Step) -> Outcome {
    match step {
        Step::LoginUser(name, password, roles, firewall) => {
            client
                .with_mut(|browser| {
                    browser.login_user(
                        user(false, name, password, &roles),
                        firewall,
                        PhpArray::new(),
                    )
                })
                .expect("loginUser");
            Outcome::None
        }
        Step::SetProperty(id, property, value) => {
            let service = private_service(client, id);
            service
                .as_object()
                .and_then(|o| o.set_property(property.as_bytes(), value))
                .expect("a property")
                .expect("set the property");
            Outcome::None
        }
        Step::HelperUser => helper(client, "security.helper")
            .get_user()
            .expect("getUser")
            .map_or(Outcome::None, |user| {
                Outcome::Text(user.get_user_identifier())
            }),
        Step::ArrayUser(add, without_equatable, name, password, roles) => {
            let container =
                client.with(|browser| browser.client().get_container().expect("getContainer"));
            let provider = container
                .get("security.user.provider.array")
                .expect("the provider");
            let user = user_value(&user(without_equatable, name, password, &roles));
            let (method, arguments) = if add {
                ("addUser", vec![user])
            } else {
                ("setUser", vec![Value::from(name), user])
            };
            provider
                .as_object()
                .and_then(|o| o.call_method(method, &arguments))
                .expect(method)
                .expect(method);
            Outcome::None
        }
        Step::HelperChecks(service) => helper_checks(client, service),
        Step::ReplacedTokenStorage => replaced_token_storage(client),
        Step::Header(name) => client.with_mut(|browser| {
            let response = browser.get_response().expect("getResponse");
            response.with(|r| {
                r.headers().get(name, None).map_or(Outcome::None, |value| {
                    Outcome::Text(value.to_string_lossy().into_owned())
                })
            })
        }),
        Step::CatchExceptions(catch) => {
            client.with_mut(|browser| browser.catch_exceptions(catch));
            Outcome::None
        }
        Step::LdapStub => {
            let container =
                client.with(|browser| browser.client().get_container().expect("getContainer"));
            container
                .set(
                    super::json_login_ldap_bundle::ADAPTER,
                    super::json_login_ldap_bundle::ldap_stub(),
                )
                .expect("set the LDAP adapter");
            Outcome::None
        }
        Step::CasMock => {
            let container =
                client.with(|browser| browser.client().get_container().expect("getContainer"));
            container
                .set(
                    "Symfony\\Contracts\\HttpClient\\HttpClientInterface",
                    super::access_token_bundle::cas_mock_client(),
                )
                .expect("set the HTTP client");
            Outcome::None
        }
        _ => unreachable!("not a security step"),
    }
}

/// [`Step::HelperChecks`].
fn helper_checks(client: &SharedClient, service: bool) -> Outcome {
    let container = client.with(|browser| browser.client().get_container().expect("getContainer"));
    let storage = container
        .get("functional.test.security.token_storage")
        .expect("the token storage");
    let storage = token_storage_of(&storage).expect("a token storage");
    let security = helper(client, "functional_test.security.helper");
    let granted = |attribute: &str| {
        security
            .is_granted_with(&Value::from(attribute), &Value::Null, None)
            .expect("isGranted")
    };
    if service {
        let token: TokenRef = UsernamePasswordToken::new(
            user(false, "foo", "pass", &[]),
            "provider",
            vec!["ROLE_USER".to_owned()],
        )
        .expect("a token")
        .into_ref();
        storage.set_token(Some(token.clone())).expect("setToken");
        let request = Handle::new(Request::create("/main/foo").expect("a request"));
        let config = security
            .get_firewall_config(&request)
            .expect("getFirewallConfig");
        let same = security
            .get_token()
            .expect("getToken")
            .is_some_and(|t| Arc::ptr_eq(&t, &token));
        Outcome::Bools(vec![
            granted("ROLE_USER"),
            same,
            config.is_some(),
            config.is_some_and(|c| c.get_name() == "main"),
        ])
    } else {
        let logged_in = user(false, "foo", "pass", &["ROLE_USER", "ROLE_FOO"]);
        let offline = user(false, "bar", "pass", &["ROLE_USER", "ROLE_BAR"]);
        let token =
            UsernamePasswordToken::new(logged_in.clone(), "provider", logged_in.get_roles())
                .expect("a token")
                .into_ref();
        storage.set_token(Some(token)).expect("setToken");
        let granted_for = |attribute: &str| {
            security
                .is_granted_for_user_with(&offline, &Value::from(attribute), &Value::Null, None)
                .expect("isGrantedForUser")
        };
        Outcome::Bools(vec![
            granted("ROLE_FOO"),
            granted("ROLE_BAR"),
            granted_for("ROLE_BAR"),
            granted_for("ROLE_FOO"),
        ])
    }
}

/// The outcomes PHP recorded for the scenario `name` of the test class
/// `class`.
fn recorded(class: &str, name: &str) -> Vec<Outcome> {
    let steps = &data(class).expect("recorded")["scenarios"][name];
    steps
        .as_array()
        .unwrap_or_else(|| panic!("the scenario {name}"))
        .iter()
        .map(|step| match step {
            Json::Null => Outcome::None,
            Json::Bool(b) => Outcome::Bool(*b),
            Json::String(text) => Outcome::Text(text.clone()),
            Json::Number(n) => Outcome::Int(n.as_i64().expect("an integer")),
            Json::Array(a) if !a.is_empty() && a.iter().all(Json::is_string) => Outcome::Texts(
                a.iter()
                    .filter_map(Json::as_str)
                    .map(str::to_owned)
                    .collect(),
            ),
            Json::Array(a) if a.iter().all(Json::is_boolean) => {
                Outcome::Bools(a.iter().filter_map(Json::as_bool).collect())
            }
            Json::Array(a) if a.len() == 4 => Outcome::Response(
                a[0].as_i64().expect("a status"),
                a[1].as_str().unwrap_or_default().to_owned(),
                a[2].as_str().map(str::to_owned),
                a[3].as_array()
                    .expect("cookies")
                    .iter()
                    .map(|c| {
                        (
                            c[0].as_str().unwrap_or_default().to_owned(),
                            c[1].as_str().map(str::to_owned),
                            c[2].as_str().unwrap_or_default().to_owned(),
                            c[3].as_str().map(str::to_owned),
                            c[4].as_bool().unwrap_or_default(),
                            c[5].as_bool().unwrap_or_default(),
                            c[6].as_str().map(str::to_owned),
                        )
                    })
                    .collect(),
            ),
            Json::Array(a) if a.len() == 5 && a[0].is_string() => Outcome::Jar((
                a[0].as_str().unwrap_or_default().to_owned(),
                a[1].as_str().unwrap_or_default().to_owned(),
                a[2].as_bool().unwrap_or_default(),
                a[3].as_bool().unwrap_or_default(),
                a[4].as_str().map(str::to_owned),
            )),
            Json::Array(a) => Outcome::Thrown(
                a.iter()
                    .map(|e| {
                        (
                            e[0].as_str().unwrap_or_default().to_owned(),
                            e[1].as_str().unwrap_or_default().to_owned(),
                        )
                    })
                    .collect(),
            ),
            other @ Json::Object(_) => panic!("a step's outcome: {other}"),
        })
        .collect()
}

/// Asserts that `outcomes` are PHP's for the scenario `name` (cookie
/// values aside, which change from one run to the next).
pub fn assert_recorded(class: &str, name: &str, outcomes: &[Outcome]) {
    assert_recorded_masked(class, name, outcomes, std::borrow::ToOwned::to_owned);
}

/// [`assert_recorded`], with the texts of the responses and pages passed
/// through `mask` first (a number of minutes that depends on the clock).
pub fn assert_recorded_masked(
    class: &str,
    name: &str,
    outcomes: &[Outcome],
    mask: fn(&str) -> String,
) {
    let masked = |outcome: &Outcome| match outcome.stable() {
        Outcome::Response(status, content, location, cookies) => {
            Outcome::Response(status, mask(&content), location, cookies)
        }
        Outcome::Text(text) => Outcome::Text(mask(&text)),
        Outcome::Texts(texts) => Outcome::Texts(texts.iter().map(|text| mask(text)).collect()),
        other => other,
    };
    let expected: Vec<Outcome> = recorded(class, name).iter().map(masked).collect();
    let actual: Vec<Outcome> = outcomes.iter().map(masked).collect();
    assert_eq!(expected, actual, "{name}");
}

/// `$client->click($crawler->selectLink($text)->links()[$index])`.
fn click(client: &SharedClient, text: &str, index: usize) -> Outcome {
    client.with_mut(|browser| {
        let link = browser
            .get_crawler()
            .expect("getCrawler")
            .select_link(text)
            .links()
            .expect("links()")
            .into_iter()
            .nth(index)
            .expect("the link");
        match browser.click(link, PhpArray::new()) {
            Ok(_) => browser
                .get_response()
                .expect("getResponse")
                .with(response_outcome),
            Err(e) => Outcome::Thrown(chain(e)),
        }
    })
}

/// `$callable` on `$client->getProfile()->getCollector('security')`.
pub fn profile_security(
    client: &SharedClient,
    callable: impl Fn(&SecurityDataCollector) -> Outcome,
) -> Outcome {
    let profile = client
        .with(symfony_framework_bundle::kernel_browser::KernelBrowserMethods::get_profile)
        .expect("getProfile")
        .expect("a profile");
    let profile = profile
        .as_object()
        .and_then(|o| o.downcast_ref::<ProfileObject>())
        .expect("a Profile")
        .0
        .clone();
    let collector = profile.get_collector("security").expect("getCollector");
    let collector = collector.lock().unwrap_or_else(PoisonError::into_inner);
    let security = collector
        .as_any()
        .downcast_ref::<SecurityDataCollector>()
        .expect("the security collector");
    callable(security)
}

/// The `event_dispatcher` of the client's container.
fn dispatcher(client: &SharedClient) -> Arc<dyn EventDispatcherInterface> {
    let container = client.with(|browser| browser.client().get_container().expect("getContainer"));
    let dispatcher = container.get("event_dispatcher").expect("event_dispatcher");
    full_dispatcher_of(&dispatcher).expect("an event dispatcher")
}

/// [`Step::LinkAsCookie`].
fn link_as_cookie(client: &SharedClient, url: &str, name: &str) {
    let request = Request::create(url).expect("a request");
    let part = |key: &str| {
        request
            .query()
            .get_string(key, "")
            .expect(key)
            .to_string_lossy()
            .into_owned()
    };
    let user = base64::encode(part("user").as_bytes());
    let value = format!(":{user}:{}:{}", part("expires"), part("hash"));
    client.with_mut(|browser| {
        browser
            .get_cookie_jar()
            .set(Cookie::new(name, Some(&value)));
    });
}

/// [`Step::ReplacedTokenStorage`].
fn replaced_token_storage(client: &SharedClient) -> Outcome {
    let untracked = private_service(client, "security.untracked_token_storage");
    let untracked = token_storage_of(&untracked).expect("a token storage");
    let token = UsernamePasswordToken::new(user(false, "foo", "pass", &[]), "provider", Vec::new())
        .expect("a token")
        .into_ref();
    untracked.set_token(Some(token)).expect("setToken");
    let container = client.with(|browser| browser.client().get_container().expect("getContainer"));
    container
        .set(
            "security.token_storage",
            ServiceObject::value(
                "Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorage",
                &["Symfony\\Component\\Security\\Core\\Authentication\\Token\\Storage\\TokenStorageInterface"],
                Arc::new(TokenStorage::new()),
            ),
        )
        .expect("set the token storage");
    call(&private_service(client, "services_resetter"), "reset", &[]);
    Outcome::Bool(untracked.get_token().expect("getToken").is_none())
}

/// The stub of [`Step::ExpressionDecisions`]: a checker that notes what it
/// is asked.
struct DecoratedChecker {
    inner: AuthorizationChecker,
    checks: Arc<Mutex<Vec<String>>>,
}

impl AuthorizationCheckerInterface for DecoratedChecker {
    fn is_granted(
        &self,
        attribute: &Value,
        subject: &Value,
        access_decision: Option<&mut AccessDecision>,
    ) -> Result<bool, SecurityError> {
        self.checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(
                attribute
                    .to_php_string()
                    .map_or_default(|a| a.to_string_lossy().into_owned()),
            );
        self.inner.is_granted(attribute, subject, access_decision)
    }
}

/// [`Step::ExpressionDecisions`].
fn expression_decisions(client: &SharedClient, checks: &Arc<Mutex<Vec<String>>>) -> Outcome {
    let container = client.with(|browser| browser.client().get_container().expect("getContainer"));
    let storage = container
        .get("functional.test.security.token_storage")
        .expect("the token storage");
    let storage = token_storage_of(&storage).expect("a token storage");
    let manager = container
        .get("functional.test.security.access_decision_manager")
        .expect("the access decision manager");
    let manager = access_decision_manager_of(&manager).expect("an access decision manager");
    let checker: Arc<dyn AuthorizationCheckerInterface> = Arc::new(DecoratedChecker {
        inner: AuthorizationChecker::new(Arc::clone(&storage), Arc::clone(&manager)),
        checks: Arc::clone(checks),
    });
    container
        .set(
            "security.authorization_checker",
            ServiceObject::value(
                "DecoratedAuthorizationChecker",
                &["Symfony\\Component\\Security\\Core\\Authorization\\AuthorizationCheckerInterface"],
                checker,
            ),
        )
        .expect("set the authorization checker");
    let token = |name: &str, role: &str| -> TokenRef {
        let user = InMemoryUser::new(Some(name), None, vec![role.to_owned()], true);
        UsernamePasswordToken::new(
            Arc::new(user.expect("a user")),
            "main",
            vec![role.to_owned()],
        )
        .expect("a token")
        .into_ref()
    };
    let admin = token("admin", "ROLE_ADMIN");
    storage.set_token(Some(admin.clone())).expect("setToken");
    let decide = |token: &TokenRef| {
        let expression = Expression::object("is_granted(\"ROLE_ADMIN\")");
        manager
            .decide(token, &[expression], &Value::Null, None)
            .expect("decide")
    };
    Outcome::Bools(vec![decide(&admin), decide(&token("user", "ROLE_USER"))])
}
