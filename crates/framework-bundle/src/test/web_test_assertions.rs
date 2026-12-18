//! Port of Symfony\Bundle\FrameworkBundle\Test\BrowserKitAssertionsTrait.php
//! and DomCrawlerAssertionsTrait.php: the assertions a `WebTestCase` makes
//! on its client's last response, request, crawler, cookies and history.
//!
//! PHP keeps the client in a static of `getClient()`; here it is a
//! thread-local [`WebClient`], set with [`get_client`] (`Some(client)`). The
//! failure of a missing client names `WebTestCase` (PHP names the test
//! class, `__CLASS__` of the trait).
//! `HttpClientAssertionsTrait` is in [`super::http_client_assertions`];
//! this module re-exports it, so it is also `WebTestAssertionsTrait`,
//! which uses the three traits.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Test/BrowserKitAssertionsTrait.php Test/DomCrawlerAssertionsTrait.php Test/WebTestAssertionsTrait.php

use std::cell::{Cell, RefCell};

use php_value::Value;
use php_value::url::rawurldecode;
use symfony_browser_kit::test::constraint::{
    Browser, BrowserCookieValueSame, BrowserHasCookie, BrowserHistoryIsOnFirstPage,
    BrowserHistoryIsOnLastPage,
};
use symfony_browser_kit::{AbstractBrowser, Client};
use symfony_dom_crawler::crawler::Crawler;
use symfony_dom_crawler::test::constraint::{
    CrawlerAnySelectorTextContains, CrawlerAnySelectorTextSame, CrawlerSelectorAttributeValueSame,
    CrawlerSelectorCount, CrawlerSelectorExists, CrawlerSelectorTextContains,
    CrawlerSelectorTextSame,
};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::test::constraint as response_constraint;
use symfony_http_kernel::controller::ResponseHandle;

/// `use HttpClientAssertionsTrait;` of `WebTestAssertionsTrait`.
pub use super::http_client_assertions::*;
use super::phpunit::{
    AssertionError, BrowserKit, Constraint, DomCrawler, ErrorException, HttpFoundation, LogicalAnd,
    LogicalNot, assert_array_has_key, assert_array_not_has_key, assert_not_empty,
    assert_same_string, assert_that, fail,
};

/// The `WebTestCase` class, which `getClient()`'s failure names.
const WEB_TEST_CASE: &str = "Symfony\\Bundle\\FrameworkBundle\\Test\\WebTestCase";

/// What the assertions read of a client (`AbstractBrowser`).
pub trait WebClient {
    /// `getResponse()`: `None` is a falsy response.
    ///
    /// # Errors
    ///
    /// What `getResponse()` throws (no request made yet).
    fn get_response(&self) -> Result<Option<Response>, AssertionError>;

    /// `getRequest()`.
    ///
    /// # Errors
    ///
    /// What `getRequest()` throws.
    fn get_request(&self) -> Result<Option<Request>, AssertionError>;

    /// `getCrawler()`.
    ///
    /// # Errors
    ///
    /// What `getCrawler()` throws.
    fn get_crawler(&self) -> Result<Option<Crawler>, AssertionError>;

