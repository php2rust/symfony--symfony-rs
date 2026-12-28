//! `Tests\Oidc\OidcDiscoveryTest`.
//!
//! Upstream: symfony/security-http Tests/Oidc/OidcDiscoveryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_security_http::access_token::oidc::oidc_token_handler::DiscoveryCache;
use php2rs_rustfony_security_http::oidc::{OidcDiscovery, OidcDiscoveryOptions};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};
use rstest::rstest;
use symfony_cache::ArrayAdapter;
use symfony_http_client::mock_http_client::MockHttpClient;
use symfony_http_client::response::mock_response::MockResponse;
use symfony_security_core::Error;

use crate::oidc_support::{
    Recorder, StubCache, array_at, client, json, json_response, json_response_with, merge, shared,
    string_at,
};

const URL: &str = "https://provider.example.com/.well-known/openid-configuration";
const ISSUER: &str = "https://provider.example.com";
const MTLS_TOKEN_URL: &str = "https://mtls.provider.example.com/token";

fn configuration() -> PhpArray {
    php_array![
        "issuer" => ISSUER,
        "authorization_endpoint" => "https://provider.example.com/authorize",
        "token_endpoint" => "https://provider.example.com/token",
    ]
}

/// The configuration, with these `mtls_endpoint_aliases`.
fn with_aliases(aliases: impl Into<Value>) -> PhpArray {
    merge(
        &configuration(),
        &php_array!["mtls_endpoint_aliases" => aliases.into()],
    )
}

/// `$configurationUrl` and `$issuer`; the other arguments are the defaults.
fn options(url: &str, issuer: Option<&str>) -> OidcDiscoveryOptions {
    OidcDiscoveryOptions {
        open_id_configuration_url: url.to_owned(),
        issuer: issuer.map(str::to_owned),
        ..OidcDiscoveryOptions::default()
    }
}

fn expected() -> OidcDiscoveryOptions {
    options(URL, Some(ISSUER))
}

/// The checked endpoints and aliases.
fn checking(endpoints: &[&str], aliases: &[&str]) -> OidcDiscoveryOptions {
    let owned = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    OidcDiscoveryOptions {
        checked_endpoints: owned(endpoints),
        checked_mtls_aliases: owned(aliases),
        ..expected()
    }
}

fn new_cache() -> Arc<ArrayAdapter> {
    Arc::new(ArrayAdapter::default())
}

/// `new OidcDiscovery($httpClient, new ArrayAdapter(), ...)`.
fn over(http_client: &Arc<MockHttpClient>, options: OidcDiscoveryOptions) -> OidcDiscovery {
    OidcDiscovery::new(shared(http_client), new_cache(), options)
}

/// The discovery of a provider that answers `$document` once.
fn announcing(document: PhpArray, options: OidcDiscoveryOptions) -> OidcDiscovery {
    over(&client(vec![json_response(document)], None), options)
}

/// A client that always answers the configuration.
fn provider(recorder: &Recorder, base_uri: Option<&str>) -> Arc<MockHttpClient> {
    recorder.client(base_uri, |_| json_response(configuration()))
}

/// A client for which each request fails the test.
fn never_requested() -> Arc<MockHttpClient> {
    Recorder::default().client(None, |_| panic!("The provider must not be contacted."))
}

/// What the cache holds for `$configuration`.
fn entry(configuration: &PhpArray) -> PhpArray {
    php_array!["url" => URL, "payload" => json(configuration)]
}

fn assert_rejected<T: std::fmt::Debug>(result: Result<T, Error>, message: &str) {
    let e = result.unwrap_err();

    assert!(e.is_authentication_exception(), "{e:?}");
    assert!(e.message.contains(message), "{e:?}");
}

fn assert_configuration(discovery: &OidcDiscovery) {
    assert_eq!(configuration(), discovery.get_configuration().unwrap());
}

/// The document is accepted as it is.
fn assert_accepted(document: PhpArray, options: OidcDiscoveryOptions) {
    assert_eq!(
        document.clone(),
        announcing(document, options).get_configuration().unwrap()
    );
}

fn token_endpoint(discovery: &OidcDiscovery) -> String {
    string_at(&discovery.get_configuration().unwrap(), "token_endpoint")
}

