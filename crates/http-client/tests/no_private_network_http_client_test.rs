//! Port of Symfony\Component\HttpClient\Tests\NoPrivateNetworkHttpClientTest.php.
//!
//! `DnsMock::withMockedHosts()` is `native_http_client::with_mocked_hosts()`:
//! an `A` record is an IPv4 address and an `AAAA` record an IPv6 one. The
//! mocked hosts are global, so the tests that set them hold the test
//! lock of [`set_up`].
//!
//! Upstream: symfony/http-client Tests/NoPrivateNetworkHttpClientTest.php

use std::collections::HashMap;
use std::net::{IpAddr, TcpListener};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_http_client::http_client_trait::BodyCallback;
use php2rs_rustfony_http_client::native_http_client::with_mocked_hosts;
use php2rs_rustfony_http_client::uri_template_http_client::Expander;
use php2rs_rustfony_http_client::{
    CurlHttpClient, DnsResolvingHttpClient, FactoryItem, HttpClientInterface, MockHttpClient,
    MockResponse, NativeHttpClient, NoPrivateNetworkHttpClient, ResponseFactory, Returned,
    ScopingHttpClient, TraceableHttpClient, UriTemplateHttpClient, callback,
};
use rstest::rstest;

use crate::http_client_test_case::{closure, expect_exception, options, request, set_up, text};
use crate::php::{assoc, at, php_temp, s, strings};
use crate::recorder::{
    caching, cleared_credentials_are_not_added_back, credentials,
    decorated_client_applies_its_default_max_redirects,
    decorated_client_applies_its_default_options, header, ok, recorder, redirect_to, sent,
    sent_header,
};
use crate::retryable_http_client_test::SocketEnd;
use crate::shutdown_clients::client_forwards_the_shutdown_flag;

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";
const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException";

/// `getExcludeIpData()`: IP, subnets, whether the request must throw.
const EXCLUDE_IP_DATA: [(&str, &[&str], bool, bool); 25] = [
    // private
    ("0.0.0.1", &[], false, true),
    ("169.254.0.1", &[], false, true),
    ("127.0.0.1", &[], false, true),
    ("240.0.0.1", &[], false, true),
    ("10.0.0.1", &[], false, true),
    ("172.16.0.1", &[], false, true),
    ("192.168.0.1", &[], false, true),
    ("::1", &[], false, true),
    ("::ffff:0:1", &[], false, true),
    ("fe80::1", &[], false, true),
    ("fc00::1", &[], false, true),
    ("fd00::1", &[], false, true),
    ("10.0.0.1", &["10.0.0.0/24"], true, true),
    ("10.0.0.1", &["10.0.0.1"], true, true),
    ("fc00::1", &["fc00::1/120"], true, true),
    ("fc00::1", &["fc00::1"], true, true),
    ("::ffff:127.0.0.1", &["127.0.0.0/8", "::1/128"], true, true),
    ("::ffff:7f00:1", &["127.0.0.0/8", "::1/128"], true, true),
    ("172.16.0.1", &["10.0.0.0/8", "192.168.0.0/16"], true, false),
    ("fc00::1", &["fe80::/10", "::ffff:0:0/96"], true, false),
    (
        "::ffff:172.16.0.1",
        &["127.0.0.0/8", "::1/128"],
        true,
        false,
    ),
    // public
    ("104.26.14.6", &[], false, false),
    ("104.26.14.6", &["104.26.14.0/24"], true, true),
    ("2606:4700:20::681a:e06", &[], false, false),
    ("2606:4700:20::681a:e06", &["2606:4700:20::/43"], true, true),
];

/// `getExcludeHostData()`: `getExcludeIpData()`, then these.
const EXCLUDE_HOST_DATA: [(&str, &[&str], bool, bool); 6] = [
    // no ipv4/ipv6 at all
    ("2606:4700:20::681a:e06", &["::/0"], true, true),
    ("104.26.14.6", &["0.0.0.0/0"], true, true),
    // weird scenarios (e.g.: when trying to match ipv4 address on ipv6 subnet)
    ("10.0.0.1", &["fc00::/7"], true, true),
    ("fc00::1", &["10.0.0.0/8"], true, true),
    ("::ffff:10.0.0.1", &["fc00::/7"], true, true),
    ("::ffff:104.26.14.6", &["fc00::/7", "::1/128"], true, true),
];

/// `strtr($ipAddr, '.:', '--')`.
fn host_of(ip_addr: &str) -> String {
    ip_addr.replace(['.', ':'], "-")
}

/// `DnsMock::withMockedHosts([$host => [one A or AAAA record]])`.
fn mock_host(host: &str, ip: &str) {
    let ip: IpAddr = ip.parse().unwrap();
    with_mocked_hosts(HashMap::from([(host.to_owned(), vec![ip])]));
}

fn get_mock_http_client(ip_addr: &str, content: &str) -> MockHttpClient {
    MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
        content,
        assoc([("primary_ip", s(ip_addr))]),
    )))
}

