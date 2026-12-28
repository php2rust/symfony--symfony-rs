//! The steps that only some tests take, as [`Step::With`]: the recorder's
//! closures (`oracle/recorders/security_bundle_functional_kernel.php`)
//! and its steps on the session, the page's form and the clock.
//!
//! Upstream: none

use std::cell::Cell;
use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_browser_kit::abstract_browser::{AbstractBrowser, RequestOptions};
use symfony_clock::php::DateTimeImmutable;
use symfony_clock::{Clock, NativeClock, PsrClockInterface};
use symfony_framework_bundle::kernel_browser::KernelBrowserMethods;
use symfony_framework_bundle::test::SharedClient;
use symfony_http_foundation::response::Response;
use symfony_security_core::authentication::token::TokenRef;
use symfony_security_core::user::in_memory_user::InMemoryUser;

use super::scenario::{Outcome, Step, private_service, request};

/// A step of its own.
pub fn with(step: impl FnOnce(&SharedClient) -> Outcome + 'static) -> Step {
    Step::With(Box::new(step))
}

/// A service of the client's container (`$client->getContainer()->get()`).
pub fn service(client: &SharedClient, id: &str) -> Value {
    client
        .with(KernelBrowserMethods::get_container)
        .expect("getContainer")
        .get(id)
        .unwrap_or_else(|e| panic!("get({id}): {e:?}"))
}

/// `$client->getContainer()->set($id, $service)`.
pub fn set_service(client: &SharedClient, id: &str, value: Value) {
    client
        .with(KernelBrowserMethods::get_container)
        .expect("getContainer")
        .set(id, value)
        .unwrap_or_else(|e| panic!("set({id}): {e:?}"));
}

/// The status of a response.
pub fn status_of(response: &Outcome) -> Outcome {
    Outcome::Int(response.status())
}

/// `$client->request($method, $path, $parameters)`: the status only, for a
/// page with a CSRF token.
pub fn status(method: &'static str, path: &'static str, parameters: PhpArray) -> Step {
    with(move |client| {
        status_of(&request(
            client,
            method,
            path,
            RequestOptions {
                parameters,
                ..RequestOptions::default()
            },
        ))
    })
}

/// `$client->submit($crawler->selectButton($button)->form($fields))`: the
/// status only.
pub fn submit_status(button: &'static str, fields: PhpArray) -> Step {
    with(move |client| {
        client.with_mut(|browser| {
            let form = browser
                .get_crawler()
                .expect("getCrawler")
                .select_button(button)
                .form(Some(&fields), None)
                .expect("form()");
            browser
                .submit(form, &PhpArray::new(), PhpArray::new())
                .expect("submit");
            Outcome::Int(
                browser
                    .get_response()
                    .expect("getResponse")
                    .with(Response::get_status_code),
            )
        })
    })
}

/// A value as a step's outcome.
fn value_outcome(value: &Value) -> Outcome {
    match value {
        Value::Null => Outcome::None,
        Value::Bool(b) => Outcome::Bool(*b),
        Value::Int(i) => Outcome::Int(*i),
        other => Outcome::Text(
            other
                .to_php_string()
                .expect("a string")
                .to_string_lossy()
                .into_owned(),
        ),
    }
}

/// `$client->getRequest()->getSession()->get($name)`.
pub fn session_value(client: &SharedClient, name: &str) -> Value {
    let request = client.with(|browser| browser.get_request().expect("getRequest").clone());
    request.with_mut(|r| {
        r.get_session()
            .expect("getSession")
            .get(name, Value::Null)
            .expect("get()")
    })
}

/// [`session_value`] as a step.
pub fn session_get(name: &'static str) -> Step {
    with(move |client| value_outcome(&session_value(client, name)))
}

/// `$crawler->selectButton($button)->form()[$field]->getValue()`.
pub fn form_value(button: &'static str, field: &'static str) -> Step {
    with(move |client| {
        let value = client.with(|browser| {
            let form = browser
                .get_crawler()
                .expect("getCrawler")
                .select_button(button)
                .form(None, None)
                .expect("form()");
            let entry = form.get(field).expect("the field");
            entry.as_field().expect("a field").get_value().clone()
        });
        value_outcome(&value)
    })
}

