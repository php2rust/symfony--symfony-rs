//! Port of Symfony\Component\HttpClient\Tests\NoPrivateNetworkHttpClientTest.php.
//!
//! `DnsMock::withMockedHosts()` is `native_http_client::with_mocked_hosts()`:
//! an `A` record is an IPv4 address and an `AAAA` record an IPv6 one. The
//! mocked hosts are global, so the tests that set them hold the test
//! lock of [`set_up`].
//!
//! Upstream: symfony/http-client Tests/NoPrivateNetworkHttpClientTest.php

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php_value::{PhpArray, Value};
use symfony_http_client::native_http_client::with_mocked_hosts;
use symfony_http_client::{
    FactoryItem, HttpClientInterface, MockHttpClient, MockResponse, NativeHttpClient,
    NoPrivateNetworkHttpClient, ResponseFactory, Returned,
};

use crate::http_client_test_case::{closure, expect_exception, options, request, set_up, text};
use crate::php::{assoc, at, s, strings};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\HttpClient\\Exception\\TransportException";
const INVALID_ARGUMENT: &str =
    "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException";

/// `getExcludeIpData()`: IP, subnets, whether the request must throw.
const EXCLUDE_IP_DATA: [(&str, &[&str], bool, bool); 22] = [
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
    ("172.16.0.1", &["10.0.0.0/8", "192.168.0.0/16"], true, false),
    ("fc00::1", &["fe80::/10", "::ffff:0:0/96"], true, false),
    // public
    ("104.26.14.6", &[], false, false),
    ("104.26.14.6", &["104.26.14.0/24"], true, true),
    ("2606:4700:20::681a:e06", &[], false, false),
    ("2606:4700:20::681a:e06", &["2606:4700:20::/43"], true, true),
];

/// `getExcludeHostData()`: `getExcludeIpData()`, then these.
const EXCLUDE_HOST_DATA: [(&str, &[&str], bool, bool); 4] = [
    // no ipv4/ipv6 at all
    ("2606:4700:20::681a:e06", &["::/0"], true, true),
    ("104.26.14.6", &["0.0.0.0/0"], true, true),
    // weird scenarios (e.g.: when trying to match ipv4 address on ipv6 subnet)
    ("10.0.0.1", &["fc00::/7"], true, true),
    ("fc00::1", &["10.0.0.0/8"], true, true),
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
    let data: [AllowListCase; 9] = [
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
fn testRedirectToADifferentSchemeDropsCredentials() {
    let _guard = set_up();
    if !crate::test_redirect_server::start() {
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
        "https://127.0.0.1:8059/",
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
        "http://127.0.0.1:8059/",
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
