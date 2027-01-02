//! Port of Tests/Csp/ContentSecurityPolicyHandlerTest.php.
//!
//! Upstream: symfony/web-profiler-bundle Tests/Csp/ContentSecurityPolicyHandlerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use rstest::rstest;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_web_profiler_bundle::csp::{
    ContentSecurityPolicyHandler, CspHandlerInterface, NonceGeneratorInterface, Nonces,
};

/// `bin2hex(random_bytes(16))` of the data providers: any fixed nonce.
const NONCE: &str = "5f2a6a4c1b0d3e9f8a7b6c5d4e3f2a1b";

const REQUEST_SCRIPT_NONCE: &str = "request-with-headers-script-nonce";
const REQUEST_STYLE_NONCE: &str = "request-with-headers-style-nonce";
const RESPONSE_SCRIPT_NONCE: &str = "response-with-headers-script-nonce";
const RESPONSE_STYLE_NONCE: &str = "response-with-headers-style-nonce";

/// `mockNonceGenerator($value)`.
struct StubNonceGenerator(&'static str);

impl NonceGeneratorInterface for StubNonceGenerator {
    fn generate(&self) -> Result<String, Thrown> {
        Ok(self.0.to_owned())
    }
}

fn request_nonce_headers() -> Vec<(&'static str, &'static str)> {
    vec![
        ("X-SymfonyProfiler-Script-Nonce", REQUEST_SCRIPT_NONCE),
        ("X-SymfonyProfiler-Style-Nonce", REQUEST_STYLE_NONCE),
    ]
}

fn response_nonce_headers() -> Vec<(&'static str, &'static str)> {
    vec![
        ("X-SymfonyProfiler-Script-Nonce", RESPONSE_SCRIPT_NONCE),
        ("X-SymfonyProfiler-Style-Nonce", RESPONSE_STYLE_NONCE),
    ]
}

/// `createRequest($headers)`.
fn create_request(headers: &[(&str, &str)]) -> Request {
    let mut request = Request::default();
    request.headers_mut().add(headers.iter().copied()).unwrap();
    request
}

/// `createResponse($headers)`.
fn create_response(headers: &[(&str, &str)]) -> Response {
    let mut response = Response::new(Some(""), 200, ResponseHeaderBag::empty()).unwrap();
    response.headers_mut().add(headers.iter().copied()).unwrap();
    response
}

fn nonces(script: &str, style: &str) -> Nonces {
    Nonces::new(script, style)
}

/// `provideRequestAndResponses()`.
#[rstest]
#[case::generated(nonces(NONCE, NONCE), vec![], vec![])]
#[case::request_and_response_headers(
    nonces(REQUEST_SCRIPT_NONCE, REQUEST_STYLE_NONCE),
    request_nonce_headers(),
    response_nonce_headers()
)]
#[case::request_headers(
    nonces(REQUEST_SCRIPT_NONCE, REQUEST_STYLE_NONCE),
    request_nonce_headers(),
    vec![]
)]
#[case::response_headers(
    nonces(RESPONSE_SCRIPT_NONCE, RESPONSE_STYLE_NONCE),
    vec![],
    response_nonce_headers()
)]
fn testGetNonces(
    #[case] expected_nonce: Nonces,
    #[case] request_headers: Vec<(&str, &str)>,
    #[case] response_headers: Vec<(&str, &str)>,
) {
    let csp_handler = ContentSecurityPolicyHandler::new(Arc::new(StubNonceGenerator(NONCE)));

    let request = create_request(&request_headers);
    let mut response = create_response(&response_headers);
    assert_eq!(
        expected_nonce,
        csp_handler.get_nonces(&request, &mut response).unwrap()
    );
}

/// `'nonce-{NONCE}'`.
fn n() -> String {
    format!("'nonce-{NONCE}'")
}

const CSP: &str = "Content-Security-Policy";
const REPORT: &str = "Content-Security-Policy-Report-Only";
const X_CSP: &str = "X-Content-Security-Policy";