/// The request of `testExcludeByIp()`, `testExcludeByHost()` and
/// `testAllowList()`, with the message it must throw, if any.
fn check(
    ip_addr: &str,
    subnets: Option<&[&str]>,
    allow_list: &[&str],
    must_throw: Option<String>,
    case: &str,
) {
    let content = "foo";
    let url = format!("http://{}/", host_of(ip_addr));

    let previous_http_client = get_mock_http_client(ip_addr, content);
    let client = NoPrivateNetworkHttpClient::new(previous_http_client, subnets, allow_list);
    let result = client
        .request("GET", url.as_bytes(), PhpArray::new())
        .and_then(|response| {
            let body = response.get_content(true)?;
            Ok((body, response.get_status_code()?))
        });

    if let Some(message) = must_throw {
        let e = expect_exception(result, TRANSPORT_EXCEPTION);
        assert_eq!(message, e.message().to_string(), "{case}");
    } else {
        let (body, status) = result.unwrap_or_else(|e| panic!("{case}: {e:?}"));
        assert_eq!(content, body.to_string(), "{case}");
        assert_eq!(200, status, "{case}");
    }
}

fn subnets_of<'a>(subnets: &'a [&'a str], given: bool) -> Option<&'a [&'a str]> {
    given.then_some(subnets)
}

#[test]
fn testExcludeByIp() {
    let _guard = set_up();
    for (ip_addr, subnets, given, must_throw) in EXCLUDE_IP_DATA {
        let host = host_of(ip_addr);
        mock_host(
            &host,
            if ip_addr.contains(':') {
                "3706:5700:20::ac43:4826"
            } else {
                "105.26.14.6"
            },
        );
        let url = format!("http://{host}/");
        check(
            ip_addr,
            subnets_of(subnets, given),
            &[],
            must_throw.then(|| format!("IP \"{ip_addr}\" is blocked for \"{url}\".")),
            &format!("{ip_addr} {subnets:?}"),
        );
    }
    with_mocked_hosts(HashMap::new());
}

#[test]
fn testExcludeByHost() {
    let _guard = set_up();
    for (ip_addr, subnets, given, must_throw) in
        EXCLUDE_IP_DATA.into_iter().chain(EXCLUDE_HOST_DATA)
    {
        let host = host_of(ip_addr);
        mock_host(&host, ip_addr);
        let url = format!("http://{host}/");
        check(
            ip_addr,
            subnets_of(subnets, given),
            &[],
            must_throw.then(|| format!("Host \"{host}\" is blocked for \"{url}\".")),
            &format!("{ip_addr} {subnets:?}"),
        );
    }
    with_mocked_hosts(HashMap::new());
}

/// A row of `getAllowListData()`: name, IP, subnets, allow list, whether
/// the request must throw.
type AllowListCase = (
    &'static str,
    &'static str,
    Option<&'static [&'static str]>,
    &'static [&'static str],
    bool,
);

#[test]
fn testAllowList() {
    // getAllowListData(): name, IP, subnets, allow list, whether it must throw
    let data: [AllowListCase; 10] = [
        // private IPs that match the allow-list -> request is allowed
        (
            "private IPv4 explicitly allowed (single IP)",
            "10.0.0.1",
            None,
            &["10.0.0.1"],
            false,
        ),
        (
            "private IPv4 explicitly allowed (CIDR)",
            "10.0.0.42",
            None,
            &["10.0.0.0/24"],
            false,
        ),
        (
            "private IPv4 explicitly allowed (array)",
            "10.0.0.1",
            None,
            &["10.0.0.1"],
            false,
        ),
        (
            "private IPv6 explicitly allowed (single IP)",
            "fc00::1",
            None,
            &["fc00::1"],
            false,
        ),
        (
            "private IPv6 explicitly allowed (CIDR)",
            "fc00::1",
            None,
            &["fc00::/7"],
            false,
        ),
        // private IPs that don't match the allow-list -> request is still blocked
        (
            "private IPv4 not in allow-list still blocked",
            "10.0.0.1",
            None,
            &["192.168.0.0/24"],
            true,
        ),
        (
            "private IPv6 not in allow-list still blocked",
            "fc00::1",
            None,
            &["fd00::/8"],
            true,
        ),
        // allow-list combined with a custom $subnets list
        (
            "private IPv4 allowed via allow-list against custom subnets",
            "10.0.0.1",
            Some(&["10.0.0.0/8"]),
            &["10.0.0.1"],
            false,
        ),
        (
            "public IPv4 keeps being allowed regardless of allow-list",
            "104.26.14.6",
            None,
            &["10.0.0.0/8"],
            false,
        ),
        (
            "IPv6 still blocked by IPv4 subnets despite an IPv6 allow-list entry",
            "::1",
            Some(&["10.0.0.0/8"]),
            &["fd00::1"],
            true,
        ),
    ];

    let _guard = set_up();
    for (name, ip_addr, subnets, allow_list, must_throw) in data {
        let host = host_of(ip_addr);
        mock_host(&host, ip_addr);
        let url = format!("http://{host}/");
        check(
            ip_addr,
            subnets,
            allow_list,
            must_throw.then(|| format!("Host \"{host}\" is blocked for \"{url}\".")),
            name,
        );
    }
    with_mocked_hosts(HashMap::new());
}

#[test]
fn testCustomOnProgressCallback() {
    let ip_addr = "104.26.14.6";
    let url = format!("http://{ip_addr}/");
    let content = "foo";

    let execution_count = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&execution_count);
    let custom_callback = closure(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        Ok(Value::Null)
    });

    let previous_http_client = get_mock_http_client(ip_addr, content);
    let client = NoPrivateNetworkHttpClient::new(previous_http_client, None, &[]);
    let response = request(
        &client,
        "GET",
        &url,
        options([("on_progress", custom_callback)]),
    );

    assert_eq!(1, execution_count.load(Ordering::SeqCst));
    assert_eq!(content, response.get_content(true).unwrap().to_string());
    assert_eq!(200, response.get_status_code().unwrap());
}

