//! Port of Symfony\Component\HttpClient\Tests\DnsResolvingHttpClientTest.php.
//!
//! A resolver is a closure or a [`DnsResolver`]; the `ResetInterface`
//! resolver of `testResetIsForwardedToResolver()` implements its `reset()`.
//!
//! Upstream: symfony/http-client Tests/DnsResolvingHttpClientTest.php

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_client::uri_template_http_client::Expander;
use php2rs_rustfony_http_client::{
    DnsResolver, DnsResolvingHttpClient, FactoryItem, HttpClientInterface, MockHttpClient,
    MockResponse, NoPrivateNetworkHttpClient, ResponseFactory, Returned, ScopingHttpClient,
    UriTemplateHttpClient,
};
use rstest::rstest;

use crate::http_client_test_case::{options, request, text};
use crate::php::{assoc, at, s, strings};
use crate::recorder::{
    self, caching, cleared_credentials_are_not_added_back, credentials,
    decorated_client_applies_its_default_max_redirects,
    decorated_client_applies_its_default_options, header, recorder, redirect_to, sent,
};
use crate::shutdown_clients::client_forwards_the_shutdown_flag;

/// `$options['resolve'][$host] ?? null`.
fn resolved(options: &PhpArray, host: &str) -> Option<String> {
    match options.get(&Key::from("resolve")) {
        Some(Value::Array(resolve)) => resolve.get(&Key::from(host)).map(text),
        _ => None,
    }
}

fn ok() -> Returned {
    Returned::from(MockResponse::new("OK", PhpArray::new()))
}

#[test]
fn testResolverIsCalledOnRequest() {
    let resolved_hosts = Arc::new(Mutex::new(Vec::<String>::new()));
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
        assert_eq!(Some("1.2.3.4".to_owned()), resolved(options, "example.com"));

        Ok(ok())
    }));

    let hosts = Arc::clone(&resolved_hosts);
    let client = DnsResolvingHttpClient::new(mock_client, move |host: &[u8]| {
        hosts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(String::from_utf8_lossy(host).into_owned());

        Some(b"1.2.3.4".to_vec())
    });
    let response = request(&client, "GET", "http://example.com/", PhpArray::new());

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!("OK", response.get_content(true).unwrap().to_string());
    assert_eq!(vec!["example.com"], *resolved_hosts.lock().unwrap());
}

#[test]
fn testResolverReturningNullFallsBackToTransport() {
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
        assert_eq!(None, resolved(options, "example.com"));

        Ok(ok())
    }));

    let client = DnsResolvingHttpClient::new(mock_client, |_: &[u8]| None);

    assert_eq!(
        200,
        request(&client, "GET", "http://example.com/", PhpArray::new())
            .get_status_code()
            .unwrap()
    );
}

#[test]
fn testResolverIsCalledOnRedirect() {
    let resolved_hosts = Arc::new(Mutex::new(Vec::<String>::new()));
    let responses = vec![
        FactoryItem::from(MockResponse::new(
            "",
            assoc([
                ("http_code", Value::Int(302)),
                ("redirect_url", s("http://other.example.com/target")),
            ]),
        )),
        FactoryItem::Callback(Arc::new(|_: &str, url: &[u8], options: &PhpArray| {
            assert_eq!(b"http://other.example.com/target", url);
            assert_eq!(
                Some("10.0.0.2".to_owned()),
                resolved(options, "other.example.com")
            );

            Ok(Returned::from(MockResponse::new(
                "Redirected",
                PhpArray::new(),
            )))
        })),
    ];

    let hosts = Arc::clone(&resolved_hosts);
    let client = DnsResolvingHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence(responses)),
        move |host: &[u8]| {
            let mut hosts = hosts.lock().unwrap_or_else(PoisonError::into_inner);
            hosts.push(String::from_utf8_lossy(host).into_owned());

            Some(format!("10.0.0.{}", hosts.len()).into_bytes())
        },
    );
    let response = request(&client, "GET", "http://example.com/", PhpArray::new());

    assert_eq!(
        "Redirected",
        response.get_content(true).unwrap().to_string()
    );
    assert_eq!(
        vec!["example.com", "other.example.com"],
        *resolved_hosts.lock().unwrap()
    );
}

