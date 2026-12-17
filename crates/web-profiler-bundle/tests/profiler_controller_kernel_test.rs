//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Controller\ProfilerControllerTest.php:
//! the tests that send requests to `WebProfilerBundleKernel`
//! (`web_profiler_bundle_kernel`) through a `KernelBrowser`. Each
//! response is also compared with PHP's (`data/functional.json`): its
//! status, `Content-Type`, `Cache-Control` and `Location`.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Controller/ProfilerControllerTest.php

use std::sync::Arc;

use php_value::PhpArray;
use symfony_browser_kit::{AbstractBrowser, RequestOptions};
use symfony_dom_crawler::Crawler;
use symfony_framework_bundle::kernel_browser::KernelBrowser;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::kernel::KernelInterface;

use super::web_profiler_bundle_kernel::{CLASS, DATA, WebProfilerBundleKernel};

/// `new KernelBrowser(new WebProfilerBundleKernel())`.
pub fn client() -> AbstractBrowser<KernelBrowser> {
    let kernel: Arc<dyn KernelInterface> = WebProfilerBundleKernel::create();
    KernelBrowser::browser(CLASS, kernel, &PhpArray::new(), None, None)
}

/// `$client->request($method, $uri)`.
pub fn request(client: &mut AbstractBrowser<KernelBrowser>, uri: &str) -> Crawler {
    client
        .request("GET", uri, RequestOptions::default())
        .expect("request")
}

/// A response header.
fn header(response: &Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name, None)
        .map(|v| v.to_string_lossy().into_owned())
}

/// The last response, compared with PHP's for `test`.
pub fn response(client: &AbstractBrowser<KernelBrowser>, test: &str) -> Response {
    let response = client
        .get_response()
        .expect("getResponse")
        .with(Clone::clone);
    let expected = &DATA["tests"][test];
    assert_eq!(
        expected["status"].as_i64(),
        Some(response.get_status_code()),
        "{test}: status"
    );
    for (key, name) in [
        ("content_type", "Content-Type"),
        ("cache_control", "Cache-Control"),
    ] {
        assert_eq!(
            expected[key].as_str().map(str::to_owned),
            header(&response, name),
            "{test}: {name}"
        );
    }
    response
}

#[test]
fn testHomeActionRedirect() {
    let mut client = client();

    request(&mut client, "/_profiler/");

    let response = response(&client, "testHomeActionRedirect");
    assert_eq!(302, response.get_status_code());
    assert_eq!(
        Some("/_profiler/empty/search/results?limit=10".to_owned()),
        header(&response, "Location")
    );
}

/// Whether the last response's content has `needle`.
fn content_contains(client: &AbstractBrowser<KernelBrowser>, needle: &str) -> bool {
    client.get_response().expect("getResponse").with(|r| {
        r.get_content()
            .is_some_and(|c| c.to_string_lossy().contains(needle))
    })
}

/// The last response's `X-Debug-Token`.
fn debug_token(client: &AbstractBrowser<KernelBrowser>) -> String {
    let response = client
        .get_response()
        .expect("getResponse")
        .with(Clone::clone);
    header(&response, "x-debug-token").expect("x-debug-token")
}

#[test]
fn testPanelActionWithLatestTokenWhenNoTokensExist() {
    let test = "testPanelActionWithLatestTokenWhenNoTokensExist";
    let mut client = client();

    request(&mut client, "/_profiler/latest");

    response(&client, test);
    let found = content_contains(&client, "No profiles found.");
    assert_eq!(DATA["tests"][test]["found"].as_bool(), Some(found));
    assert!(found);
}

#[test]
fn testPanelActionWithLatestToken() {
    let test = "testPanelActionWithLatestToken";
    let mut client = client();

    request(&mut client, "/");
    request(&mut client, "/_profiler/latest");

    response(&client, test);
    let found = content_contains(&client, "kernel::homepageController");
    assert_eq!(DATA["tests"][test]["found"].as_bool(), Some(found));
    assert!(found);
}