#[rstest]
fn testGetConfigurationFetchesAndDecodesTheDocument() {
    let recorder = Recorder::default();
    let discovery = over(&provider(&recorder, None), expected());

    assert_configuration(&discovery);
    assert_configuration(&discovery);
    let requests = recorder.requests();
    assert_eq!(1, requests.len());
    assert_eq!("GET", requests[0].method);
    assert_eq!(URL, requests[0].url);
}

#[rstest]
fn testGetIssuerReturnsTheAnnouncedIssuer() {
    assert_eq!(
        ISSUER,
        announcing(configuration(), expected())
            .get_issuer()
            .unwrap()
    );
}

/// The announced spelling and not the configured one.
///
/// A trailing slash is ignored when the two are compared, so an assertion
/// naming the configured issuer would not be the audience a provider
/// announcing the other spelling verifies against.
#[rstest]
fn testGetIssuerKeepsTheTrailingSlashTheProviderAnnounces() {
    let issuer = format!("{ISSUER}/");
    let discovery = announcing(php_array!["issuer" => issuer.as_str()], expected());

    assert_eq!(issuer, discovery.get_issuer().unwrap());
}

#[rstest]
fn testAnEmptyConfigurationUrlFallsBackToTheWellKnownPath() {
    let recorder = Recorder::default();

    over(&provider(&recorder, None), options("", Some(ISSUER)))
        .get_configuration()
        .unwrap();

    assert_eq!(vec![URL], recorder.urls());
}

#[rstest]
fn testAZeroConfigurationUrlRemainsRelativeToTheIssuer() {
    let recorder = Recorder::default();

    over(&provider(&recorder, None), options("0", Some(ISSUER)))
        .get_configuration()
        .unwrap();

    assert_eq!(vec!["https://provider.example.com/0"], recorder.urls());
}

#[rstest]
fn testGetIssuerRequiresAnExpectedIssuer() {
    let e = announcing(configuration(), options(URL, None))
        .get_issuer()
        .unwrap_err();

    assert!(e.is_a("LogicException"), "{e:?}");
    assert_eq!(
        "The issuer announced at \"https://provider.example.com/.well-known/openid-configuration\" cannot be trusted since no expected issuer was given to check it against: pass one to the constructor of \"Symfony\\Component\\Security\\Http\\Oidc\\OidcDiscovery\".",
        e.message
    );
}

#[rstest]
fn testGetIssuerRejectsACachedDocumentAnnouncingNone() {
    let cache = StubCache::returning(entry(
        &php_array!["token_endpoint" => "https://provider.example.com/token"],
    ));
    let discovery = OidcDiscovery::new(shared(&never_requested()), cache, expected());

    assert_rejected(
        discovery.get_issuer(),
        "does not match the configured issuer",
    );
}

#[rstest]
fn testGetConfigurationRejectsIssuerMismatch() {
    let document = php_array!["issuer" => "https://attacker.example.com"];

    assert_rejected(
        announcing(document, expected()).get_configuration(),
        "does not match the configured issuer",
    );
}

#[rstest]
fn testGetConfigurationRejectsAnIssuerThatIsNotAString() {
    let document = merge(
        &configuration(),
        &php_array!["issuer" => php_array![ISSUER]],
    );

    assert_rejected(
        announcing(document, expected()).get_configuration(),
        "The OIDC provider announced the issuer \"\", which does not match the configured issuer \"https://provider.example.com\".",
    );
}

#[rstest]
#[case::url_derived_key(None)]
#[case::explicit_key(Some("shared.discovery"))]
fn testGetConfigurationRejectsACachedDocumentForAnotherIssuer(#[case] cache_key: Option<&str>) {
    let cache = new_cache();
    let http_client = client(vec![json_response(configuration())], None);
    let discovery_of = |issuer: &str| {
        OidcDiscovery::new(
            shared(&http_client),
            cache.clone(),
            OidcDiscoveryOptions {
                cache_key: cache_key.map(str::to_owned),
                ..options(URL, Some(issuer))
            },
        )
    };
    assert_eq!(ISSUER, discovery_of(ISSUER).get_issuer().unwrap());

    assert_rejected(
        discovery_of("https://other.example.com").get_issuer(),
        "does not match the configured issuer",
    );
    assert_eq!(1, http_client.get_requests_count());
}