/// `provideRequestAndResponsesForOnKernelResponse()`.
#[rstest]
#[case::no_csp(
    nonces(NONCE, NONCE),
    vec![],
    vec![],
    vec![(CSP, None), (REPORT, None), (X_CSP, None)]
)]
#[case::request_and_response_nonces(
    nonces(REQUEST_SCRIPT_NONCE, REQUEST_STYLE_NONCE),
    request_nonce_headers(),
    response_nonce_headers(),
    vec![(CSP, None), (REPORT, None), (X_CSP, None)]
)]
#[case::request_nonces(
    nonces(REQUEST_SCRIPT_NONCE, REQUEST_STYLE_NONCE),
    request_nonce_headers(),
    vec![],
    vec![(CSP, None), (REPORT, None), (X_CSP, None)]
)]
#[case::response_nonces(
    nonces(RESPONSE_SCRIPT_NONCE, RESPONSE_STYLE_NONCE),
    vec![],
    response_nonce_headers(),
    vec![(CSP, None), (REPORT, None), (X_CSP, None)]
)]
#[case::no_script_or_style_directive(
    nonces(NONCE, NONCE),
    vec![],
    vec![
        (CSP, "frame-ancestors https: ; form-action: https:"),
        (REPORT, "frame-ancestors http: ; form-action: http:"),
    ],
    vec![
        (CSP, Some("frame-ancestors https: ; form-action: https:".to_owned())),
        (REPORT, Some("frame-ancestors http: ; form-action: http:".to_owned())),
        (X_CSP, None),
    ]
)]
#[case::default_src_fallback(
    nonces(NONCE, NONCE),
    vec![],
    vec![
        (CSP, "default-src 'self' domain.com; script-src 'self' 'unsafe-inline'"),
        (REPORT, "default-src 'self' domain-report-only.com; script-src 'self' 'unsafe-inline'"),
    ],
    vec![
        (CSP, Some(format!("default-src 'self' domain.com; script-src 'self' 'unsafe-inline'; style-src 'self' domain.com 'unsafe-inline' {}", n()))),
        (REPORT, Some(format!("default-src 'self' domain-report-only.com; script-src 'self' 'unsafe-inline'; style-src 'self' domain-report-only.com 'unsafe-inline' {}", n()))),
        (X_CSP, None),
    ]
)]
#[case::elem_directives(
    nonces(NONCE, NONCE),
    vec![],
    vec![
        (CSP, "default-src 'self' domain.com; script-src 'self' 'unsafe-inline'; script-src-elem 'self'; style-src 'self' 'unsafe-inline'; style-src-elem 'self'"),
        (REPORT, "default-src 'self' domain-report-only.com; script-src 'self' 'unsafe-inline'; script-src-elem 'self'; style-src 'self' 'unsafe-inline'; style-src-elem 'self'"),
    ],
    vec![
        (CSP, Some(format!("default-src 'self' domain.com; script-src 'self' 'unsafe-inline'; script-src-elem 'self' 'unsafe-inline' {n}; style-src 'self' 'unsafe-inline'; style-src-elem 'self' 'unsafe-inline' {n}", n = n()))),
        (REPORT, Some(format!("default-src 'self' domain-report-only.com; script-src 'self' 'unsafe-inline'; script-src-elem 'self' 'unsafe-inline' {n}; style-src 'self' 'unsafe-inline'; style-src-elem 'self' 'unsafe-inline' {n}", n = n()))),
        (X_CSP, None),
    ]
)]
#[case::default_src_none(
    nonces(NONCE, NONCE),
    vec![],
    vec![(CSP, "default-src 'none'"), (REPORT, "default-src 'none'")],
    vec![
        (CSP, Some(format!("default-src 'none'; script-src 'unsafe-inline' {n}; style-src 'unsafe-inline' {n}", n = n()))),
        (REPORT, Some(format!("default-src 'none'; script-src 'unsafe-inline' {n}; style-src 'unsafe-inline' {n}", n = n()))),
        (X_CSP, None),
    ]
)]
#[case::unsafe_inline_script(
    nonces(NONCE, NONCE),
    vec![],
    vec![(CSP, "script-src 'self' 'unsafe-inline'")],
    vec![(CSP, Some("script-src 'self' 'unsafe-inline'".to_owned())), (X_CSP, None)]
)]
#[case::self_script_and_style(
    nonces(NONCE, NONCE),
    vec![],
    vec![(CSP, "script-src 'self'; style-src 'self'")],
    vec![
        (CSP, Some(format!("script-src 'self' 'unsafe-inline' {n}; style-src 'self' 'unsafe-inline' {n}", n = n()))),
        (X_CSP, None),
    ]
)]
#[case::x_csp_unsafe_inline(
    nonces(NONCE, NONCE),
    vec![],
    vec![(X_CSP, "script-src 'self' 'unsafe-inline'")],
    vec![(X_CSP, Some("script-src 'self' 'unsafe-inline'".to_owned())), (CSP, None)]
)]
#[case::x_csp_self(
    nonces(NONCE, NONCE),
    vec![],
    vec![(X_CSP, "script-src 'self'")],
    vec![(X_CSP, Some(format!("script-src 'self' 'unsafe-inline' {}", n()))), (CSP, None)]
)]
#[case::x_csp_hash(
    nonces(NONCE, NONCE),
    vec![],
    vec![(X_CSP, "script-src 'self' 'unsafe-inline' 'sha384-LALALALALAAL'")],
    vec![
        (X_CSP, Some(format!("script-src 'self' 'unsafe-inline' 'sha384-LALALALALAAL' {}", n()))),
        (CSP, None),
    ]
)]
#[case::both_headers(
    nonces(NONCE, NONCE),
    vec![],
    vec![
        (CSP, "script-src 'self'; style-src 'self'"),
        (X_CSP, "script-src 'self' 'unsafe-inline'; style-src 'self'"),
    ],
    vec![
        (CSP, Some(format!("script-src 'self' 'unsafe-inline' {n}; style-src 'self' 'unsafe-inline' {n}", n = n()))),
        (X_CSP, Some(format!("script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline' {}", n()))),
    ]
)]
fn testOnKernelResponse(
    #[case] expected_nonce: Nonces,
    #[case] request_headers: Vec<(&str, &str)>,
    #[case] response_headers: Vec<(&str, &str)>,
    #[case] expected_csp: Vec<(&str, Option<String>)>,
) {
    let csp_handler = ContentSecurityPolicyHandler::new(Arc::new(StubNonceGenerator(NONCE)));

    let request = create_request(&request_headers);
    let mut response = create_response(&response_headers);
    assert_eq!(
        Some(expected_nonce),
        csp_handler
            .update_response_headers(&request, &mut response)
            .unwrap()
    );

    assert!(!response.headers().has("X-SymfonyProfiler-Script-Nonce"));
    assert!(!response.headers().has("X-SymfonyProfiler-Style-Nonce"));

    let actual: Vec<(&str, Option<String>)> = expected_csp
        .iter()
        .map(|(header, _)| {
            let value = response
                .headers()
                .get(header, None)
                .map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned());
            (*header, value)
        })
        .collect();
    assert_eq!(expected_csp, actual);
}