    /// Runs `f` on the browser (its cookie jar and history).
    fn with_browser(&mut self, f: &mut dyn FnMut(&mut (dyn Browser + 'static)));
}

fn thrown(error: impl std::error::Error + Send + Sync + 'static) -> AssertionError {
    AssertionError::Thrown(Box::new(error))
}

impl<C: Client<Request = RequestHandle, Response = ResponseHandle> + 'static> WebClient
    for AbstractBrowser<C>
{
    fn get_response(&self) -> Result<Option<Response>, AssertionError> {
        self.get_response().map(|r| Some(r.get())).map_err(thrown)
    }

    fn get_request(&self) -> Result<Option<Request>, AssertionError> {
        self.get_request().map(|r| Some(r.get())).map_err(thrown)
    }

    fn get_crawler(&self) -> Result<Option<Crawler>, AssertionError> {
        self.get_crawler().map(|c| Some(c.clone())).map_err(thrown)
    }

    fn with_browser(&mut self, f: &mut dyn FnMut(&mut (dyn Browser + 'static))) {
        f(self);
    }
}

thread_local! {
    static CLIENT: RefCell<Option<Box<dyn WebClient>>> = RefCell::new(None);
    static DEFAULT_VERBOSE_MODE: Cell<bool> = const { Cell::new(true) };
}

/// `getClient($newClient)`: sets (or with `None`, clears) the client.
pub fn get_client(new_client: Option<Box<dyn WebClient>>) {
    CLIENT.with(|client| *client.borrow_mut() = new_client);
}

/// `getClient()`, for `f`.
fn with_client<R>(
    f: impl FnOnce(&mut dyn WebClient) -> Result<R, AssertionError>,
) -> Result<R, AssertionError> {
    CLIENT.with(|client| match client.borrow_mut().as_deref_mut() {
        Some(client) => f(client),
        None => fail(format!(
            "A client must be set to make assertions on it. Did you forget to call \"{WEB_TEST_CASE}::createClient()\"?"
        )),
    })
}

/// `setBrowserKitAssertionsAsVerbose($verbose)`.
pub fn set_browser_kit_assertions_as_verbose(verbose: bool) {
    DEFAULT_VERBOSE_MODE.with(|mode| mode.set(verbose));
}

fn verbose_or_default(verbose: Option<bool>) -> bool {
    verbose.unwrap_or_else(|| DEFAULT_VERBOSE_MODE.with(Cell::get))
}

/// `getResponse()`.
fn get_response() -> Result<Response, AssertionError> {
    match with_client(|client| client.get_response())? {
        Some(response) => Ok(response),
        None => fail(
            "A client must have an HTTP Response to make assertions. Did you forget to make an HTTP request?",
        ),
    }
}

/// `getRequest()`.
fn get_request() -> Result<Request, AssertionError> {
    match with_client(|client| client.get_request())? {
        Some(request) => Ok(request),
        None => fail(
            "A client must have an HTTP Request to make assertions. Did you forget to make an HTTP request?",
        ),
    }
}

/// `getCrawler()`.
fn get_crawler() -> Result<Crawler, AssertionError> {
    match with_client(|client| client.get_crawler())? {
        Some(crawler) => Ok(crawler),
        None => fail(
            "A client must have a crawler to make assertions. Did you forget to make an HTTP request?",
        ),
    }
}

/// `assertThatForResponse($constraint, $message)`: a failure carries the
/// server's exception (`X-Debug-Exception`, `X-Debug-Exception-File`) as
/// its previous one.
///
/// # Errors
///
/// The constraint fails.
pub fn assert_that_for_response(
    constraint: &mut dyn Constraint<Response>,
    message: &str,
) -> Result<(), AssertionError> {
    let mut response = get_response()?;
    match assert_that(&mut response, constraint, message) {
        Err(AssertionError::ExpectationFailed { message, previous }) => {
            let headers = response.headers();
            let exception = headers
                .get("X-Debug-Exception", None)
                .filter(|m| php_value::string::truthy(m.as_bytes()));
            let file = headers
                .get("X-Debug-Exception-File", None)
                .filter(|f| php_value::string::truthy(f.as_bytes()));
            let previous = match (exception, file) {
                (Some(exception), Some(file)) => {
                    let mut parts = file.as_bytes().splitn(3, |&c| c == b':');
                    let path = parts.next().unwrap_or_default();
                    // `explode(':')[1]` as an int argument.
                    let line = parts
                        .next()
                        .and_then(|line| std::str::from_utf8(line).ok()?.trim().parse().ok())
                        .unwrap_or(0);
                    Some(ErrorException {
                        message: String::from_utf8_lossy(&rawurldecode(exception.as_bytes()))
                            .into_owned(),
                        file: String::from_utf8_lossy(&rawurldecode(path)).into_owned(),
                        line,
                    })
                }
                _ => previous,
            };
            Err(AssertionError::ExpectationFailed { message, previous })
        }
        other => other,
    }
}

/// `assertThatForClient($constraint, $message)`.
///
/// # Errors
///
/// The constraint fails.
pub fn assert_that_for_client(
    constraint: &mut dyn Constraint<dyn Browser>,
    message: &str,
) -> Result<(), AssertionError> {
    with_client(|client| {
        let mut result = Ok(());
        client.with_browser(&mut |browser| {
            result = assert_that(browser, constraint, message);
        });
        result
    })
}

/// `assertResponseIsSuccessful($message, $verbose)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_is_successful(
    message: &str,
    verbose: Option<bool>,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut HttpFoundation(response_constraint::ResponseIsSuccessful::new(
            verbose_or_default(verbose),
        )),
        message,
    )
}

/// `assertResponseStatusCodeSame($expectedCode, $message, $verbose)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_status_code_same(
    expected_code: i64,
    message: &str,
    verbose: Option<bool>,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut HttpFoundation(response_constraint::ResponseStatusCodeSame::new(
            expected_code,
            verbose_or_default(verbose),
        )),
        message,
    )
}

/// `assertResponseFormatSame($expectedFormat, $message, $verbose)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_format_same(
    expected_format: Option<&str>,
    message: &str,
    verbose: Option<bool>,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut HttpFoundation(response_constraint::ResponseFormatSame::new(
            get_request()?,
            expected_format,
            verbose_or_default(verbose),
        )),
        message,
    )
}