#[rstest]
fn testGetConfigurationDoesNotCacheADocumentForAnotherIssuer() {
    let http_client = client(
        vec![
            json_response(php_array!["issuer" => "https://other.example.com"]),
            json_response(configuration()),
        ],
        None,
    );
    let discovery = over(&http_client, expected());

    assert_rejected(
        discovery.get_configuration(),
        "does not match the configured issuer",
    );
    assert_configuration(&discovery);
    assert_eq!(2, http_client.get_requests_count());
}

#[rstest]
#[case::configuration(|discovery: &OidcDiscovery| discovery.get_configuration().map(|_| ()))]
#[case::prefetch(OidcDiscovery::prefetch)]
fn testDiscoveryRejectsAnInsecureConfigurationUrlBeforeSendingARequest(
    #[case] operation: fn(&OidcDiscovery) -> Result<(), Error>,
) {
    let http_client = client(vec![json_response(configuration())], None);
    let discovery = over(
        &http_client,
        options("http://provider.internal/config", Some(ISSUER)),
    );

    assert_rejected(
        operation(&discovery),
        "The OIDC discovery URL \"http://provider.internal/config\" must use HTTPS",
    );
    assert_eq!(0, http_client.get_requests_count());
}

#[rstest]
fn testGetConfigurationRejectsAnInsecureConfigurationUrlEvenWhenCached() {
    let cache = new_cache();
    let http_client = client(vec![json_response(configuration())], None);
    let discovery_of = |issuer| {
        OidcDiscovery::new(
            shared(&http_client),
            cache.clone(),
            options("http://provider.internal/config", issuer),
        )
    };
    discovery_of(None).get_configuration().unwrap();

    assert_rejected(
        discovery_of(Some(ISSUER)).get_configuration(),
        "must use HTTPS",
    );
    assert_eq!(1, http_client.get_requests_count());
}

#[rstest]
#[case::https("https://metadata.example.com/")]
#[case::http("http://metadata.example.com/")]
fn testGetConfigurationKeepsRelativeUrlsForAStandaloneHttpClient(#[case] base_uri: &str) {
    let recorder = Recorder::default();

    assert_configuration(&over(
        &provider(&recorder, Some(base_uri)),
        options("config", None),
    ));
    assert_eq!(vec![format!("{base_uri}config")], recorder.urls());
}

/// Providers do announce an issuer ending with a slash (Authentik does), while
/// the configured one is normalized without it: the check must not reject
/// them.
#[rstest]
fn testGetConfigurationAcceptsAnAnnouncedIssuerWithATrailingSlash() {
    assert_accepted(php_array!["issuer" => format!("{ISSUER}/")], expected());
}

#[rstest]
fn testGetConfigurationAcceptsAnExpectedIssuerWithATrailingSlash() {
    assert_accepted(
        php_array!["issuer" => ISSUER],
        options(URL, Some("https://provider.example.com/")),
    );
}

/// The firewall configuration cannot check a `provider_uri` coming from an
/// environment variable, so the resolved value is checked here instead.
#[rstest]
fn testGetConfigurationRejectsAnInsecureIssuer() {
    let discovery = over(
        &never_requested(),
        options(
            "http://provider.example.com/.well-known/openid-configuration",
            Some("http://provider.example.com"),
        ),
    );

    assert_rejected(discovery.get_configuration(), "must use HTTPS");
}

/// `parse_url()` returns the scheme as it is written, and a scheme is
/// case-insensitive.
#[rstest]
fn testGetConfigurationAcceptsAnIssuerWithAnUppercaseScheme() {
    let issuer = "HTTPS://provider.example.com";

    assert_accepted(php_array!["issuer" => issuer], options(URL, Some(issuer)));
}