/// `provideCspHeadersToParseLikeBrowsers()`.
#[rstest]
#[case::tab_after_a_directive_name(
    "script-src\t'self'; style-src 'self'",
    "script-src 'self' 'unsafe-inline' 'nonce-abc'; style-src 'self' 'unsafe-inline' 'nonce-abc'"
)]
#[case::directive_names_in_upper_case(
    "Script-Src 'self'; STYLE-SRC 'self'",
    "script-src 'self' 'unsafe-inline' 'nonce-abc'; style-src 'self' 'unsafe-inline' 'nonce-abc'"
)]
#[case::first_of_duplicate_directives(
    "script-src 'self'; script-src 'unsafe-inline'; style-src 'self'",
    "script-src 'self' 'unsafe-inline' 'nonce-abc'; style-src 'self' 'unsafe-inline' 'nonce-abc'"
)]
#[case::empty_directives(
    "default-src 'self';; ",
    "default-src 'self'; script-src 'self' 'unsafe-inline' 'nonce-abc'; style-src 'self' 'unsafe-inline' 'nonce-abc'"
)]
#[case::several_spaces_between_sources(
    "script-src  'self'  ; style-src 'self'",
    "script-src 'self' 'unsafe-inline' 'nonce-abc'; style-src 'self' 'unsafe-inline' 'nonce-abc'"
)]
fn testCspHeaderIsParsedLikeBrowsersDo(#[case] csp: &str, #[case] expected_csp: &str) {
    assert_updated_csp(csp, expected_csp);
}

