//! What the tests write as `new MockHttpClient(function () use
//! (&$requests) { $requests[] = …; return new MockResponse(…); })`.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_client::{
    CachingHttpClient, HttpClientInterface, MockHttpClient, MockResponse, ResponseFactory, Returned,
};
use symfony_cache::{ArrayAdapter, TagAwareAdapter};

/// `$requests`.
pub type Log<T> = Arc<Mutex<Vec<T>>>;

/// A mock client that logs `$log($url, $options)` of each request and
/// answers with `$answer(\count($requests), $url, $options)`.
pub fn recorder<T: Send + 'static>(
    log: impl Fn(&str, &PhpArray) -> T + Send + Sync + 'static,
    answer: impl Fn(usize, &str, &PhpArray) -> Arc<MockResponse> + Send + Sync + 'static,
) -> (Log<T>, MockHttpClient) {
    let entries = Log::<T>::default();
    let written = Arc::clone(&entries);
    let client = MockHttpClient::with_factory(ResponseFactory::callback(move |_, url, options| {
        let url = String::from_utf8_lossy(url);
        let entry = log(&url, options);
        let number = {
            let mut entries = written.lock().unwrap();
            entries.push(entry);
            entries.len()
        };
        Ok(Returned::from(answer(number, &url, options)))
    }));
    (entries, client)
}

/// `$options['normalized_headers'][$name][0] ?? null`.
pub fn sent_header(options: &PhpArray, name: &str) -> Option<String> {
    match options.get(&Key::from("normalized_headers"))? {
        Value::Array(headers) => match headers.get(&Key::from(name))? {
            Value::Array(lines) => lines.values().next()?.as_string().map(ToString::to_string),
            _ => None,
        },
        _ => None,
    }
}

/// `$options[$name] ?? null` as a string.
pub fn option(options: &PhpArray, name: &str) -> Option<String> {
    options
        .get(&Key::from(name))?
        .as_string()
        .map(ToString::to_string)
}

/// The URL, and the `Authorization`, `Cookie` and `auth_ntlm` sent to it.
pub type Credentials = (String, Option<String>, Option<String>, Option<String>);

pub fn credentials(url: &str, options: &PhpArray) -> Credentials {
    (
        url.to_owned(),
        sent_header(options, "authorization"),
        sent_header(options, "cookie"),
        option(options, "auth_ntlm"),
    )
}

/// A row of [`credentials`].
pub fn sent(url: &str, [authorization, cookie, ntlm]: [Option<&str>; 3]) -> Credentials {
    (
        url.to_owned(),
        authorization.map(str::to_owned),
        cookie.map(str::to_owned),
        ntlm.map(str::to_owned),
    )
}

/// `new MockResponse('', ['http_code' => 302, 'redirect_url' => $url])`.
pub fn redirect_to(url: &str) -> Arc<MockResponse> {
    MockResponse::new("", php_array!["http_code" => 302, "redirect_url" => url])
}

/// `new MockResponse('OK')`.
pub fn ok() -> Arc<MockResponse> {
    MockResponse::new("OK", PhpArray::new())
}

/// `new CachingHttpClient($client, new TagAwareAdapter(new
/// ArrayAdapter()))`.
pub fn caching<C: HttpClientInterface + 'static>(
    client: C,
) -> CachingHttpClient<C, TagAwareAdapter> {
    let cache = TagAwareAdapter::new(Arc::new(ArrayAdapter::new()), None, None);
    CachingHttpClient::new(client, Arc::new(cache), PhpArray::new(), true, Some(86400)).unwrap()
}

/// `['headers' => [$name => $value]]`.
pub fn header(name: &str, value: impl Into<Value>) -> PhpArray {
    let value: Value = value.into();
    php_array!["headers" => php_array![name => value]]
}

