//! Port of Symfony\Bundle\WebProfilerBundle\Tests\Controller\ProfilerControllerTest.php:
//! the tests that send requests to `WebProfilerBundleKernel`
//! (`web_profiler_bundle_kernel`) through a `KernelBrowser`. Each
//! response is also compared with PHP's (`data/functional.json`): its
//! status, `Content-Type`, `Cache-Control` and `Location`.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Controller/ProfilerControllerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use rstest::rstest;
use serde_json::Value as Json;
use symfony_browser_kit::{AbstractBrowser, RequestOptions};
use symfony_dom_crawler::{Crawler, Extracted};
use symfony_framework_bundle::kernel_browser::{KernelBrowser, KernelBrowserMethods as _};
use symfony_http_foundation::response::Response;
use symfony_http_kernel::kernel::KernelInterface;

use super::web_profiler_bundle_kernel::{CLASS, DATA, WebProfilerBundleKernel};

/// `new KernelBrowser(new WebProfilerBundleKernel())`.
pub fn client() -> AbstractBrowser<KernelBrowser> {
    client_of(false)
}

/// `new KernelBrowser(new WebProfilerBundleKernel($interceptRedirects))`.
fn client_of(intercept_redirects: bool) -> AbstractBrowser<KernelBrowser> {
    let kernel: Arc<dyn KernelInterface> = WebProfilerBundleKernel::create(intercept_redirects);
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

/// `$client->getResponse()`.
fn last_response(client: &AbstractBrowser<KernelBrowser>) -> Response {
    client
        .get_response()
        .expect("getResponse")
        .with(Clone::clone)
}

/// The last response, compared with PHP's for `test`.
pub fn response(client: &AbstractBrowser<KernelBrowser>, test: &str) -> Response {
    let response = last_response(client);
    assert_recorded(&DATA["tests"][test], &response, test);
    response
}

/// Compares `response` with the recorded one.
fn assert_recorded(expected: &Json, response: &Response, test: &str) {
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
            header(response, name),
            "{test}: {name}"
        );
    }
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

#[test]
fn testProfilerPageDoesNotDisableCspOfLaterRequests() {
    let test = "testProfilerPageDoesNotDisableCspOfLaterRequests";
    let mut client = client();
    client.disable_reboot();

    request(&mut client, "/_profiler/latest");
    request(&mut client, "/csp");

    let response = response(&client, test);
    let has_csp = response.headers().has("Content-Security-Policy");
    assert_eq!(DATA["tests"][test]["csp"].as_bool(), Some(has_csp));
    assert!(has_csp);
}

/// `provideRefererLinks()`.
#[rstest]
#[case::data_set_0(0, "http://localhost/form", true)]
#[case::data_set_1(1, "HTTPS://localhost/form", true)]
#[case::data_set_2(2, "javascript:alert(1)", false)]
#[case::data_set_3(3, " javascript:alert(1)", false)]
fn testPanelActionLinksToHttpRefererOnly(
    #[case] set: usize,
    #[case] referer: &str,
    #[case] is_linked: bool,
) {
    let test = "testPanelActionLinksToHttpRefererOnly";
    let recorded = &DATA["tests"][test][set];
    let mut client = client();

    let options = RequestOptions {
        server: php_array!["HTTP_REFERER" => referer],
        ..RequestOptions::default()
    };
    client.request("POST", "/", options).expect("request");
    let crawler = request(&mut client, "/_profiler/latest");

    assert_recorded(recorded, &last_response(&client), test);
    let links = crawler.filter("a.referer").expect("filter").count();
    assert_eq!(recorded["links"].as_u64(), u64::try_from(links).ok());
    assert_eq!(usize::from(is_linked), links);
}