/// `provideCspHeadersWithKeywordsInAnyCase()`.
#[rstest]
#[case::unsafe_inline_in_upper_case(
    "script-src 'self' 'UNSAFE-INLINE'; style-src 'self' 'Unsafe-Inline'",
    "script-src 'self' 'UNSAFE-INLINE'; style-src 'self' 'Unsafe-Inline'"
)]
#[case::nonce_in_upper_case(
    "script-src 'self' 'unsafe-inline' 'NONCE-xyz'; style-src 'self' 'UNSAFE-INLINE' 'Nonce-xyz'",
    "script-src 'self' 'unsafe-inline' 'NONCE-xyz' 'nonce-abc'; style-src 'self' 'UNSAFE-INLINE' 'Nonce-xyz' 'nonce-abc'"
)]
#[case::hash_algorithm_in_upper_case(
    "script-src 'unsafe-inline' 'SHA256-xyz='; style-src 'self'",
    "script-src 'unsafe-inline' 'SHA256-xyz=' 'nonce-abc'; style-src 'self' 'unsafe-inline' 'nonce-abc'"
)]
#[case::none_in_upper_case(
    "default-src 'NONE'",
    "default-src 'NONE'; script-src 'unsafe-inline' 'nonce-abc'; style-src 'unsafe-inline' 'nonce-abc'"
)]
fn testCspKeywordsAreCaseInsensitive(#[case] csp: &str, #[case] expected_csp: &str) {
    assert_updated_csp(csp, expected_csp);
}

/// `provideCspHeadersWithStrictDynamic()`.
#[rstest]
#[case::script_src(
    "script-src 'strict-dynamic' 'unsafe-inline' https:; style-src 'unsafe-inline'",
    "script-src 'strict-dynamic' 'unsafe-inline' https: 'nonce-abc'; style-src 'unsafe-inline'"
)]
#[case::script_src_elem(
    "script-src 'unsafe-inline'; script-src-elem 'strict-dynamic' 'unsafe-inline'; style-src 'unsafe-inline'",
    "script-src 'unsafe-inline'; script-src-elem 'strict-dynamic' 'unsafe-inline' 'nonce-abc'; style-src 'unsafe-inline'"
)]
#[case::default_src(
    "default-src 'strict-dynamic' 'unsafe-inline'",
    "default-src 'strict-dynamic' 'unsafe-inline'; script-src 'strict-dynamic' 'unsafe-inline' 'nonce-abc'"
)]
#[case::keyword_in_upper_case(
    "script-src 'STRICT-DYNAMIC' 'unsafe-inline'; style-src 'unsafe-inline'",
    "script-src 'STRICT-DYNAMIC' 'unsafe-inline' 'nonce-abc'; style-src 'unsafe-inline'"
)]
fn testStrictDynamicDisablesUnsafeInlineForScripts(#[case] csp: &str, #[case] expected_csp: &str) {
    assert_updated_csp(csp, expected_csp);
}

/// Asserts the policy of a response with `csp`, after the nonce `abc` is
/// added.
fn assert_updated_csp(csp: &str, expected_csp: &str) {
    let csp_handler = ContentSecurityPolicyHandler::new(Arc::new(StubNonceGenerator("abc")));
    let mut response = create_response(&[("Content-Security-Policy", csp)]);

    csp_handler
        .update_response_headers(&create_request(&[]), &mut response)
        .unwrap();

    assert_eq!(
        Some(expected_csp.to_owned()),
        response
            .headers()
            .get("Content-Security-Policy", None)
            .map(|v| v.to_string_lossy().into_owned())
    );
}

#[test]
fn testResetReEnablesCsp() {
    let csp_handler = ContentSecurityPolicyHandler::new(Arc::new(StubNonceGenerator("")));

    csp_handler.disable_csp();
    csp_handler.reset();

    let mut response = create_response(&[("Content-Security-Policy", "default-src 'self'")]);
    csp_handler
        .update_response_headers(&Request::default(), &mut response)
        .unwrap();

    assert!(response.headers().has("Content-Security-Policy"));
}