#[test]
fn testNonCallableOnProgressCallback() {
    let ip_addr = "104.26.14.6";
    let url = format!("http://{ip_addr}/");
    let custom_callback = s("cb_1733740000.1234");

    let client = NoPrivateNetworkHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        None,
        &[],
    );
    let e = expect_exception(
        client.request(
            "GET",
            url.as_bytes(),
            options([("on_progress", custom_callback)]),
        ),
        INVALID_ARGUMENT,
    );
    assert_eq!(
        "Option \"on_progress\" must be callable, \"string\" given.",
        e.message().to_string()
    );
}

#[test]
fn testRedirectFromHttpsToHttpIsNotFollowed() {
    let _guard = set_up();
    if !crate::test_socket_server::start_tls_redirect() {
        return;
    }
    let client = no_10(NativeHttpClient::default_client());

    let options = php_array!["verify_peer" => false, "verify_host" => false];
    let response = request(&client, "GET", "https://127.0.0.1:8059/", options);

    assert_eq!(301, response.get_status_code().unwrap());
    let info = |name| text(&response.get_info(Some(name)));
    assert_eq!("https://127.0.0.1:8059/", info("url"));
    assert_eq!("http://127.0.0.1:8059/", info("redirect_url"));
}

#[test]
fn testRedirectToADifferentSchemeDropsCredentials() {
    let _guard = set_up();
    if !crate::test_socket_server::start_tls_redirect() {
        return;
    }
    let client = NoPrivateNetworkHttpClient::new(
        NativeHttpClient::default_client(),
        Some(&["10.0.0.0/8"]),
        &[],
    );

    let response = request(
        &client,
        "GET",
        "http://127.0.0.1:8059/upgrade",
        options([
            ("auth_basic", s("foo:bar")),
            (
                "headers",
                Value::Array(assoc([("Cookie", s("a=b")), ("X-Custom", s("kept"))])),
            ),
            ("verify_peer", Value::Bool(false)),
            ("verify_host", Value::Bool(false)),
        ]),
    );
    let headers = response.to_array(true).unwrap();

    assert_eq!(
        "https://127.0.0.1:8059/echo",
        text(&response.get_info(Some("url")))
    );
    assert_eq!("kept", text(at(&headers, "x-custom")));
    assert!(headers.get(&"authorization".into()).is_none());
    assert!(headers.get(&"cookie".into()).is_none());
}

#[test]
fn testHeadersArePassedOnRedirect() {
    let ip_addr = "104.26.14.6";
    let url = format!("http://{ip_addr}/");
    let content = "foo";

    let callback = FactoryItem::Callback(Arc::new(
        move |_method: &str, _url: &[u8], options: &PhpArray| {
            let headers = options.get(&"headers".into()).expect("headers");
            let headers = strings(headers);
            assert!(!headers.contains(&"content-type: application/json".to_owned()));
            assert!(headers.contains(&"foo: bar".to_owned()));

            Ok(Returned::from(MockResponse::new(content, PhpArray::new())))
        },
    ));
    let responses = vec![
        FactoryItem::from(MockResponse::new(
            "",
            assoc([
                ("http_code", Value::Int(302)),
                ("redirect_url", s("http://104.26.14.7")),
            ]),
        )),
        callback,
    ];
    let client = NoPrivateNetworkHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence(responses)),
        None,
        &[],
    );
    let response = request(
        &client,
        "POST",
        &url,
        options([(
            "headers",
            Value::Array(assoc([
                ("foo", s("bar")),
                ("content-type", s("application/json")),
            ])),
        )]),
    );
    assert_eq!(content, response.get_content(true).unwrap().to_string());
}

/// `new NoPrivateNetworkHttpClient($client)`.
fn no_private<C: HttpClientInterface + 'static>(client: C) -> NoPrivateNetworkHttpClient<C> {
    NoPrivateNetworkHttpClient::new(client, None, &[])
}

/// `new NoPrivateNetworkHttpClient($client, '10.0.0.0/8')`.
fn no_10<C: HttpClientInterface + 'static>(client: C) -> NoPrivateNetworkHttpClient<C> {
    NoPrivateNetworkHttpClient::new(client, Some(&["10.0.0.0/8"]), &[])
}

/// `$client->request('GET', $url, $options)->getContent()`.
fn get_content<C: HttpClientInterface>(client: &C, url: &str, options: PhpArray) {
    request(client, "GET", url, options)
        .get_content(true)
        .unwrap();
}

/// The exception of `$client->request('GET', $url, $options)->getContent()`.
#[track_caller]
fn assert_blocked<C: HttpClientInterface>(client: &C, url: &str, options: PhpArray, message: &str) {
    let result = client
        .request("GET", url.as_bytes(), options)
        .and_then(|response| response.get_content(true));
    let e = expect_exception(result, TRANSPORT_EXCEPTION);
    assert_eq!(message, e.message().to_string());
}