/// `assertResponseRedirects($expectedLocation, $expectedCode, $message,
/// $verbose)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_redirects(
    expected_location: Option<&str>,
    expected_code: Option<i64>,
    message: &str,
    verbose: Option<bool>,
) -> Result<(), AssertionError> {
    let verbose = verbose_or_default(verbose);

    let mut constraints: Vec<Box<dyn Constraint<Response>>> = vec![Box::new(HttpFoundation(
        response_constraint::ResponseIsRedirected::new(verbose),
    ))];
    if let Some(location) = expected_location.filter(|l| php_value::string::truthy(l.as_bytes())) {
        constraints.push(Box::new(HttpFoundation(
            response_constraint::ResponseHeaderLocationSame::new(get_request()?, location),
        )));
    }
    if let Some(code) = expected_code.filter(|&c| c != 0) {
        constraints.push(Box::new(HttpFoundation(
            response_constraint::ResponseStatusCodeSame::new(code, verbose),
        )));
    }

    // LogicalAnd describes its failure by exporting the whole response, body included, so it
    // cannot be used when $verbose asked for the body to be omitted; assert one by one instead
    if verbose && 1 < constraints.len() {
        constraints = vec![Box::new(LogicalAnd::from_constraints(constraints))];
    }

    for mut constraint in constraints {
        assert_that_for_response(constraint.as_mut(), message)?;
    }
    Ok(())
}

/// `assertResponseHasHeader($headerName, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_has_header(header_name: &str, message: &str) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut HttpFoundation(response_constraint::ResponseHasHeader::new(header_name)),
        message,
    )
}

/// `assertResponseNotHasHeader($headerName, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_not_has_header(
    header_name: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut LogicalNot::new(HttpFoundation(response_constraint::ResponseHasHeader::new(
            header_name,
        ))),
        message,
    )
}

/// `assertResponseHeaderSame($headerName, $expectedValue, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_header_same(
    header_name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut HttpFoundation(response_constraint::ResponseHeaderSame::new(
            header_name,
            expected_value,
        )),
        message,
    )
}

/// `assertResponseHeaderNotSame($headerName, $expectedValue, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_header_not_same(
    header_name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut LogicalNot::new(HttpFoundation(
            response_constraint::ResponseHeaderSame::new(header_name, expected_value),
        )),
        message,
    )
}

