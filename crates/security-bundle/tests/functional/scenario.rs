//! The steps of a functional test on a client of its own, as the
//! recorder runs them (`scenarios` in `data/functional/<test class>.json`):
//! requests, cookies set in the client's jar, the CSRF token storage
//! read or changed from a listener of a request (`callInRequestContext()`).
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Handle, Key, PhpArray, PhpString, Value, php_array};
use serde_json::Value as Json;
use symfony_browser_kit::Error;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_browser_kit::cookie::{Cookie, Expires};
use symfony_event_dispatcher::Listener;
use symfony_event_dispatcher::dependency_injection::full_dispatcher_of;
use symfony_framework_bundle::test::SharedClient;
use symfony_http_foundation::header_bag::{Cookies, ResponseHeaderBag};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack_object::RequestStackObject;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::event::RequestEvent;
use symfony_security_bundle::login_link::firewall_aware_login_link_handler::login_link_handler_of;
use symfony_security_core::user::in_memory_user::InMemoryUser;
use symfony_security_core::user::user_interface::UserRef;

use super::app::{Case, data};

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
fn chain(error: Error) -> Vec<(String, String)> {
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
fn request(client: &SharedClient, method: &str, path: &str, options: RequestOptions) -> Outcome {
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
fn private_service(client: &SharedClient, id: &str) -> Value {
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
fn create_login_link(client: &SharedClient, path: &str, user: &str, password: &str) -> String {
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
    handler
        .create_login_link(&user, None, None)
        .expect("createLoginLink()")
        .get_url()
        .to_owned()
}

/// `callInRequestContext($client, $callable)`: `$callable` gets
/// `security.csrf.token_storage` in a listener of a request to
/// `/not-existent`, which ends that request.
fn in_request_context(
    client: &SharedClient,
    callable: impl Fn(&Value) -> Outcome + Send + Sync + 'static,
) -> Outcome {
    let container = client.with(|browser| browser.client().get_container().expect("getContainer"));
    let dispatcher = container.get("event_dispatcher").expect("event_dispatcher");
    let dispatcher = full_dispatcher_of(&dispatcher).expect("an event dispatcher");
    let outcome = Arc::new(Mutex::new(Outcome::None));
    let result = Arc::clone(&outcome);
    let listener = Listener::closure(move |event, _, _| {
        let storage = container
            .get("security.csrf.token_storage")
            .map_err(|e| Box::new(e) as symfony_event_dispatcher::Throwable)?;
        *result.lock().unwrap_or_else(PoisonError::into_inner) = callable(&storage);
        let event = event
            .downcast_mut::<RequestEvent>()
            .expect("a RequestEvent");
        event.set_response(php_value::Handle::new(
            Response::new(
                Some(php_value::PhpString::from("")),
                200,
                ResponseHeaderBag::empty(),
            )
            .expect("a response"),
        ));
        event.stop_propagation();
        Ok(())
    });
    dispatcher
        .add_listener("kernel.request", listener.clone(), 0)
        .expect("addListener");
    let response = request(client, "GET", "/not-existent", RequestOptions::default());
    dispatcher
        .remove_listener("kernel.request", &listener)
        .expect("removeListener");
    assert!(
        matches!(response, Outcome::Response(..)),
        "the request in context: {response:?}"
    );
    outcome
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// A method of the CSRF token storage.
fn call(storage: &Value, method: &str, arguments: &[Value]) -> Value {
    let Value::Object(object) = storage else {
        panic!("the token storage is an object");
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
    let client = case
        .create_client(
            &php_array!["test_case" => test_case, "root_config" => root_config, "debug" => debug],
            &PhpArray::new(),
        )
        .expect("createClient");
    let mut login_link: Option<String> = None;
    let mut saved_cookie: Option<Cookie> = None;
    super::remember_me_bundle::set_change_password(false);
    steps
        .into_iter()
        .map(|step| match step {
            Step::Request(method, path, parameters, server) => request(
                &client,
                method,
                path,
                RequestOptions {
                    parameters,
                    server,
                    ..RequestOptions::default()
                },
            ),
            Step::Json(method, path, content) => request(
                &client,
                method,
                path,
                RequestOptions {
                    server: php_array!["CONTENT_TYPE" => "application/json"],
                    content: Some(PhpString::from(content)),
                    ..RequestOptions::default()
                },
            ),
            Step::DisableReboot => {
                client.with_mut(|browser| browser.client_mut().disable_reboot());
                Outcome::None
            }
            Step::CsrfSet(id, value) => {
                in_request_context(&client, move |storage| {
                    call(storage, "setToken", &[Value::from(id), Value::from(value)]);
                    Outcome::None
                });
                Outcome::None
            }
            Step::CsrfHas(id) => in_request_context(&client, move |storage| {
                Outcome::Bool(call(storage, "hasToken", &[Value::from(id)]).is_truthy())
            }),
            Step::JarGet(name) => Outcome::Bool(
                client.with_mut(|browser| browser.get_cookie_jar().get(name, "/", None).is_some()),
            ),
            Step::LoginLink(path, user, password) => {
                let url = create_login_link(&client, path, user, password);
                let outcome = Outcome::Bools(
                    [format!("user={user}").as_str(), "hash=", "expires="]
                        .iter()
                        .map(|part| url.contains(part))
                        .collect(),
                );
                login_link = Some(url);
                outcome
            }
            Step::RequestLink => {
                let url = login_link.clone().expect("a login link");
                request(&client, "GET", &url, RequestOptions::default())
            }
            step @ (Step::Cookie(..)
            | Step::JarCookie(_)
            | Step::Expire(_)
            | Step::SaveCookie(_)
            | Step::RestoreCookie
            | Step::ChangePassword) => jar_step(&client, &step, &mut saved_cookie),
        })
        .collect()
}

/// The steps on the client's cookie jar, and [`Step::ChangePassword`];
/// `saved_cookie` is the cookie of the last [`Step::SaveCookie`].
fn jar_step(client: &SharedClient, step: &Step, saved_cookie: &mut Option<Cookie>) -> Outcome {
    match *step {
        Step::Cookie(name, value, seconds, path, domain) => {
            let cookie = Cookie::with(
                name,
                Some(value),
                Some(Expires::Int(php_value::clock::time() + seconds)),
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
        Step::ChangePassword => {
            super::remember_me_bundle::set_change_password(true);
            Outcome::None
        }
        _ => unreachable!("not a cookie jar step"),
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
            other => panic!("a step's outcome: {other}"),
        })
        .collect()
}

/// Asserts that `outcomes` are PHP's for the scenario `name` (cookie
/// values aside, which change from one run to the next).
pub fn assert_recorded(class: &str, name: &str, outcomes: &[Outcome]) {
    let expected: Vec<Outcome> = recorded(class, name).iter().map(Outcome::stable).collect();
    let actual: Vec<Outcome> = outcomes.iter().map(Outcome::stable).collect();
    assert_eq!(expected, actual, "{name}");
}