#[rstest]
#[case("fd00::1", "10.0.0.0/8", "fd00::1", false)]
#[case("::1", "10.0.0.0/8", "fd00::1", true)]
#[case("2606:4700:20::681a:e06", "10.0.0.0/8", "fd00::1", true)]
#[case("10.0.0.1", "fc00::/7", "10.0.0.1", false)]
#[case("127.0.0.1", "fc00::/7", "10.0.0.1", true)]
fn testAllowListDoesNotLetItsAddressFamilyThrough(
    #[case] ip_addr: &str,
    #[case] subnets: &str,
    #[case] allow_list: &str,
    #[case] must_throw: bool,
) {
    let host = if ip_addr.contains(':') {
        format!("[{ip_addr}]")
    } else {
        ip_addr.to_owned()
    };
    let url = format!("http://{host}/");
    let client = NoPrivateNetworkHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::None),
        Some(&[subnets]),
        &[allow_list],
    );

    if must_throw {
        let message = format!("Host \"{host}\" is blocked for \"{url}\".");
        assert_blocked(&client, &url, PhpArray::new(), &message);
    } else {
        let response = request(&client, "GET", &url, PhpArray::new());
        assert_eq!(200, response.get_status_code().unwrap());
    }
}

/// `DnsMock::withMockedHosts(['example.com' => $ips])` for the `A` and
/// `AAAA` records of `$ips`.
fn mock_hosts<const N: usize>(host: &str, ips: [&str; N]) {
    let ips = ips.map(|ip| ip.parse().unwrap());
    with_mocked_hosts(HashMap::from([(host.to_owned(), ips.into())]));
}

#[test]
fn testFirstAddressThatIsNotBlockedIsUsed() {
    fn check<C: HttpClientInterface + 'static>(client: C, kind: &str) {
        let url = "http://example.com:8057/";
        let response = request(&no_10(client), "GET", url, PhpArray::new());
        assert_eq!(200, response.get_status_code().unwrap(), "{kind}");
    }

    let _guard = set_up();
    mock_hosts("example.com", ["10.0.0.5", "127.0.0.1"]);

    check(NativeHttpClient::default_client(), "native");
    check(CurlHttpClient::default_client(), "curl");
    with_mocked_hosts(HashMap::new());
}

#[test]
fn testResolvedHostIsRememberedWhileAResponseIsOpen() {
    fn check<C: HttpClientInterface + 'static>(client: C, kind: &str) {
        let url = "http://example.com:8057/";
        let client = no_10(client);

        mock_host("example.com", "127.0.0.1");
        let response = request(&client, "GET", url, PhpArray::new());
        assert_eq!(200, response.get_status_code().unwrap(), "{kind}");

        mock_host("example.com", "10.0.0.5");
        let second = request(&client, "GET", url, PhpArray::new());
        assert_eq!(200, second.get_status_code().unwrap(), "{kind}");
        drop(response);
    }

    let _guard = set_up();
    check(NativeHttpClient::default_client(), "native");
    check(CurlHttpClient::default_client(), "curl");
    with_mocked_hosts(HashMap::new());
}

#[test]
fn testHostThatDoesNotResolve() {
    let _guard = set_up();
    // An empty map would ask the system's resolver.
    mock_host("example.com", "104.26.14.6");
    let client = no_private(MockHttpClient::with_factory(ResponseFactory::None));

    let message = "Could not resolve host \"symfony.invalid\".";
    assert_blocked(&client, "http://symfony.invalid/", PhpArray::new(), message);
    with_mocked_hosts(HashMap::new());
}

#[test]
fn testIpv6AddressIsUsedWhenOnlyIpv6SubnetsAreGiven() {
    let _guard = set_up();
    mock_hosts("example.com", ["104.26.14.6", "2606:4700::6810:e06"]);

    let ips = Arc::new(Mutex::new(Vec::new()));
    let called = Arc::clone(&ips);
    let pre_connect = closure(move |arguments| {
        called.lock().unwrap().push(arguments[0].clone());
        Ok(Value::Null)
    });
    let client = NoPrivateNetworkHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::response(MockResponse::new(
            "foo",
            PhpArray::new(),
        ))),
        Some(&["fc00::/7"]),
        &[],
    );
    let options = php_array!["extra" => php_array!["pre_connect" => pre_connect]];
    let response = request(&client, "GET", "http://example.com/", options);

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(vec![s("2606:4700::6810:e06")], *ips.lock().unwrap());
    with_mocked_hosts(HashMap::new());
}

#[rstest]
#[case::url(
    "http://[::ffff:127.0.0.1]/",
    PhpArray::new(),
    "Host \"[::ffff:127.0.0.1]\" is blocked for \"http://[::ffff:127.0.0.1]/\"."
)]
#[case::resolve_option(
    "http://example.com/",
    php_array!["resolve" => php_array!["example.com" => "::ffff:127.0.0.1"]],
    "Host \"example.com\" is blocked for \"http://example.com/\"."
)]
#[case::redirect(
    "http://104.26.14.6/",
    PhpArray::new(),
    "Host \"[::ffff:127.0.0.1]\" is blocked for \"http://[::ffff:127.0.0.1]/\"."
)]
fn testIpv4MappedAddressIsCheckedAgainstCustomIpv4Subnets(
    #[case] url: &str,
    #[case] options: PhpArray,
    #[case] message: &str,
) {
    let client = NoPrivateNetworkHttpClient::new(
        MockHttpClient::with_factory(ResponseFactory::sequence([
            FactoryItem::from(redirect_to("http://[::ffff:127.0.0.1]/")),
            FactoryItem::from(MockResponse::new("internal", PhpArray::new())),
        ])),
        Some(&["10.0.0.0/8", "127.0.0.0/8", "fc00::/7", "::1/128"]),
        &[],
    );

    assert_blocked(&client, url, options, message);
}