/// `assertResponseHasCookie($name, $path, $domain, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_has_cookie(
    name: &str,
    path: &str,
    domain: Option<&str>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut HttpFoundation(response_constraint::ResponseHasCookie::new(
            name, path, domain,
        )),
        message,
    )
}

/// `assertResponseNotHasCookie($name, $path, $domain, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_not_has_cookie(
    name: &str,
    path: &str,
    domain: Option<&str>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut LogicalNot::new(HttpFoundation(response_constraint::ResponseHasCookie::new(
            name, path, domain,
        ))),
        message,
    )
}

/// `assertResponseCookieValueSame($name, $expectedValue, $path, $domain,
/// $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_cookie_value_same(
    name: &str,
    expected_value: &str,
    path: &str,
    domain: Option<&str>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut LogicalAnd::from_constraints(vec![
            Box::new(HttpFoundation(response_constraint::ResponseHasCookie::new(
                name, path, domain,
            ))),
            Box::new(HttpFoundation(
                response_constraint::ResponseCookieValueSame::new(
                    name,
                    expected_value,
                    path,
                    domain,
                ),
            )),
        ]),
        message,
    )
}

/// `assertResponseIsUnprocessable($message, $verbose)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_response_is_unprocessable(
    message: &str,
    verbose: Option<bool>,
) -> Result<(), AssertionError> {
    assert_that_for_response(
        &mut HttpFoundation(response_constraint::ResponseIsUnprocessable::new(
            verbose_or_default(verbose),
        )),
        message,
    )
}

/// `assertBrowserHasCookie($name, $path, $domain, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_browser_has_cookie(
    name: &str,
    path: &str,
    domain: Option<&str>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_client(
        &mut BrowserKit(BrowserHasCookie::new(name, path, domain)),
        message,
    )
}

/// `assertBrowserNotHasCookie($name, $path, $domain, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_browser_not_has_cookie(
    name: &str,
    path: &str,
    domain: Option<&str>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_client(
        &mut LogicalNot::new(BrowserKit(BrowserHasCookie::new(name, path, domain))),
        message,
    )
}

/// `assertBrowserHistoryIsOnFirstPage($message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_browser_history_is_on_first_page(message: &str) -> Result<(), AssertionError> {
    assert_that_for_client(&mut BrowserKit(BrowserHistoryIsOnFirstPage), message)
}

/// `assertBrowserHistoryIsNotOnFirstPage($message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_browser_history_is_not_on_first_page(message: &str) -> Result<(), AssertionError> {
    assert_that_for_client(
        &mut LogicalNot::new(BrowserKit(BrowserHistoryIsOnFirstPage)),
        message,
    )
}

/// `assertBrowserHistoryIsOnLastPage($message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_browser_history_is_on_last_page(message: &str) -> Result<(), AssertionError> {
    assert_that_for_client(&mut BrowserKit(BrowserHistoryIsOnLastPage), message)
}

/// `assertBrowserHistoryIsNotOnLastPage($message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_browser_history_is_not_on_last_page(message: &str) -> Result<(), AssertionError> {
    assert_that_for_client(
        &mut LogicalNot::new(BrowserKit(BrowserHistoryIsOnLastPage)),
        message,
    )
}

/// `assertBrowserCookieValueSame($name, $expectedValue, $raw, $path,
/// $domain, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_browser_cookie_value_same(
    name: &str,
    expected_value: &str,
    raw: bool,
    path: &str,
    domain: Option<&str>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that_for_client(
        &mut LogicalAnd::from_constraints(vec![
            Box::new(BrowserKit(BrowserHasCookie::new(name, path, domain))),
            Box::new(BrowserKit(BrowserCookieValueSame::new(
                name,
                expected_value,
                raw,
                path,
                domain,
            ))),
        ]),
        message,
    )
}