/// A loopback host or a name RFC 6761, Section 6.3 reserves for the loopback
/// interface.
#[rstest]
#[case::localhost("http://localhost:8080")]
#[case::ipv4_loopback("http://127.0.0.1:8080")]
#[case::ipv6_loopback("http://[::1]:8080")]
#[case::localhost_subdomain("http://keycloak.localhost")]
fn testGetConfigurationAllowsInsecureIssuersForLocalDevelopment(#[case] issuer: &str) {
    assert_accepted(
        php_array!["issuer" => issuer],
        options(
            &format!("{issuer}/.well-known/openid-configuration"),
            Some(issuer),
        ),
    );
}

/// RFC 6761, Section 6.2 reserves ".test" without tying it to the loopback
/// interface, so the name resolves like any other and plain HTTP is not
/// confidential there.
#[rstest]
fn testGetConfigurationRejectsATestDomainIssuer() {
    let issuer = "http://keycloak.test";
    let discovery = announcing(
        php_array!["issuer" => issuer],
        options(
            "http://keycloak.test/.well-known/openid-configuration",
            Some(issuer),
        ),
    );

    assert_rejected(discovery.get_configuration(), "must use HTTPS");
}

/// The access-token handlers have no client to issuer mapping, so they opt
/// out.
#[rstest]
fn testGetConfigurationSkipsTheIssuerCheckWhenNoIssuerIsExpected() {
    assert_accepted(
        php_array!["issuer" => "https://somewhere.example.com"],
        options(URL, None),
    );
}

#[rstest]
fn testGetConfigurationUsesARelativeUrlByDefault() {
    let recorder = Recorder::default();
    let http_client = provider(&recorder, Some("https://provider.example.com/"));

    assert_configuration(&over(&http_client, OidcDiscoveryOptions::default()));
    assert_eq!(vec![URL], recorder.urls());
}

/// Several documents are fetched concurrently by prefetching them all before
/// reading any of them, which is what `OidcTokenHandler` does with its
/// discovery clients. The prefetched response is reused.
#[rstest]
fn testPrefetchSendsTheRequestThatGetConfigurationConsumes() {
    let http_client = client(vec![json_response(configuration())], None);
    let discovery = over(&http_client, expected());

    discovery.prefetch().unwrap();

    assert_configuration(&discovery);
    assert_eq!(1, http_client.get_requests_count());
}

#[rstest]
fn testPrefetchSendsNothingWhenTheDocumentIsCached() {
    let http_client = client(vec![json_response(configuration())], None);
    let discovery = over(&http_client, expected());
    discovery.get_configuration().unwrap();

    discovery.prefetch().unwrap();

    assert_configuration(&discovery);
    assert_eq!(1, http_client.get_requests_count());
}

/// Another process may store the document between the prefetch and the read:
/// the response is then useless, and must not be consumed the next time the
/// entry expires, hours later, on the same long-running instance.
#[rstest]
fn testPrefetchDropsItsRequestWhenTheEntryIsWarmedInBetween() {
    let document = |path: &str| {
        php_array![
            "issuer" => ISSUER,
            "token_endpoint" => format!("https://provider.example.com/{path}"),
        ]
    };
    let http_client = client(
        vec![
            json_response(document("prefetched")),
            json_response(document("fresh")),
        ],
        None,
    );
    let cache = new_cache();
    let discovery = OidcDiscovery::new(
        shared(&http_client),
        cache.clone(),
        OidcDiscoveryOptions {
            cache_key: Some("the.key".to_owned()),
            ..expected()
        },
    );
    discovery.prefetch().unwrap();

    let mut item = cache.get_item(b"the.key").unwrap();
    item.set(Value::Array(entry(&document("warmed"))));
    assert!(cache.save(&item));
    assert_eq!(
        "https://provider.example.com/warmed",
        token_endpoint(&discovery)
    );

    cache.delete_item(b"the.key").unwrap();
    // The memoized document survives the deleted entry until reset().
    assert_eq!(
        "https://provider.example.com/warmed",
        token_endpoint(&discovery)
    );

    // After reset(), the dropped prefetch response must not be consumed: the
    // expired entry triggers a new request instead.
    discovery.reset();
    assert_eq!(
        "https://provider.example.com/fresh",
        token_endpoint(&discovery)
    );
}