#[test]
fn testRedirectToADifferentSchemeDropsTheDefaultCredentialsOfTheDecoratedClient() {
    let _guard = set_up();
    if !crate::test_socket_server::start_tls_redirect() {
        return;
    }
    let default_options = php_array![
        "auth_bearer" => "foo",
        "headers" => php_array!["Cookie" => "a=b", "X-Custom" => "kept"],
    ];
    let client = no_10(NativeHttpClient::new(default_options, 6).unwrap());

    let options = php_array!["verify_peer" => false, "verify_host" => false];
    let response = request(&client, "GET", "http://127.0.0.1:8059/upgrade", options);
    let headers = response.to_array(true).unwrap();

    assert_eq!(
        "https://127.0.0.1:8059/echo",
        text(&response.get_info(Some("url")))
    );
    assert_eq!("kept", text(at(&headers, "x-custom")));
    assert!(headers.get(&"authorization".into()).is_none());
    assert!(headers.get(&"cookie".into()).is_none());
}

const BASIC: Option<&str> = Some("Authorization: Basic Zm9vOmJhcg==");
const BEARER: Option<&str> = Some("Authorization: Bearer foo");
const COOKIE: Option<&str> = Some("Cookie: a=b");
const NTLM: Option<&str> = Some("foo:bar");

#[test]
fn testRedirectToAnotherOriginDropsDefaultCredentials() {
    let mock = || {
        recorder(credentials, |number, _, _| match number {
            1 => redirect_to("https://104.26.14.6/same-origin"),
            2 => redirect_to("https://104.26.14.7/other-origin"),
            3 => redirect_to("https://104.26.14.6/back"),
            _ => ok(),
        })
    };
    let expected = |sent_credentials| {
        vec![
            sent("https://104.26.14.6/", sent_credentials),
            sent("https://104.26.14.6/same-origin", sent_credentials),
            sent("https://104.26.14.7/other-origin", [None; 3]),
            sent("https://104.26.14.6/back", sent_credentials),
        ]
    };

    let (requests, mock_client) = mock();
    let mut default_options = header("Cookie", "a=b");
    default_options.insert("auth_basic", s("foo:bar"));
    default_options.insert("auth_ntlm", s("foo:bar"));
    let client = no_private(mock_client.with_options(default_options).unwrap());
    get_content(&client, "https://104.26.14.6/", PhpArray::new());
    assert_eq!(expected([BASIC, COOKIE, NTLM]), *requests.lock().unwrap());

    let (requests, mock_client) = mock();
    let mut default_options = header("Cookie", "a=b");
    default_options.insert("auth_bearer", s("foo"));
    let client = no_private(mock_client)
        .with_options(default_options)
        .unwrap();
    get_content(&client, "https://104.26.14.6/", PhpArray::new());
    assert_eq!(expected([BEARER, COOKIE, None]), *requests.lock().unwrap());

    let (requests, mock_client) = mock();
    let mock_client = mock_client
        .with_options(header("Authorization", "Bearer foo"))
        .unwrap();
    let client = no_private(TraceableHttpClient::new(mock_client, None, None));
    let options = php_array!["auth_ntlm" => "foo:bar"];
    get_content(&client, "https://104.26.14.6/", options);
    assert_eq!(expected([BEARER, None, NTLM]), *requests.lock().unwrap());
}

#[test]
fn testRedirectToAnotherOriginDropsDefaultCredentialsBehindOtherDecorators() {
    fn check<C: HttpClientInterface + 'static>(decorate: impl Fn(MockHttpClient) -> C) {
        let (requests, mock_client) = recorder(credentials, |number, _, _| match number {
            1 => redirect_to("https://104.26.14.7/other-origin"),
            _ => ok(),
        });
        let mut default_options = header("Cookie", "a=b");
        default_options.insert("auth_bearer", s("foo"));
        default_options.insert("auth_ntlm", s("foo:bar"));
        let client = no_private(decorate(mock_client.with_options(default_options).unwrap()));
        let options = php_array!["extra" => php_array!["no_cache" => true]];
        get_content(&client, "https://104.26.14.6/", options);

        assert_eq!(
            vec![
                sent("https://104.26.14.6/", [BEARER, COOKIE, NTLM]),
                sent("https://104.26.14.7/other-origin", [None; 3]),
            ],
            *requests.lock().unwrap()
        );
    }
    let scoping = |client, options| {
        let scope = r"https://104\.26\.14\.7/".to_owned();
        ScopingHttpClient::new(client, vec![(scope, options)], None).unwrap()
    };

    check(|client| scoping(client, header("X-Scope", "b")));
    check(caching);
    check(no_private);
    check(|client| no_private(scoping(client, PhpArray::new())));
    check(|client| DnsResolvingHttpClient::new(client, |_: &[u8]| None));
}

#[test]
fn testWithOptionsKeepsTheQueryOfPreviousCalls() {
    let client = no_private(MockHttpClient::with_factory(ResponseFactory::None))
        .with_options(php_array![
            "base_uri" => "https://104.26.14.6/",
            "query" => php_array!["a" => "a", "b" => "b"],
        ])
        .unwrap()
        .with_options(php_array!["query" => php_array!["b" => "c"]])
        .unwrap()
        .with_options(php_array!["timeout" => 5])
        .unwrap();

    assert_eq!(
        "https://104.26.14.6/foo?b=c&a=a",
        text(&request(&client, "GET", "foo", PhpArray::new()).get_info(Some("url")))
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
        no_private,
        "https://104.26.14.6/",
        default_options,
        options
    );
}