/// `assertRequestAttributeValueSame($name, $expectedValue, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_request_attribute_value_same(
    name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that(
        &mut get_request()?,
        &mut HttpFoundation(response_constraint::RequestAttributeValueSame::new(
            name,
            expected_value,
        )),
        message,
    )
}

/// `assertRouteSame($expectedRoute, $parameters, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_route_same(
    expected_route: &str,
    parameters: &[(&str, &str)],
    message: &str,
) -> Result<(), AssertionError> {
    let route = HttpFoundation(response_constraint::RequestAttributeValueSame::new(
        "_route",
        expected_route,
    ));
    let mut constraint: Box<dyn Constraint<Request>> = Box::new(route);
    if !parameters.is_empty() {
        let mut constraints = vec![constraint];
        for (key, value) in parameters {
            constraints.push(Box::new(HttpFoundation(
                response_constraint::RequestAttributeValueSame::new(key, value),
            )));
        }
        constraint = Box::new(LogicalAnd::from_constraints(constraints));
    }

    assert_that(&mut get_request()?, constraint.as_mut(), message)
}

/// `assertSessionHasFlashMessage($messageType, $messages)`: a string or an
/// array of strings.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_session_has_flash_message(
    message_type: &str,
    messages: Value,
) -> Result<(), AssertionError> {
    let constraint =
        response_constraint::SessionHasFlashMessage::new(message_type, messages).map_err(thrown)?;
    assert_that(&mut get_request()?, &mut HttpFoundation(constraint), "")
}

/// `assertSelectorExists($selector, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_selector_exists(selector: &str, message: &str) -> Result<(), AssertionError> {
    assert_that(
        &mut get_crawler()?,
        &mut DomCrawler(CrawlerSelectorExists::new(selector)),
        message,
    )
}

/// `assertSelectorNotExists($selector, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_selector_not_exists(selector: &str, message: &str) -> Result<(), AssertionError> {
    assert_that(
        &mut get_crawler()?,
        &mut LogicalNot::new(DomCrawler(CrawlerSelectorExists::new(selector))),
        message,
    )
}

/// `assertSelectorCount($expectedCount, $selector, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_selector_count(
    expected_count: usize,
    selector: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that(
        &mut get_crawler()?,
        &mut DomCrawler(CrawlerSelectorCount::new(expected_count, selector)),
        message,
    )
}

/// `LogicalAnd::fromConstraints(new CrawlerSelectorExists($selector),
/// $constraint)` on the crawler.
fn assert_exists_and(
    selector: &str,
    constraint: Box<dyn Constraint<Crawler>>,
    message: &str,
) -> Result<(), AssertionError> {
    assert_that(
        &mut get_crawler()?,
        &mut LogicalAnd::from_constraints(vec![
            Box::new(DomCrawler(CrawlerSelectorExists::new(selector))),
            constraint,
        ]),
        message,
    )
}

/// `assertSelectorTextContains($selector, $text, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_selector_text_contains(
    selector: &str,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_exists_and(
        selector,
        Box::new(DomCrawler(CrawlerSelectorTextContains::new(selector, text))),
        message,
    )
}

/// `assertAnySelectorTextContains($selector, $text, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_any_selector_text_contains(
    selector: &str,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_exists_and(
        selector,
        Box::new(DomCrawler(CrawlerAnySelectorTextContains::new(
            selector, text,
        ))),
        message,
    )
}

/// `assertSelectorTextSame($selector, $text, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_selector_text_same(
    selector: &str,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_exists_and(
        selector,
        Box::new(DomCrawler(CrawlerSelectorTextSame::new(selector, text))),
        message,
    )
}

/// `assertAnySelectorTextSame($selector, $text, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_any_selector_text_same(
    selector: &str,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_exists_and(
        selector,
        Box::new(DomCrawler(CrawlerAnySelectorTextSame::new(selector, text))),
        message,
    )
}

