//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\ConfigureContainerTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the
//! `ConfigureContainer` test case (`functional_app`);
//! `ConfigureContainerController` and `Greeter` are in
//! `functional_controllers`.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/ConfigureContainerTest.php
#![allow(non_snake_case)]

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::kernel_browser::KernelBrowserMethods as _;
use php2rs_rustfony_framework_bundle::test::TestContainer;
use php2rs_rustfony_framework_bundle::test::web_test_case::SharedClient;
use symfony_browser_kit::Error as BrowserError;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::service_object::call_method;
use symfony_dom_crawler::crawler::Crawler;

use super::functional_app::{Case, with_test_case};
use super::functional_client::{answer, boot, client, request};
use super::functional_controllers::{GREETER, configure_container_program, greeter};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\ConfigureContainerTest";

const URI: &str = "/configure_container";

/// `greeterConfigurator($greeting, &$calls)`.
fn greeter_configurator(greeting: &'static str, calls: &Arc<AtomicI64>) -> Value {
    let calls = Arc::clone(calls);
    Closure::object(move |arguments: &[Value]| {
        calls.fetch_add(1, Ordering::SeqCst);
        let container = arguments
            .first()
            .and_then(TestContainer::from_value)
            .expect("the test container");
        container.set(GREETER, greeter(greeting))?;
        Ok(Value::Null)
    })
}

/// `['test_case' => 'ConfigureContainer', 'configure_container' =>
/// $configurator]`.
fn options(configurator: Value) -> PhpArray {
    php_array!["test_case" => "ConfigureContainer", "configure_container" => configurator]
}

/// A test with the client whose configurator counts its `$calls`.
fn with_client(name: &str, test: impl FnOnce(&Case, &SharedClient, &AtomicI64)) {
    symfony_http_kernel::program::declare(configure_container_program());
    with_test_case(CLASS, name, |case| {
        let calls = Arc::new(AtomicI64::new(0));
        let client = client(case, &options(greeter_configurator("fake", &calls)));
        test(case, &client, &calls);
    });
}

fn get(client: &SharedClient) -> String {
    request(client, "GET", URI).1
}

/// `$client->request('GET', '/configure_container')`.
fn crawl(client: &SharedClient) -> Crawler {
    client.with_mut(|browser| {
        browser
            .request("GET", URI, RequestOptions::default())
            .expect("request")
    })
}

/// `$client->request(...)->filter('p')->text()`.
fn greeting(client: &SharedClient) -> String {
    crawl(client)
        .filter("p")
        .expect("filter")
        .text(None, true)
        .expect("text")
}

fn assert_fake(content: &str) {
    assert!(content.contains("<p>fake</p>"), "{content}");
}

#[test]
fn testTheServiceIsReplacedOnTheFirstRequest() {
    with_client("testReplacedOnTheFirst", |_, client, calls| {
        assert_fake(&get(client));
        assert_eq!(1, calls.load(Ordering::SeqCst));
    });
}

#[test]
fn testTheServiceIsStillReplacedAfterAReboot() {
    with_client("testReplacedAfterAReboot", |_, client, calls| {
        assert_fake(&get(client));

        assert_fake(&get(client));
        assert_eq!(2, calls.load(Ordering::SeqCst));
    });
}

#[test]
fn testTheServiceIsStillReplacedAfterFollowingALink() {
    with_client("testReplacedAfterALink", |_, client, calls| {
        let crawler = crawl(client);
        let link = crawler.select_link("Next").link("get").expect("link");
        client
            .with_mut(|browser| browser.click(link, PhpArray::new()).map(drop))
            .expect("click");

        assert_fake(&answer(client).1);
        assert_eq!(2, calls.load(Ordering::SeqCst));
    });
}

#[test]
fn testTheConfiguratorIsNotReappliedWhenRebootIsDisabled() {
    with_client("testNotReapplied", |_, client, calls| {
        client.with_mut(|browser| browser.client_mut().disable_reboot());

        get(client);
        assert_fake(&get(client));
        assert_eq!(1, calls.load(Ordering::SeqCst));
    });
}

#[test]
fn testTheServiceIsReplacedAfterTheKernelIsShutDown() {
    with_client("testReplacedAfterShutDown", |case, client, calls| {
        case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

        let greetings = [greeting(client), greeting(client), greeting(client)];

        assert_eq!(
            ["fake", "fake", "fake"],
            greetings.each_ref().map(String::as_str)
        );
        assert_eq!(4, calls.load(Ordering::SeqCst));
    });
}

#[test]
fn testTheServiceIsReplacedAfterTheKernelIsShutDownWhenRebootIsDisabled() {
    with_client(
        "testReplacedAfterShutDownNoReboot",
        |case, client, calls| {
            client.with_mut(|browser| browser.client_mut().disable_reboot());
            case.ensure_kernel_shutdown().expect("ensureKernelShutdown");

            let greetings = [greeting(client), greeting(client)];

            assert_eq!(["fake", "fake"], greetings.each_ref().map(String::as_str));
            assert_eq!(2, calls.load(Ordering::SeqCst));
        },
    );
}

#[test]
fn testTheOptionIsNotForwardedToCreateKernel() {
    with_client("testNotForwarded", |case, client, _| {
        let options = case.hooks().kernel_options();
        assert!(options.get(&Key::from("configure_container")).is_none());
        assert_eq!(
            Some(&Value::from("ConfigureContainer")),
            options.get(&Key::from("test_case"))
        );
        let greeter = client
            .with_mut(|browser| browser.get_container()?.get(GREETER))
            .expect("the greeter");
        assert_eq!(
            Value::from("fake"),
            call_method(&greeter, "greet", &[]).expect("greet")
        );
    });
}

#[test]
fn testANonClosureIsRejected() {
    with_test_case(CLASS, "testANonClosureIsRejected", |case| {
        let error = case
            .create_client(&options(Value::from("not a closure")), &PhpArray::new())
            .map(drop)
            .expect_err("InvalidArgumentException");
        assert_eq!("InvalidArgumentException", error.class());
        assert_eq!(
            "The \"configure_container\" option must be a closure, \"string\" given.",
            error.message()
        );
    });
}

#[test]
fn testBootingTheKernelFirstPointsToTheOption() {
    with_test_case(CLASS, "testBootingTheKernelFirst", |case| {
        let options = php_array!["test_case" => "ConfigureContainer"];
        boot(case, &options);

        let error = case
            .create_client(&options, &PhpArray::new())
            .map(drop)
            .expect_err("LogicException");
        assert_eq!("LogicException", error.class());
        assert!(
            error.message().contains("To set up services before the requests, use the \"configure_container\" option instead."),
            "{error}"
        );
    });
}

#[test]
fn testInsulatingRequestsIsRejected() {
    with_client("testInsulatingIsRejected", |_, client, _| {
        let error = client
            .with_mut(|browser| browser.insulate(true))
            .expect_err("LogicException");
        assert!(
            matches!(
                &error,
                BrowserError::Logic(message) if message == "Cannot insulate requests when a container configurator is registered, as closures cannot be passed to the insulated process."
            ),
            "{error}"
        );
    });
}