#[test]
fn testRedirectTargetsAreNotExpandedAsUriTemplates() {
    let (requests, mock_client) = recorder(
        |url, options| (url.to_owned(), sent_header(options, "authorization")),
        |number, _, _| match number {
            1 => redirect_to("https://104.26.14.7/{secret}?id={id}"),
            3 => redirect_to("https://104.26.14.7{+base}@104.26.14.6/"),
            _ => ok(),
        },
    );
    let expander: Expander = Arc::new(|url: &[u8], vars: &PhpArray| {
        let id = vars.get(&"id".into()).map_or_else(String::new, text);
        Ok(String::from_utf8_lossy(url)
            .replace("{secret}", &text(at(vars, "secret")))
            .replace("{+base}", &text(at(vars, "base")))
            .replace("{id}", &id)
            .into_bytes())
    });
    let vars = php_array!["secret" => "secret-token", "base" => "/v2"];
    let client = no_private(UriTemplateHttpClient::new(
        mock_client,
        Some(expander),
        vars,
    ));

    let options = php_array!["vars" => php_array!["id" => "123"]];
    get_content(&client, "https://104.26.14.6/{id}", options);
    let options = php_array!["auth_bearer" => "foo"];
    get_content(&client, "https://104.26.14.6/", options);

    let bearer = || BEARER.map(str::to_owned);
    assert_eq!(
        vec![
            ("https://104.26.14.6/123".to_owned(), None),
            (
                "https://104.26.14.7/%7Bsecret%7D?id=%7Bid%7D".to_owned(),
                None
            ),
            ("https://104.26.14.6/".to_owned(), bearer()),
            ("https://104.26.14.6/".to_owned(), bearer()),
        ],
        *requests.lock().unwrap()
    );
}

#[test]
fn testRedirectDoesNotRepeatTheQueryOption() {
    let _guard = set_up();
    let client = no_10(NativeHttpClient::default_client());

    let options = php_array![
        "query" => php_array!["location" => "http://127.0.0.1:8057/", "foo" => "bar"],
    ];
    let response = request(&client, "GET", "http://localhost:8057/302", options);

    let vars = response.to_array(true).unwrap();
    assert_eq!("/", text(at(&vars, "REQUEST_URI")));
}

#[test]
fn testRedirectSendsTheStreamBodyAgain() {
    fn check<C: HttpClientInterface + 'static>(client: C) {
        let body = php_temp("skipped foo=0123456789", 8);
        let response = request(
            &no_10(client),
            "POST",
            "http://localhost:8057/307",
            php_array!["body" => Value::Resource(body)],
        );

        assert_eq!(
            php_array!["foo" => "0123456789", "REQUEST_METHOD" => "POST"],
            response.to_array(true).unwrap()
        );
    }

    let _guard = set_up();
    check(NativeHttpClient::default_client());
    check(CurlHttpClient::default_client());
}

#[test]
fn testDecoratedClientAppliesItsDefaultPeerFingerprint() {
    let _guard = set_up();
    if !crate::test_socket_server::start_tls_redirect() {
        return;
    }
    let default_options = php_array![
        "peer_fingerprint" => php_array!["sha256" => "0".repeat(64)],
    ];
    let client = no_10(NativeHttpClient::new(default_options, 6).unwrap());

    let options = php_array!["verify_peer" => false, "verify_host" => false];
    let result = client
        .request("GET", b"https://127.0.0.1:8059/", options)
        .and_then(|response| response.get_headers(true));
    let e = expect_exception(result, TRANSPORT_EXCEPTION);
    let message = e.message().to_string();
    assert!(
        message.contains("peer_fingerprint match failure"),
        "{message}"
    );
}

#[test]
fn testDecoratedClientAppliesItsDefaultOptions() {
    decorated_client_applies_its_default_options!(no_private);
}

#[test]
fn testDecoratedClientAppliesItsDefaultMaxRedirects() {
    decorated_client_applies_its_default_max_redirects!(
        no_private,
        max_redirects,
        [
            vec![(Some(0), Some(0))],
            vec![(Some(0), Some(2)), (Some(0), Some(0)), (Some(0), Some(0))],
            vec![(Some(0), Some(1)), (Some(0), Some(0))],
            vec![(Some(0), Some(1)), (Some(0), Some(0))],
            vec![
                (Some(0), Some(3)),
                (Some(0), Some(0)),
                (Some(0), Some(0)),
                (Some(0), Some(0)),
            ],
        ]
    );
}

/// `DnsMock::withMockedHosts([$host => [['type' => 'AAAA', 'ipv6' =>
/// '3fff::1111']]])`.
fn mock_public_host(host: &str) {
    mock_host(host, "3fff::1111");
}

#[test]
fn testPercentEncodedHostDoesNotReachPrivateAddress() {
    let _guard = set_up();
    // curl decodes the host to "localhost", which is not the name that is checked and pinned
    mock_public_host("%6cocalhost");

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let port = server.local_addr().unwrap().port();
    let client = no_private(CurlHttpClient::default_client());

    let e = client
        .request(
            "GET",
            format!("http://%6cocalhost:{port}/").as_bytes(),
            php_array!["timeout" => 1],
        )
        .and_then(|response| response.get_status_code())
        .expect_err("The request should be refused.");
    with_mocked_hosts(HashMap::new());

    assert!(e.is_a(INVALID_ARGUMENT) || e.is_a(TRANSPORT_EXCEPTION));
    assert!(server.accept().is_err(), "A connection reached 127.0.0.1.");
}