#[test]
fn testPanelActionWithoutValidToken() {
    let test = "testPanelActionWithoutValidToken";
    let mut client = client();

    request(&mut client, "/_profiler/this-token-does-not-exist");

    response(&client, test);
    let found = content_contains(
        &client,
        "Token &quot;this-token-does-not-exist&quot; not found.",
    );
    assert_eq!(DATA["tests"][test]["found"].as_bool(), Some(found));
    assert!(found);
}

#[test]
fn testPanelActionWithWrongPanel() {
    let mut client = client();

    request(&mut client, "/");
    request(
        &mut client,
        "/_profiler/latest?panel=this-panel-does-not-exist",
    );

    let response = response(&client, "testPanelActionWithWrongPanel");
    assert_eq!(404, response.get_status_code());
}

#[test]
fn testPanelActionWithValidPanelAndToken() {
    let test = "testPanelActionWithValidPanelAndToken";
    let mut client = client();

    request(&mut client, "/");
    let crawler = request(&mut client, "/_profiler/latest?panel=router");

    response(&client, test);
    let value = crawler
        .filter(".metrics .metric .value")
        .expect("filter")
        .eq(0)
        .text(None, true)
        .expect("text");
    assert_eq!(DATA["tests"][test]["value"].as_str(), Some(value.as_str()));
    assert_eq!("_", value);
}

#[test]
fn testToolbarStylesheetAction() {
    let mut client = client();

    request(&mut client, "/_wdt/styles");

    let response = response(&client, "testToolbarStylesheetAction");

    assert_eq!(200, response.get_status_code());
    assert_eq!(
        Some("text/css; charset=UTF-8".to_owned()),
        header(&response, "Content-Type")
    );
    assert_eq!(
        Some("max-age=600, private".to_owned()),
        header(&response, "Cache-Control")
    );
}

#[test]
fn testSearchBarActionDefaultPage() {
    let test = "testSearchBarActionDefaultPage";
    let mut client = client();

    let crawler = request(&mut client, "/_profiler/search_bar");

    let response = response(&client, test);
    assert_eq!(200, response.get_status_code());

    for search_criteria in ["ip", "status_code", "url", "token", "start", "end"] {
        let input = crawler
            .filter(&format!("form input[name=\"{search_criteria}\"]"))
            .expect("filter")
            .text(None, true)
            .expect("text");
        assert_eq!(
            DATA["tests"][test]["inputs"][search_criteria].as_str(),
            Some(input.as_str())
        );
        assert_eq!("", input);
    }
}

#[test]
fn testSearchActionWithToken() {
    let mut client = client();

    request(&mut client, "/");
    let token = debug_token(&client);
    request(&mut client, &format!("/_profiler/search?token={token}"));

    let response = response(&client, "testSearchActionWithToken");
    assert_eq!(302, response.get_status_code());
    assert_eq!(
        Some(format!("/_profiler/{token}")),
        header(&response, "Location")
    );
    assert_eq!(
        DATA["tests"]["testSearchActionWithToken"]["location"].as_str(),
        Some("/_profiler/TOKEN")
    );
}

#[test]
fn testSearchActionWithoutToken() {
    let test = "testSearchActionWithoutToken";
    let mut client = client();
    client.follow_redirects(true);

    request(&mut client, "/");
    let token = debug_token(&client);
    request(
        &mut client,
        "/_profiler/search?ip=&method=GET&status_code=&url=&token=&start=&end=&limit=10",
    );

    response(&client, test);
    let results_found = content_contains(&client, "results found");
    let link = content_contains(
        &client,
        &format!("<a href=\"/_profiler/{token}\">{token}</a>"),
    );
    assert_eq!(
        DATA["tests"][test]["results_found"].as_bool(),
        Some(results_found)
    );
    assert_eq!(DATA["tests"][test]["link"].as_bool(), Some(link));
    assert!(results_found);
    assert!(link);
}