#[test]
fn testPostBecomesGetOnRedirect() {
    let responses = vec![
        FactoryItem::from(MockResponse::new(
            "",
            assoc([
                ("http_code", Value::Int(302)),
                ("redirect_url", s("http://example.com/target")),
            ]),
        )),
        FactoryItem::Callback(Arc::new(|method: &str, _: &[u8], _: &PhpArray| {
            assert_eq!("GET", method);

            Ok(Returned::from(MockResponse::new(
                "Redirected",
                PhpArray::new(),
            )))
        })),
    ];

    let client = DnsResolvingHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence(responses)),
        |_: &[u8]| Some(b"1.2.3.4".to_vec()),
    );

    assert_eq!(
        "Redirected",
        request(
            &client,
            "POST",
            "http://example.com/",
            options([("body", s("foo"))])
        )
        .get_content(true)
        .unwrap()
        .to_string()
    );
}

#[test]
fn testIpHostsAreNotResolved() {
    for url in [
        "http://93.184.216.34/",
        "http://[2606:2800:220:1:248:1893:25c8:1946]/",
    ] {
        let resolver_called = Arc::new(AtomicBool::new(false));
        let called = Arc::clone(&resolver_called);
        let client = DnsResolvingHttpClient::new(
            MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
                "OK",
                PhpArray::new(),
            ))),
            move |_: &[u8]| {
                called.store(true, Ordering::SeqCst);

                None
            },
        );

        assert_eq!(
            200,
            request(&client, "GET", url, PhpArray::new())
                .get_status_code()
                .unwrap(),
            "{url}"
        );
        assert!(!resolver_called.load(Ordering::SeqCst), "{url}");
    }
}

#[test]
fn testExplicitResolveOptionIsNotOverridden() {
    let resolver_called = Arc::new(AtomicBool::new(false));
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
        assert_eq!(Some("5.5.5.5".to_owned()), resolved(options, "example.com"));

        Ok(ok())
    }));

    let called = Arc::clone(&resolver_called);
    let client = DnsResolvingHttpClient::new(mock_client, move |_: &[u8]| {
        called.store(true, Ordering::SeqCst);

        Some(b"9.9.9.9".to_vec())
    });
    let response = request(
        &client,
        "GET",
        "http://example.com/",
        options([(
            "resolve",
            Value::Array(assoc([("example.com", s("5.5.5.5"))])),
        )]),
    );
    drop(response);

    assert!(!resolver_called.load(Ordering::SeqCst));
}

#[test]
fn testWithOptions() {
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, _, options| {
        assert_eq!(Some("1.2.3.4".to_owned()), resolved(options, "example.com"));
        let headers = options.get(&Key::from("headers")).expect("headers");
        assert!(strings(headers).contains(&"x-foo: bar".to_owned()));

        Ok(ok())
    }));

    let client = DnsResolvingHttpClient::new(mock_client, |_: &[u8]| Some(b"1.2.3.4".to_vec()))
        .with_options(options([(
            "headers",
            Value::Array(assoc([("x-foo", s("bar"))])),
        )]))
        .unwrap();

    assert_eq!(
        200,
        request(&client, "GET", "http://example.com/", PhpArray::new())
            .get_status_code()
            .unwrap()
    );
}

/// The anonymous `ResetInterface` resolver of
/// `testResetIsForwardedToResolver()`.
#[derive(Default)]
struct ResettableResolver {
    reset_count: Arc<AtomicUsize>,
}

impl DnsResolver for ResettableResolver {
    fn resolve(&self, _host: &[u8]) -> Option<Vec<u8>> {
        None
    }

    fn reset(&self) {
        self.reset_count.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn testResetIsForwardedToResolver() {
    let resolver = ResettableResolver::default();
    let reset_count = Arc::clone(&resolver.reset_count);

    let client = DnsResolvingHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        resolver,
    );
    client.reset();

    assert_eq!(1, reset_count.load(Ordering::SeqCst));
}

/// `new DnsResolvingHttpClient($client, static fn (string $host): ?string
/// => null)`.
fn unresolved<C: HttpClientInterface + 'static>(client: C) -> DnsResolvingHttpClient<C> {
    DnsResolvingHttpClient::new(client, |_: &[u8]| None)
}