/// `assertSelectorTextNotContains($selector, $text, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_selector_text_not_contains(
    selector: &str,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_exists_and(
        selector,
        Box::new(LogicalNot::new(DomCrawler(
            CrawlerSelectorTextContains::new(selector, text),
        ))),
        message,
    )
}

/// `assertAnySelectorTextNotContains($selector, $text, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_any_selector_text_not_contains(
    selector: &str,
    text: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_exists_and(
        selector,
        Box::new(LogicalNot::new(DomCrawler(
            CrawlerAnySelectorTextContains::new(selector, text),
        ))),
        message,
    )
}

/// `assertPageTitleSame($expectedTitle, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_page_title_same(expected_title: &str, message: &str) -> Result<(), AssertionError> {
    assert_selector_text_same("title", expected_title, message)
}

/// `assertPageTitleContains($expectedTitle, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_page_title_contains(
    expected_title: &str,
    message: &str,
) -> Result<(), AssertionError> {
    assert_selector_text_contains("title", expected_title, message)
}

/// `input[name="$fieldName"]`.
fn input(field_name: &str) -> String {
    format!("input[name=\"{field_name}\"]")
}

/// `assertInputValueSame($fieldName, $expectedValue, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_input_value_same(
    field_name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    let selector = input(field_name);
    assert_exists_and(
        &selector,
        Box::new(DomCrawler(CrawlerSelectorAttributeValueSame::new(
            &selector,
            "value",
            expected_value,
        ))),
        message,
    )
}

/// `assertInputValueNotSame($fieldName, $expectedValue, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_input_value_not_same(
    field_name: &str,
    expected_value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    let selector = input(field_name);
    assert_exists_and(
        &selector,
        Box::new(LogicalNot::new(DomCrawler(
            CrawlerSelectorAttributeValueSame::new(&selector, "value", expected_value),
        ))),
        message,
    )
}

/// `assertCheckboxChecked($fieldName, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_checkbox_checked(field_name: &str, message: &str) -> Result<(), AssertionError> {
    assert_selector_exists(&format!("{}:checked", input(field_name)), message)
}

/// `assertCheckboxNotChecked($fieldName, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_checkbox_not_checked(field_name: &str, message: &str) -> Result<(), AssertionError> {
    assert_selector_not_exists(&format!("{}:checked", input(field_name)), message)
}

/// `$node->form()->getValues()` of the form `form_selector` finds.
fn form_values(form_selector: &str) -> Result<php_value::PhpArray, AssertionError> {
    let node = get_crawler()?.filter(form_selector).map_err(thrown)?;
    assert_not_empty(&node, &format!("Form \"{form_selector}\" not found."))?;
    Ok(node.form(None, None).map_err(thrown)?.get_values())
}

/// `assertFormValue($formSelector, $fieldName, $value, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_form_value(
    form_selector: &str,
    field_name: &str,
    value: &str,
    message: &str,
) -> Result<(), AssertionError> {
    let values = form_values(form_selector)?;
    let message = if message.is_empty() {
        format!("Field \"{field_name}\" not found in form \"{form_selector}\".")
    } else {
        message.to_owned()
    };
    assert_array_has_key(field_name, &values, &message)?;
    let actual = values
        .get(&php_value::Key::from(field_name))
        .cloned()
        .unwrap_or(Value::Null);
    assert_same_string(value, &actual, "")
}

/// `assertNoFormValue($formSelector, $fieldName, $message)`.
///
/// # Errors
///
/// The assertion fails.
pub fn assert_no_form_value(
    form_selector: &str,
    field_name: &str,
    message: &str,
) -> Result<(), AssertionError> {
    let values = form_values(form_selector)?;
    let message = if message.is_empty() {
        format!("Field \"{field_name}\" has a value in form \"{form_selector}\".")
    } else {
        message.to_owned()
    };
    assert_array_not_has_key(field_name, &values, &message)
}