#[test]
fn testRedirectToPercentEncodedHostIsNotFollowed() {
    let _guard = set_up();
    mock_public_host("%6cocalhost");

    let client = no_private(MockHttpClient::with_factory(ResponseFactory::sequence([
        FactoryItem::from(MockResponse::new(
            "",
            php_array![
                "http_code" => 302,
                "response_headers" => php_array!["Location: http://%6cocalhost/"],
            ],
        )),
        FactoryItem::from(MockResponse::new("followed", PhpArray::new())),
    ])));
    let response = request(&client, "GET", "http://104.26.14.6/", PhpArray::new());

    assert_eq!(302, response.get_status_code().unwrap());
    assert_eq!("", response.get_content(false).unwrap().to_string());
    with_mocked_hosts(HashMap::new());
}

#[test]
fn testIpv6ZoneIdentifierDoesNotHideAPrivateAddress() {
    let _guard = set_up();
    mock_public_host("[::1%25x.example.com]");

    let client = no_private(get_mock_http_client("", "reached"));

    assert_blocked(
        &client,
        "http://[::1%25x.example.com]/",
        PhpArray::new(),
        "Host \"[::1%25x.example.com]\" is blocked for \"http://[::1%25x.example.com]/\".",
    );
    with_mocked_hosts(HashMap::new());
}

#[test]
fn testResetForwardsTheShutdownFlagToShutdownAwareClientsOnly() {
    client_forwards_the_shutdown_flag(|inner| NoPrivateNetworkHttpClient::new(inner, None, &[]));
}

/// `[$options['max_redirects'],
/// $options['extra']['pre_connect_max_redirects'] ?? null]`.
fn max_redirects(_url: &str, options: &PhpArray) -> (Option<i64>, Option<i64>) {
    let int = |options: &PhpArray, name: &str| match options.get(&Key::from(name)) {
        Some(Value::Int(value)) => Some(*value),
        _ => None,
    };
    let extra = match options.get(&Key::from("extra")) {
        Some(Value::Array(extra)) => int(extra, "pre_connect_max_redirects"),
        _ => None,
    };
    (int(options, "max_redirects"), extra)
}

#[rstest]
#[case::stream(SocketEnd::with("foo=bar"))]
#[case::closure({
    let mut chunks = vec![b"foo=bar".to_vec()];
    BodyCallback::object(move |_| Ok(chunks.pop().unwrap_or_default()))
})]
fn testRedirectFailsWhenTheBodyCannotBeReadAgain(#[case] body: Value) {
    let (requests, mock_client) = recorder(
        |_, _| (),
        |_, _, _| {
            MockResponse::new(
                "",
                php_array!["http_code" => 307, "redirect_url" => "https://104.26.14.7/"],
            )
        },
    );
    let client = no_private(mock_client);
    let options = php_array!["body" => body];
    let response = request(&client, "POST", "https://104.26.14.6/", options);

    let error = expect_exception(response.get_status_code(), TRANSPORT_EXCEPTION);
    assert_eq!(
        "Cannot follow the redirect to \"https://104.26.14.7/\": the request body cannot be read again.",
        error.message().to_string()
    );
    assert_eq!(1, requests.lock().unwrap().len());
}

#[test]
fn testRedirectsOfStreamBodiesAreLeftToTheDecorator() {
    let mock = || {
        recorder(max_redirects, |_, _, _| {
            MockResponse::new(
                "",
                php_array!["http_code" => 307, "redirect_url" => "https://104.26.14.7/"],
            )
        })
    };
    let max = || php_array!["max_redirects" => 2];

    let (requests, mock_client) = mock();
    let (default_requests, default_client) = mock();
    for (requests, client, mut options) in [
        (requests, mock_client, max()),
        (
            default_requests,
            default_client.with_options(max()).unwrap(),
            PhpArray::new(),
        ),
    ] {
        options.insert("body", Value::Resource(php_temp("foo=bar", 0)));
        let client = no_private(client);
        let response = request(&client, "POST", "https://104.26.14.6/", options);

        assert_eq!(307, response.get_status_code().unwrap());
        assert_eq!(
            vec![(Some(0), None), (Some(0), Some(0)), (Some(0), Some(0))],
            *requests.lock().unwrap()
        );
    }
}

#[test]
fn testRedirectsAreReturnedWhenTheyShouldNotBeFollowed() {
    let not_modified = MockResponse::new("", php_array!["http_code" => 304]);
    let client = no_private(MockHttpClient::with_factory(ResponseFactory::sequence([
        FactoryItem::from(redirect_to("https://104.26.14.7/")),
        FactoryItem::from(not_modified),
    ])));

    let options = php_array!["max_redirects" => 0];
    let response = request(&client, "GET", "https://104.26.14.6/", options);
    assert_eq!(302, response.get_status_code().unwrap());
    let response = request(&client, "GET", "https://104.26.14.6/", PhpArray::new());
    assert_eq!(304, response.get_status_code().unwrap());
}