/// `provideRedirectLocations()`.
#[rstest]
#[case::data_set_0(0, "http://localhost/target", true)]
#[case::data_set_1(1, "/target", true)]
#[case::data_set_2(2, "javascript:alert(1)", false)]
#[case::data_set_3(3, "javascript://%0aalert(1)", false)]
fn testToolbarRedirectLinksToHttpLocationOnly(
    #[case] set: usize,
    #[case] location: &str,
    #[case] is_linked: bool,
) {
    let test = "testToolbarRedirectLinksToHttpLocationOnly";
    let recorded = &DATA["tests"][test][set];
    let mut client = client_of(true);

    let options = RequestOptions {
        parameters: php_array!["location" => location],
        ..RequestOptions::default()
    };
    let crawler = client
        .request("GET", "/redirect", options)
        .expect("request");

    let response = last_response(&client);
    assert_recorded(recorded, &response, test);
    assert_eq!(200, response.get_status_code());

    let links = crawler.filter(".block-exception a").expect("filter");
    let links: Vec<String> = links
        .extract(&["href"])
        .into_iter()
        .map(|link| match link {
            Extracted::One(href) => href,
            Extracted::Many(_) => panic!("one attribute is asked for"),
        })
        .collect();
    assert_eq!(recorded["links"], serde_json::json!(links));
    if is_linked {
        assert_eq!(1, links.len());
    }
    for link in links {
        let link = link.to_ascii_lowercase();
        assert!(
            ["http://", "https://", "/"]
                .iter()
                .any(|p| link.starts_with(p))
        );
    }
}

#[test]
fn testToolbarIsLoadedWithTheNoncesOfThePage() {
    let test = "testToolbarIsLoadedWithTheNoncesOfThePage";
    let mut client = client();

    request(&mut client, "/");
    let response = response(&client, test);
    let content = response.get_content().expect("content").to_string_lossy();

    let nonce_after = |start: &str| {
        let (_, rest) = content.split_once(start).expect("a nonce");
        rest.split_once('"').expect("a nonce").0
    };
    let script_nonce = nonce_after("<script nonce=\"");
    let style_nonce = nonce_after("<link rel=\"stylesheet\" nonce=\"");

    let found = [
        format!("xhr.setRequestHeader('X-SymfonyProfiler-Script-Nonce', '{script_nonce}');"),
        format!("xhr.setRequestHeader('X-SymfonyProfiler-Style-Nonce', '{style_nonce}');"),
        format!("script.nonce = '{script_nonce}';"),
    ]
    .map(|needle| content.contains(&needle));
    assert_eq!(DATA["tests"][test]["found"], serde_json::json!(found));
    assert_eq!([true; 3], found);
}

/// Not in PHPUnit: the page of a source file, whose template reads the
/// constants of `Kernel`.
#[test]
fn a_booted_kernel_shows_a_source_file() {
    let mut client = client();

    request(&mut client, "/_profiler/open?file=composer.json&line=1");

    let response = last_response(&client);
    assert_eq!(200, response.get_status_code());
    assert!(content_contains(&client, "https://symfony.com/doc/8.2/"));
}

#[test]
fn testToolbarHasNoJavascriptUrl() {
    let test = "testToolbarHasNoJavascriptUrl";
    let mut client = client();

    request(&mut client, "/");
    let token = debug_token(&client);
    let crawler = request(&mut client, &format!("/_wdt/{token}"));

    response(&client, test);
    let count = |selector: &str| crawler.filter(selector).expect("filter").count() as u64;
    let clear = count("a.sf-toolbar-ajax-clear");
    let javascript = count("a[href^=\"javascript:\"]");
    let recorded = &DATA["tests"][test];
    assert_eq!(recorded["clear"].as_u64(), Some(clear));
    assert_eq!(recorded["javascript"].as_u64(), Some(javascript));
    assert_eq!((1, 0), (clear, javascript));
}

/// `provideProfileTypes()`.
#[rstest]
#[case::data_set_0(0, "request", "HTTP Requests", "Console Commands")]
#[case::data_set_1(1, "command", "Console Commands", "HTTP Requests")]
fn testSearchResultsLinkToTheOtherProfileType(
    #[case] set: usize,
    #[case] kind: &str,
    #[case] current_label: &str,
    #[case] other_label: &str,
) {
    let test = "testSearchResultsLinkToTheOtherProfileType";
    let recorded = &DATA["tests"][test][set];
    let mut client = client();

    let uri = format!("/_profiler/empty/search/results?limit=10&type={kind}");
    let crawler = request(&mut client, &uri);

    assert_recorded(recorded, &last_response(&client), test);
    for (key, selector, label) in [
        (
            "current",
            "nav.tab-navigation > a[aria-current=\"page\"]",
            current_label,
        ),
        (
            "other",
            "nav.tab-navigation > a:not([aria-current])",
            other_label,
        ),
    ] {
        let texts: Vec<String> = crawler
            .filter(selector)
            .expect("filter")
            .each(|link, _| link.text(None, false).expect("text"));
        assert_eq!(vec![label.to_owned()], texts);
        assert_eq!(recorded[key], serde_json::json!(texts));
    }
}