/// The token of the `security.token_storage` service.
pub fn token(client: &SharedClient) -> Option<TokenRef> {
    let storage = private_service(client, "security.token_storage");
    php2rs_rustfony_security_bundle::services::token_storage_of(&storage)
        .expect("a token storage")
        .get_token()
        .expect("getToken")
}

/// `$container->get('security.token_storage')->getToken()::class`.
pub fn token_class() -> Step {
    with(|client| Outcome::Text(token(client).expect("a token").class().to_owned()))
}

/// `$crawler->filter('input[name="_csrf_token"]')->attr('data-controller')`.
pub fn csrf_controller() -> Step {
    with(|client| {
        client
            .with(|browser| {
                browser
                    .get_crawler()
                    .expect("getCrawler")
                    .filter("input[name=\"_csrf_token\"]")
                    .expect("filter()")
                    .attr("data-controller", None)
                    .expect("attr()")
            })
            .map_or(Outcome::None, Outcome::Text)
    })
}

/// `$client->restart()`.
pub fn restart() -> Step {
    with(|client| {
        client.with_mut(AbstractBrowser::restart);
        Outcome::None
    })
}

/// `$client->loginUser(new InMemoryUser($name, $password, ['ROLE_USER']),
/// $firewall, $attributes)`.
pub fn login_user(
    name: &'static str,
    password: Option<&'static str>,
    firewall: &'static str,
    attributes: PhpArray,
) -> Step {
    with(move |client| {
        let user = InMemoryUser::new(Some(name), password, vec!["ROLE_USER".to_owned()], true)
            .expect("a user");
        client
            .with_mut(|browser| browser.login_user(Arc::new(user), firewall, attributes))
            .expect("loginUser");
        Outcome::None
    })
}

/// 2037-01-01 00:00:00 UTC, the time that the tests of the clock mock.
pub const YEAR_2037: i64 = 2_114_380_800;

thread_local! {
    /// The mocked time of the test that runs in this thread.
    static MOCKED: Cell<Option<i64>> = const { Cell::new(None) };
}

/// The global clock of the tests: the real time, but for a test that
/// mocks it. Upstream's `ClockSensitiveTrait::mockTime()` replaces the
/// clock of the whole process, where Rust runs other tests at the same
/// time.
#[derive(Debug)]
struct TestClock;

impl PsrClockInterface for TestClock {
    fn now(&self) -> DateTimeImmutable {
        MOCKED.get().map_or_else(
            || PsrClockInterface::now(&NativeClock::new(None).expect("a clock")),
            |time| DateTimeImmutable::create_from_timestamp(time).expect("a date"),
        )
    }
}

/// `self::mockTime()` to a timestamp; `None` for the real time.
pub fn set_time(time: Option<i64>) {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| Clock::set_psr(Arc::new(TestClock)));
    MOCKED.set(time);
}

/// [`set_time`] as a step.
pub fn mock_time(time: i64) -> Step {
    with(move |_| {
        set_time(Some(time));
        Outcome::None
    })
}

/// The page or the URL without its CSRF tokens, which are random:
/// `_csrf_token=...` and `name="_csrf_token" value="..."`.
pub fn mask_csrf(text: &str) -> String {
    let mut out = text.to_owned();
    for (mark, ends) in [
        ("_csrf_token=", &['&', '"', '<', ' '][..]),
        ("name=\"_csrf_token\" value=\"", &['"'][..]),
    ] {
        let mut masked = String::new();
        let mut rest = out.as_str();
        while let Some(at) = rest.find(mark) {
            let (head, tail) = rest.split_at(at + mark.len());
            masked.push_str(head);
            masked.push_str("TOKEN");
            rest = &tail[tail.find(ends).unwrap_or(tail.len())..];
        }
        masked.push_str(rest);
        out = masked;
    }
    out
}