/// `$options + $more`.
pub fn plus(mut options: PhpArray, more: &PhpArray) -> PhpArray {
    for (name, value) in more.iter() {
        if options.get(name).is_none() {
            options.insert(name.clone(), value.clone());
        }
    }
    options
}

/// The URL, `cafile`, `proxy`, `timeout`, `max_redirects` and `Accept`
/// lines of a request.
pub fn applied(url: &str, options: &PhpArray) -> PhpArray {
    let option = |name| {
        options
            .get(&Key::from(name))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let Value::Array(headers) = option("normalized_headers") else {
        panic!("the normalized headers");
    };
    php_array![
        url,
        option("cafile"),
        option("proxy"),
        option("timeout"),
        option("max_redirects"),
        headers.get(&Key::from("accept")).unwrap().clone(),
    ]
}

/// `testDecoratedClientAppliesItsDefaultOptions()` of the decorators that
/// follow the redirects themselves; `$decorate` makes the decorator.
macro_rules! decorated_client_applies_its_default_options {
    ($decorate:path) => {{
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};

        use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
        use php2rs_rustfony_http_client::{HttpClientInterface as _, MockHttpClient, ScopingHttpClient};

        use crate::http_client_test_case::{closure, request};
        use crate::recorder::{applied, header, ok, plus, recorder, redirect_to};

        const URL: &str = "https://104.26.14.6/";

        fn mock() -> (crate::recorder::Log<PhpArray>, MockHttpClient) {
            recorder(applied, |number, _, _| {
                if number % 2 == 1 {
                    redirect_to("https://104.26.14.7/")
                } else {
                    ok()
                }
            })
        }

        let (requests, mock_client) = mock();
        let defaults = php_array![
            "cafile" => "/path/to/ca.pem",
            "proxy" => "http://proxy.example:3128",
            "timeout" => 7,
        ];
        let defaults = plus(defaults, &header("Accept", "application/json"));
        let client = $decorate(mock_client.with_options(defaults).unwrap());
        request(&client, "GET", URL, PhpArray::new())
            .get_content(true)
            .unwrap();

        let json = || php_array!["Accept: application/json"];
        let proxy = "http://proxy.example:3128";
        assert_eq!(
            vec![
                php_array![URL, "/path/to/ca.pem", proxy, 7.0, 0, json()],
                php_array!["https://104.26.14.7/", "/path/to/ca.pem", proxy, 7.0, 0, json()],
            ],
            *requests.lock().unwrap()
        );

        let any = || php_array!["Accept: */*"];
        let (requests, mock_client) = mock();
        let cafile = php_array!["cafile" => "/path/to/ca.pem"];
        let client =
            $decorate(ScopingHttpClient::for_base_uri(mock_client, URL, cafile, None).unwrap());
        request(&client, "GET", URL, PhpArray::new())
            .get_content(true)
            .unwrap();
        assert_eq!(
            vec![
                php_array![URL, "/path/to/ca.pem", Value::Null, 60.0, 0, any()],
                php_array!["https://104.26.14.7/", Value::Null, Value::Null, 60.0, 0, any()],
            ],
            *requests.lock().unwrap()
        );

        let (requests, mock_client) = mock();
        let progress = Arc::new(AtomicBool::new(false));
        let called = Arc::clone(&progress);
        let client = $decorate(mock_client)
            .with_options(php_array![
                "max_redirects" => 0,
                "user_data" => "foo",
                "on_progress" => closure(move |_| {
                    called.store(true, Ordering::SeqCst);
                    Ok(Value::Null)
                }),
            ])
            .unwrap();
        let response = request(&client, "GET", URL, PhpArray::new());
        assert_eq!(302, response.get_status_code().unwrap());
        assert_eq!(Value::from("foo"), response.get_info(Some("user_data")));
        assert!(progress.load(Ordering::SeqCst));
        assert_eq!(
            vec![php_array![URL, Value::Null, Value::Null, 60.0, 0, any()]],
            *requests.lock().unwrap()
        );
    }};
}