/// `$client->request('GET', $url, $options)->getContent()`.
fn get_content<C: HttpClientInterface>(client: &C, url: &str, options: PhpArray) {
    request(client, "GET", url, options)
        .get_content(true)
        .unwrap();
}

#[test]
fn testRedirectToAnotherOriginDropsDefaultCredentials() {
    let mock = || {
        recorder(credentials, |number, _, _| match number {
            1 => redirect_to("https://other.example.com/"),
            2 => redirect_to("https://example.com/back"),
            _ => recorder::ok(),
        })
    };
    let expected = |sent_credentials| {
        vec![
            sent("https://example.com/", sent_credentials),
            sent("https://other.example.com/", [None; 3]),
            sent("https://example.com/back", sent_credentials),
        ]
    };

    let (requests, mock_client) = mock();
    let mut default_options = header("Cookie", "a=b");
    default_options.insert("auth_basic", s("foo:bar"));
    default_options.insert("auth_ntlm", s("foo:bar"));
    let client = unresolved(mock_client.with_options(default_options).unwrap());
    get_content(&client, "https://example.com/", PhpArray::new());
    assert_eq!(
        expected([
            Some("Authorization: Basic Zm9vOmJhcg=="),
            Some("Cookie: a=b"),
            Some("foo:bar")
        ]),
        *requests.lock().unwrap()
    );

    let (requests, mock_client) = mock();
    let mut default_options = header("Cookie", "a=b");
    default_options.insert("auth_bearer", s("foo"));
    let client = unresolved(mock_client)
        .with_options(default_options)
        .unwrap();
    get_content(&client, "https://example.com/", PhpArray::new());
    assert_eq!(
        expected([Some("Authorization: Bearer foo"), Some("Cookie: a=b"), None]),
        *requests.lock().unwrap()
    );
}

#[test]
fn testDecoratedClientAppliesItsDefaultOptions() {
    decorated_client_applies_its_default_options!(unresolved);
}

#[test]
fn testDecoratedClientAppliesItsDefaultMaxRedirects() {
    fn log(_: &str, _: &PhpArray) {}

    // Upstream counts the requests.
    decorated_client_applies_its_default_max_redirects!(
        unresolved,
        log,
        [1, 3, 2, 2, 4].map(|count| vec![(); count])
    );
}

#[test]
fn testRedirectToAnotherOriginDropsDefaultCredentialsBehindOtherDecorators() {
    fn check<C: HttpClientInterface + 'static>(decorate: impl Fn(MockHttpClient) -> C) {
        let (requests, mock_client) = recorder(credentials, |number, _, _| match number {
            1 => redirect_to("https://other.example.com/"),
            _ => recorder::ok(),
        });
        let mut default_options = header("Cookie", "a=b");
        default_options.insert("auth_bearer", s("foo"));
        let client = unresolved(decorate(mock_client.with_options(default_options).unwrap()));
        let options = php_array!["extra" => php_array!["no_cache" => true]];
        get_content(&client, "https://example.com/", options);

        assert_eq!(
            vec![
                sent(
                    "https://example.com/",
                    [Some("Authorization: Bearer foo"), Some("Cookie: a=b"), None]
                ),
                sent("https://other.example.com/", [None; 3]),
            ],
            *requests.lock().unwrap()
        );
    }

    check(|client| {
        let scope = r"https://other\.example\.com/".to_owned();
        ScopingHttpClient::new(client, vec![(scope, PhpArray::new())], None).unwrap()
    });
    check(caching);
}

#[test]
fn testRedirectTargetsAreNotExpandedAsUriTemplates() {
    let (requests, mock_client) = recorder(
        |url, _| url.to_owned(),
        |number, _, _| match number {
            1 => redirect_to("https://other.example.com/{secret}"),
            _ => recorder::ok(),
        },
    );
    let expander: Expander = Arc::new(|url: &[u8], vars: &PhpArray| {
        let secret = text(at(vars, "secret"));
        Ok(String::from_utf8_lossy(url)
            .replace("{secret}", &secret)
            .into_bytes())
    });
    let vars = php_array!["secret" => "secret-token"];
    let client = unresolved(UriTemplateHttpClient::new(
        mock_client,
        Some(expander),
        vars,
    ));

    get_content(&client, "https://example.com/{secret}", PhpArray::new());

    assert_eq!(
        vec![
            "https://example.com/secret-token",
            "https://other.example.com/%7Bsecret%7D"
        ],
        *requests.lock().unwrap()
    );
}