#[rstest]
fn testGetSecureEndpointReturnsTheAnnouncedEndpoint() {
    assert_eq!(
        "https://provider.example.com/token",
        announcing(configuration(), expected())
            .get_secure_endpoint("token_endpoint")
            .unwrap()
    );
}

#[rstest]
fn testGetSecureEndpointRejectsAnEndpointThatIsNotAnnounced() {
    assert_rejected(
        announcing(configuration(), expected()).get_secure_endpoint("userinfo_endpoint"),
        "does not announce any \"userinfo_endpoint\"",
    );
}

/// Requiring HTTPS on the configured issuer is worth nothing if the endpoints
/// it announces are used as they are: a tampered or misconfigured discovery
/// document would otherwise downgrade the requests carrying the code and the
/// tokens.
#[rstest]
fn testGetSecureEndpointRejectsAnInsecureEndpoint() {
    let document = php_array![
        "issuer" => ISSUER,
        "token_endpoint" => "http://provider.example.com/token",
    ];

    assert_rejected(
        announcing(document, expected()).get_secure_endpoint("token_endpoint"),
        "must use HTTPS",
    );
}

/// The token endpoint is the announced one, not an alias.
fn assert_token_endpoint(document: PhpArray, options: OidcDiscoveryOptions) {
    assert_eq!(
        "https://provider.example.com/token",
        announcing(document, options)
            .get_secure_endpoint("token_endpoint")
            .unwrap()
    );
}

#[rstest]
fn testGetSecureEndpointNeverReturnsTheMtlsAlias() {
    assert_token_endpoint(
        with_aliases(php_array!["token_endpoint" => MTLS_TOKEN_URL]),
        expected(),
    );
}

#[rstest]
#[case::plain_http(
    Value::from("http://127.0.0.1:8443/token"),
    "The \"mtls_endpoint_aliases.token_endpoint\" found in the OIDC discovery document must use the \"https\" scheme, \"http\" given."
)]
#[case::empty(
    Value::from(""),
    "The \"mtls_endpoint_aliases.token_endpoint\" is missing from the OIDC discovery document."
)]
#[case::not_a_url(
    Value::Null,
    "The \"mtls_endpoint_aliases.token_endpoint\" is missing from the OIDC discovery document."
)]
fn testAnUnusableAliasOfARequestedEndpointIsRefusedBeforeTheDocumentIsCached(
    #[case] alias: Value,
    #[case] expected_message: &str,
) {
    let http_client = client(
        vec![
            json_response(with_aliases(php_array!["token_endpoint" => alias])),
            json_response(with_aliases(php_array!["token_endpoint" => MTLS_TOKEN_URL])),
        ],
        None,
    );
    let discovery = over(
        &http_client,
        checking(&["token_endpoint"], &["token_endpoint"]),
    );

    let e = discovery.get_configuration().unwrap_err();
    assert!(e.is_authentication_exception(), "{e:?}");
    assert_eq!(expected_message, e.message);

    let aliases = array_at(
        &discovery.get_configuration().unwrap(),
        "mtls_endpoint_aliases",
    );
    assert_eq!(MTLS_TOKEN_URL, string_at(&aliases, "token_endpoint"));
    assert_eq!(2, http_client.get_requests_count());
}

#[rstest]
fn testAnUnusableAliasOfAnEndpointThisClientDoesNotRequestIsIgnored() {
    let document = with_aliases(php_array![
        "authorization_endpoint" => "http://mtls.provider.example.com/authorize",
        "token_endpoint" => MTLS_TOKEN_URL,
    ]);
    let discovery = announcing(
        document,
        checking(
            &["authorization_endpoint", "token_endpoint"],
            &["token_endpoint"],
        ),
    );

    assert_eq!(
        "https://provider.example.com/authorize",
        discovery
            .get_secure_endpoint("authorization_endpoint")
            .unwrap()
    );
}

#[rstest]
fn testNoAliasIsCheckedWhenNoneIsRequested() {
    assert_token_endpoint(
        with_aliases(php_array!["token_endpoint" => "http://mtls.provider.example.com/token"]),
        checking(&["authorization_endpoint", "token_endpoint"], &[]),
    );
}

