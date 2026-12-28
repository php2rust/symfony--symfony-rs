//! What `FrameworkBundle`'s functional tests do again and again with a
//! client: make one, send a request, read a service and the message of a
//! failed assertion.
//!
//! Upstream: none

use std::fmt::Debug;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::test::phpunit::AssertionError;
use php2rs_rustfony_framework_bundle::test::web_test_case::SharedClient;
use symfony_browser_kit::abstract_browser::RequestOptions;
use symfony_dependency_injection::container_interface::InvalidBehavior;

use super::functional_app::Case;

/// `createClient($options)`.
pub fn client(case: &Case, options: &PhpArray) -> SharedClient {
    case.create_client(options, &PhpArray::new())
        .unwrap_or_else(|e| panic!("createClient: {e}"))
}

/// `createClient(['test_case' => $testCase])`.
pub fn client_of(case: &Case, test_case: &str) -> SharedClient {
    client(case, &php_array!["test_case" => test_case])
}

/// `$client->request($method, $path)`, then the response's status and
/// content.
pub fn request(client: &SharedClient, method: &str, path: &str) -> (i64, String) {
    request_with(client, method, path, RequestOptions::default())
}

/// [`request`] with parameters, server variables or content.
pub fn request_with(
    client: &SharedClient,
    method: &str,
    path: &str,
    options: RequestOptions,
) -> (i64, String) {
    client.with_mut(|browser| {
        if let Err(error) = browser.request(method, path, options) {
            panic!("{method} {path}: {error}");
        }
    });
    answer(client)
}

/// `$client->followRedirect()`, then the response's status and content.
pub fn follow_redirect(client: &SharedClient) -> (i64, String) {
    client.with_mut(|browser| {
        if let Err(error) = browser.follow_redirect() {
            panic!("followRedirect: {error}");
        }
    });
    answer(client)
}

/// The status and the content of `$client->getResponse()`.
pub fn answer(client: &SharedClient) -> (i64, String) {
    client.with_mut(|browser| {
        browser
            .get_response()
            .unwrap_or_else(|e| panic!("getResponse: {e}"))
            .with(|response| {
                (
                    response.get_status_code(),
                    response
                        .get_content()
                        .map_or_default(|content| content.to_string_lossy().into_owned()),
                )
            })
    })
}

/// `self::bootKernel($options)`.
pub fn boot(case: &Case, options: &PhpArray) {
    if let Err(error) = case.boot_kernel(options) {
        panic!("bootKernel: {error}");
    }
}

/// `self::getContainer()->get($id)`.
pub fn service(case: &Case, id: &str) -> Value {
    case.with_test_container(|container| container.get(id, InvalidBehavior::Exception))
        .unwrap_or_else(|e| panic!("{id}: {e}"))
        .unwrap_or_else(|| panic!("{id}: no service"))
}

/// The message of the `AssertionFailedError` that `result` is.
pub fn assertion_failure<T: Debug>(result: Result<T, AssertionError>) -> String {
    match result {
        Err(error) if error.is_assertion_failed() => error.message(),
        other => panic!("AssertionFailedError expected: {other:?}"),
    }
}

/// The `symfony` program as what starts the console, until this is
/// dropped: the entries that the tests of the hints of a command write in
/// `$_SERVER`.
pub struct SymfonyCli;

impl SymfonyCli {
    const COMMAND: &str = "SYMFONY_CLI_CONSOLE_COMMAND";
    /// The entries with the console's script: a file that exists.
    const SCRIPTS: [&str; 2] = ["SCRIPT_FILENAME", "SYMFONY_CLI_CONSOLE_SCRIPT"];

    /// Writes the entries.
    #[must_use]
    pub fn start() -> Self {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/functional_client.rs");
        symfony_console::env::set_server(Self::COMMAND, Some("[\"symfony\",\"console\"]"));
        for name in Self::SCRIPTS {
            symfony_console::env::set_server(name, Some(script));
        }
        Self
    }
}

impl Drop for SymfonyCli {
    fn drop(&mut self) {
        symfony_console::env::set_server(Self::COMMAND, None);
        for name in Self::SCRIPTS {
            symfony_console::env::set_server(name, None);
        }
    }
}

/// `$display` without the `//` of its comment blocks and with one space
/// for each run of white space.
pub fn without_comment_marks(display: &str) -> String {
    display
        .lines()
        .map(|line| {
            let line = line.trim_start();
            line.strip_prefix("//").unwrap_or(line)
        })
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}