/// `testDecoratedClientAppliesItsDefaultMaxRedirects()` of the same
/// decorators: `$log($url, $options)` is logged for each request, and
/// `$expected` has the five logs.
macro_rules! decorated_client_applies_its_default_max_redirects {
    ($decorate:path, $log:path, $expected:expr) => {{
        use php2rs_compatibility_tools::value::{PhpArray, php_array};
        use php2rs_rustfony_http_client::{HttpClientInterface as _, ScopingHttpClient};

        use crate::http_client_test_case::request;
        use crate::recorder::{recorder, redirect_to};


        const URL: &str = "https://104.26.14.6/";
        let [first, second, third, fourth, fifth] = $expected;

        let max = |max_redirects: i64| php_array!["max_redirects" => max_redirects];
        let mock = |max_redirects| {
            let (requests, client) =
                recorder($log, |_, _, _| redirect_to("https://104.26.14.7/"));
            (requests, client.with_options(max(max_redirects)).unwrap())
        };

        let (requests, client) = mock(0);
        let client = $decorate(client);
        let response = request(&client, "GET", URL, PhpArray::new());
        assert_eq!(302, response.get_status_code().unwrap());
        assert_eq!(first, *requests.lock().unwrap());

        let (requests, client) = mock(0);
        let client = $decorate(ScopingHttpClient::for_base_uri(client, URL, max(2), None).unwrap());
        let response = request(&client, "GET", URL, PhpArray::new());
        assert_eq!(302, response.get_status_code().unwrap());
        assert_eq!(second, *requests.lock().unwrap());

        let (requests, client) = mock(0);
        let client = $decorate(client).with_options(max(1)).unwrap();
        let response = request(&client, "GET", URL, PhpArray::new());
        assert_eq!(302, response.get_status_code().unwrap());
        assert_eq!(third, *requests.lock().unwrap());

        let (requests, client) = mock(3);
        let client = $decorate(client);
        let response = request(&client, "GET", URL, max(1));
        assert_eq!(302, response.get_status_code().unwrap());
        assert_eq!(fourth, *requests.lock().unwrap());

        requests.lock().unwrap().clear();
        let response = request(&client, "GET", URL, PhpArray::new());
        assert_eq!(302, response.get_status_code().unwrap());
        assert_eq!(fifth, *requests.lock().unwrap());
    }};
}

/// `testClearedCredentialsAreNotAddedBackByTheDecoratedClient()` of the
/// same decorators, with the origin of the URLs.
macro_rules! cleared_credentials_are_not_added_back {
    ($decorate:path, $origin:literal, $default_options:ident, $options:ident) => {{
        use php2rs_rustfony_http_client::HttpClientInterface as _;

        use crate::http_client_test_case::request;
        use crate::recorder::{credentials, ok, recorder, redirect_to, sent};

        let mock = || {
            recorder(credentials, |number, _, _| {
                if number == 1 {
                    redirect_to(concat!($origin, "same-origin"))
                } else {
                    ok()
                }
            })
        };
        let expected = vec![
            sent($origin, [None; 3]),
            sent(concat!($origin, "same-origin"), [None; 3]),
        ];

        let (requests, client) = mock();
        let client = $decorate(client.with_options($default_options.clone()).unwrap());
        request(&client, "GET", $origin, $options.clone())
            .get_content(true)
            .unwrap();
        assert_eq!(expected, *requests.lock().unwrap());

        let (requests, client) = mock();
        let client = $decorate(client).with_options($default_options).unwrap();
        request(&client, "GET", $origin, $options)
            .get_content(true)
            .unwrap();
        assert_eq!(expected, *requests.lock().unwrap());
    }};
}

pub(crate) use cleared_credentials_are_not_added_back;
pub(crate) use decorated_client_applies_its_default_max_redirects;
pub(crate) use decorated_client_applies_its_default_options;