#[rstest]
#[case::auth_basic(php_array!["auth_basic" => "foo:bar"], php_array!["auth_basic" => Value::Null])]
#[case::auth_bearer(php_array!["auth_bearer" => "foo"], php_array!["auth_bearer" => Value::Null])]
#[case::authorization_header(
    header("Authorization", "Bearer foo"),
    header("Authorization", PhpArray::new())
)]
#[case::cookie_header(header("Cookie", "a=b"), header("Cookie", Value::Null))]
fn testClearedCredentialsAreNotAddedBackByTheDecoratedClient(
    #[case] default_options: PhpArray,
    #[case] options: PhpArray,
) {
    cleared_credentials_are_not_added_back!(
        unresolved,
        "https://example.com/",
        default_options,
        options
    );
}

#[test]
fn testWithOptionsKeepsTheQueryOfPreviousCalls() {
    let client = DnsResolvingHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        |_: &[u8]| Some(b"1.2.3.4".to_vec()),
    )
    .with_options(php_array![
        "base_uri" => "http://example.com/",
        "query" => php_array!["a" => "a", "b" => "b"],
    ])
    .unwrap()
    .with_options(php_array!["query" => php_array!["b" => "c"]])
    .unwrap()
    .with_options(php_array!["timeout" => 5])
    .unwrap();

    assert_eq!(
        "http://example.com/foo?b=c&a=a",
        text(&request(&client, "GET", "foo", PhpArray::new()).get_info(Some("url")))
    );
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    /// The anonymous resolver: it implements `ResetInterface` only.
    struct Resolver(Arc<AtomicUsize>);

    impl DnsResolver for Resolver {
        fn resolve(&self, _host: &[u8]) -> Option<Vec<u8>> {
            None
        }

        fn reset(&self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    let resets = Arc::new(AtomicUsize::new(0));
    client_forwards_the_shutdown_flag(|inner| {
        DnsResolvingHttpClient::new(inner, Resolver(Arc::clone(&resets)))
    });

    // Two calls with the client that knows the flag, one with the other
    assert_eq!(3, resets.load(Ordering::Relaxed));
}

#[test]
fn testRedirectsAreFollowedHereInFrontOfNoPrivateNetworkHttpClient() {
    let (requests, mock_client) = recorder(
        |url, options| {
            let option = |name| {
                options
                    .get(&Key::from(name))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            let max_redirects = match option("extra") {
                Value::Array(extra) => extra
                    .get(&Key::from("pre_connect_max_redirects"))
                    .cloned()
                    .unwrap_or(Value::Null),
                _ => Value::Null,
            };
            php_array![
                url,
                option("max_redirects"),
                max_redirects,
                option("resolve")
            ]
        },
        |number, _, _| {
            if number == 1 {
                redirect_to("http://other.example.com/")
            } else {
                recorder::ok()
            }
        },
    );
    let mock_client = mock_client
        .with_options(php_array!["max_redirects" => 5])
        .unwrap();
    let client = DnsResolvingHttpClient::new(
        NoPrivateNetworkHttpClient::new(mock_client, None, &[]),
        |host: &[u8]| {
            Some(if host == b"other.example.com" {
                b"104.26.14.7".to_vec()
            } else {
                b"104.26.14.6".to_vec()
            })
        },
    );

    let response = request(&client, "GET", "http://example.com/", PhpArray::new());
    assert_eq!("OK", response.get_content(true).unwrap().to_string());
    let resolve = php_array!["example.com" => "104.26.14.6"];
    let both = php_array!["example.com" => "104.26.14.6", "other.example.com" => "104.26.14.7"];
    assert_eq!(
        vec![
            php_array!["http://example.com/", 0, Value::Null, resolve],
            php_array!["http://other.example.com/", 0, 0, both],
        ],
        *requests.lock().unwrap()
    );
}