#[test]
fn testRedirectsFollowedByTheClientAreReturnedAsIs() {
    let mock_client = MockHttpClient::with_factory(ResponseFactory::callback(|_, url, options| {
        let Value::Array(extra) = at(options, "extra") else {
            panic!("the \"extra\" option");
        };
        // Like the transports that support "pre_connect", call it before
        // connecting.
        let ip = s("104.26.14.6");
        callback::call(
            at(extra, "pre_connect"),
            &[ip.clone(), ip, Value::Int(443), s(url)],
        )?;

        Ok(Returned::from(MockResponse::new(
            "",
            php_array![
                "http_code" => 302,
                "redirect_url" => "https://104.26.14.8/",
                "redirect_count" => 3,
            ],
        )))
    }));
    let client = no_private(mock_client);

    let options = php_array!["max_redirects" => 3];
    let response = request(&client, "GET", "https://104.26.14.6/", options);

    assert_eq!(302, response.get_status_code().unwrap());
    assert_eq!(Value::Int(3), response.get_info(Some("redirect_count")));
}

#[test]
fn testHostIsCheckedBehindAProxy() {
    let client = no_private(MockHttpClient::with_factory(ResponseFactory::None));

    assert_blocked(
        &client,
        "http://127.0.0.1/",
        php_array!["proxy" => "http://104.26.14.6:3128"],
        "Host \"127.0.0.1\" is blocked for \"http://127.0.0.1/\".",
    );
}

#[test]
fn testPrivateProxyIsBlocked() {
    let client = no_private(NativeHttpClient::default_client());

    assert_blocked(
        &client,
        "http://example.com/",
        php_array![
            "proxy" => "http://127.0.0.1:8057",
            "resolve" => php_array!["example.com" => "104.26.14.6"],
        ],
        "Host \"127.0.0.1\" is blocked for \"http://example.com/\".",
    );
}

#[test]
fn testProxyIsCheckedAtRedirects() {
    let _guard = set_up();
    let client = NoPrivateNetworkHttpClient::new(
        NativeHttpClient::default_client(),
        Some(&["127.0.0.2/32"]),
        &[],
    );

    assert_blocked(
        &client,
        "http://127.0.0.1:8057/302?location=http://localhost:8057/",
        php_array!["proxy" => "http://127.0.0.2:8057", "no_proxy" => "127.0.0.1"],
        "Host \"127.0.0.2\" is blocked for \"http://localhost:8057/\".",
    );
}

#[test]
fn testRedirectTargetsAreCheckedBehindAProxy() {
    fn check<C: HttpClientInterface + 'static>(client: C, kind: &str) {
        let client = no_10(client);
        let options = || php_array!["proxy" => "http://127.0.0.1:8057"];

        let url = "http://localhost:8057/302?location=http://127.0.0.1:8057/";
        let response = request(&client, "GET", url, options());
        assert_eq!(200, response.get_status_code().unwrap(), "{kind}");
        let count = response.get_info(Some("redirect_count"));
        assert_eq!(Value::Int(1), count, "{kind}");

        let url = "http://localhost:8057/302?location=http://10.0.0.5:8057/";
        let message = "Host \"10.0.0.5\" is blocked for \"http://10.0.0.5:8057/\".";
        assert_blocked(&client, url, options(), message);
    }

    let _guard = set_up();
    check(NativeHttpClient::default_client(), "native");
    check(CurlHttpClient::default_client(), "curl");
}

#[test]
fn testEmptyProxyIsNoProxyWithCurl() {
    let _guard = set_up();
    let client = no_10(CurlHttpClient::default_client());

    let url = "http://localhost:8057/302?location=http://127.0.0.1:8057/";
    let response = request(&client, "GET", url, php_array!["proxy" => ""]);

    assert_eq!(200, response.get_status_code().unwrap());
    assert_eq!(Value::Int(1), response.get_info(Some("redirect_count")));
}

#[test]
fn testIpOfTheProxyIsChecked() {
    let client = no_private(get_mock_http_client("10.0.0.5", "OK"));

    assert_blocked(
        &client,
        "http://104.26.14.6/",
        php_array!["proxy" => "http://10.0.0.5:3128"],
        "IP \"10.0.0.5\" is blocked for \"http://104.26.14.6/\".",
    );
}

#[test]
fn testRedirectHostsAreResolvedByTheDecoratedDnsResolvingHttpClient() {
    fn check<C: HttpClientInterface + 'static>(client: C, kind: &str) {
        let resolved_hosts = Arc::new(Mutex::new(Vec::new()));
        let hosts = Arc::clone(&resolved_hosts);
        let client = no_10(DnsResolvingHttpClient::new(client, move |host: &[u8]| {
            let host = String::from_utf8_lossy(host).into_owned();
            let ip = if host == "private.test" {
                "10.0.0.5"
            } else {
                "127.0.0.1"
            };
            hosts.lock().unwrap().push(host);

            Some(ip.as_bytes().to_vec())
        }));

        let url = "http://localhost:8057/302?location=http://public.test:8057/";
        let response = request(&client, "GET", url, PhpArray::new());
        assert_eq!(200, response.get_status_code().unwrap(), "{kind}");
        let count = response.get_info(Some("redirect_count"));
        assert_eq!(Value::Int(1), count, "{kind}");
        assert_eq!(
            vec!["localhost", "public.test"],
            *resolved_hosts.lock().unwrap(),
            "{kind}"
        );

        let url = "http://localhost:8057/302?location=http://private.test:8057/";
        let message = "Host \"private.test\" is blocked for \"http://private.test:8057/\".";
        assert_blocked(&client, url, PhpArray::new(), message);
    }

    let _guard = set_up();
    check(NativeHttpClient::default_client(), "native");
    check(CurlHttpClient::default_client(), "curl");
}