#[rstest]
fn testADocumentAnnouncingNoAliasIsAcceptedWhenAliasesAreChecked() {
    assert_token_endpoint(
        configuration(),
        checking(&["token_endpoint"], &["token_endpoint"]),
    );
}

#[rstest]
fn testMtlsEndpointAliasesThatAreNotAnObjectAreIgnored() {
    assert_token_endpoint(
        with_aliases("https://mtls.provider.example.com"),
        checking(&["token_endpoint"], &["token_endpoint"]),
    );
}

/// The endpoint of a provider on the loopback interface.
fn assert_loopback_endpoint(endpoint: &str, url: &str) {
    let issuer = "http://localhost:8080";
    let discovery = announcing(
        php_array!["issuer" => issuer, endpoint => url],
        options(
            "http://localhost:8080/.well-known/openid-configuration",
            Some(issuer),
        ),
    );

    assert_eq!(url, discovery.get_secure_endpoint(endpoint).unwrap());
}

#[rstest]
fn testGetSecureEndpointAllowsALoopbackAuthorizationEndpoint() {
    assert_loopback_endpoint("authorization_endpoint", "http://localhost:8080/authorize");
}

#[rstest]
fn testGetSecureEndpointAllowsALoopbackTokenEndpoint() {
    assert_loopback_endpoint("token_endpoint", "http://localhost:8080/token");
}

/// An issuer coming from an environment variable is a placeholder while the
/// container compiles, so its trailing slash can only be trimmed here:
/// appending the well-known path to `https://provider.example.com/` would
/// otherwise carry a double slash.
#[rstest]
fn testGetConfigurationAppendsARelativeUrlToTheIssuer() {
    let recorder = Recorder::default();
    let discovery = over(
        &provider(&recorder, None),
        OidcDiscoveryOptions {
            issuer: Some(format!("{ISSUER}/")),
            ..OidcDiscoveryOptions::default()
        },
    );

    assert_configuration(&discovery);
    assert_eq!(vec![URL], recorder.urls());
}

/// The provider answers `$response`, which is not a document.
fn assert_response_rejected(response: Arc<MockResponse>, message: &str) {
    assert_rejected(
        over(&client(vec![response], None), expected()).get_configuration(),
        message,
    );
}

#[rstest]
fn testGetConfigurationConvertsTransportErrorsToAuthenticationException() {
    assert_response_rejected(
        MockResponse::new("", php_array!["http_code" => 500]),
        "The OIDC discovery document could not be fetched",
    );
}

/// An error response whose body happens to decode leaves no JSON failure to
/// fall back on, so the HTTP status itself has to be what rejects the
/// document.
#[rstest]
fn testGetConfigurationRejectsAnErrorResponseWhoseBodyIsValidJson() {
    assert_response_rejected(
        json_response_with(configuration(), php_array!["http_code" => 500]),
        "The OIDC discovery document could not be fetched",
    );
}

/// The malformed payload was not stored, so the next read hits the provider
/// again instead of replaying the failure until the entry expires.
#[rstest]
fn testGetConfigurationDoesNotCacheAMalformedDocument() {
    let cache = new_cache();
    let http_client = client(
        vec![
            MockResponse::new(
                "not json",
                php_array!["response_headers" => php_array!["content-type" => "application/json"]],
            ),
            json_response(configuration()),
        ],
        None,
    );
    let discovery = OidcDiscovery::new(shared(&http_client), cache.clone(), expected());

    assert_rejected(discovery.get_configuration(), "");

    let stored = format!("{:?}", cache.get_values(false));
    assert!(!stored.contains("not json"), "{stored}");
    assert_configuration(&discovery);
}

#[rstest]
fn testGetConfigurationRejectsAnOversizedDocument() {
    let body = " ".repeat(1024 * 1024 + 1);

    assert_response_rejected(
        MockResponse::new(body.as_str(), PhpArray::new()),
        "exceeds the maximum size",
    );
}

/// The payload is stored as-is, next to the URL that served it: the URL tells
/// the endpoint checks what transport carried the document, even on a warm
/// cache.
#[rstest]
fn testGetConfigurationCachesTheRawPayload() {
    let cache = new_cache();
    let http_client = client(vec![json_response(configuration())], None);
    OidcDiscovery::new(shared(&http_client), cache.clone(), expected())
        .get_configuration()
        .unwrap();

    let values: Vec<Value> = cache
        .get_values(false)
        .into_iter()
        .map(|(key, _)| cache.get_item(&key).unwrap().get())
        .collect();
    assert_eq!(vec![Value::Array(entry(&configuration()))], values);
}

/// The keys that the discovery reads.
fn cache_keys(options: OidcDiscoveryOptions) -> Vec<String> {
    let cache = StubCache::returning(entry(&configuration()));
    OidcDiscovery::new(shared(&never_requested()), cache.clone(), options)
        .get_configuration()
        .unwrap();
    cache.keys()
}

#[rstest]
fn testGetConfigurationUsesTheGivenCacheKey() {
    assert_eq!(
        vec!["the.custom.key"],
        cache_keys(OidcDiscoveryOptions {
            cache_key: Some("the.custom.key".to_owned()),
            ..expected()
        })
    );
}

/// `'oidc_discovery.'.hash('xxh128', self::URL)`.
#[rstest]
fn testGetConfigurationDerivesTheCacheKeyFromTheUrl() {
    assert_eq!(
        vec!["oidc_discovery.e281658877f5581b2b07f06cab8155f3"],
        cache_keys(expected())
    );
}

/// The lifetimes that the cache item gets.
fn expirations(cache_ttl: Option<i64>) -> Vec<i64> {
    let cache = Arc::new(StubCache::default());
    let http_client = client(vec![json_response(configuration())], None);
    let discovery = OidcDiscovery::new(
        shared(&http_client),
        cache.clone(),
        OidcDiscoveryOptions {
            cache_ttl,
            ..expected()
        },
    );
    assert_configuration(&discovery);
    cache.expirations()
}

#[rstest]
fn testGetConfigurationLeavesTheLifetimeToThePoolWhenTtlIsNull() {
    assert_eq!(Vec::<i64>::new(), expirations(None));
}

#[rstest]
fn testGetConfigurationAppliesTheGivenTtl() {
    assert_eq!(vec![60], expirations(Some(60)));
}

#[rstest]
fn testGetConfigurationRejectsAScalarJsonResponse() {
    assert_response_rejected(
        MockResponse::new("123", PhpArray::new()),
        "The document is not a JSON object",
    );
}

/// Whatever another writer left under the key is refused, never served as a
/// document.
#[rstest]
fn testGetConfigurationRejectsAForeignCacheEntry() {
    let cache = StubCache::returning_value(Value::from("\"scalar\""));
    let discovery = OidcDiscovery::new(shared(&never_requested()), cache, expected());

    assert_rejected(discovery.get_configuration(), "could not be fetched");
}

/// A discovery over a cache that never stores.
fn uncached(recorder: &Recorder) -> OidcDiscovery {
    let cache: Arc<dyn DiscoveryCache> = Arc::new(StubCache::default());
    OidcDiscovery::new(shared(&provider(recorder, None)), cache, expected())
}

/// A single login callback reads the cache and decodes the document 3 times:
/// once for the issuer check, once for the `token_endpoint`, once for the
/// `userinfo_endpoint`, and `start()` adds one more for the
/// `authorization_endpoint`. With memoization, a single HTTP request is sent
/// even when the cache TTL is 0 (`expiresAfter(0)` stores nothing).
#[rstest]
fn testGetConfigurationMemoizesTheDecodedDocument() {
    let recorder = Recorder::default();
    let discovery = uncached(&recorder);

    assert_configuration(&discovery);
    discovery
        .get_secure_endpoint("authorization_endpoint")
        .unwrap();
    discovery.get_secure_endpoint("token_endpoint").unwrap();

    assert_eq!(vec![URL], recorder.urls());
}

#[rstest]
fn testResetClearsTheMemoizedDocument() {
    let recorder = Recorder::default();
    let discovery = uncached(&recorder);

    assert_configuration(&discovery);
    assert_eq!(1, recorder.requests().len());

    discovery.reset();

    assert_configuration(&discovery);
    assert_eq!(2, recorder.requests().len());
}
