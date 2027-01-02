//! Port of
//! Symfony\Component\HttpClient\Tests\Recorder\Redactor\DefaultRedactorTest.php.
//!
//! `redactBody(null)` gives `null` in PHP; `redact_body()` takes a body
//! that is there.
//!
//! Upstream: symfony/http-client Tests/Recorder/Redactor/DefaultRedactorTest.php

use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_http_client::recorder::redactor::{DefaultRedactor, RedactorInterface as _};
use rstest::rstest;

use crate::php::{at, strings};

/// `$redactor->redactUrl($url)`.
fn url(redactor: &DefaultRedactor, url: &str) -> String {
    String::from_utf8(redactor.redact_url(url.as_bytes())).unwrap()
}

/// `$redactor->redactBody($body)`.
fn body(redactor: &DefaultRedactor, body: &str) -> String {
    String::from_utf8(redactor.redact_body(body.as_bytes())).unwrap()
}

/// `json_decode($redactor->redactBody($body), true)`.
fn json(redactor: &DefaultRedactor, text: &str) -> PhpArray {
    let redacted = body(redactor, text);
    let Ok(Value::Array(decoded)) =
        php2rs_compatibility_tools::value::json::decode_assoc(redacted.as_bytes(), 512, false)
    else {
        panic!("not a JSON array: {redacted}");
    };
    decoded
}

/// `parse_str($redactor->redactBody($body), $result)`.
fn form(redactor: &DefaultRedactor, text: &str) -> PhpArray {
    parse_str(body(redactor, text).as_bytes())
}

#[test]
fn testRedactUrlMasksDenyListedQueryParamsOnly() {
    assert_eq!(
        "https://example.com/path?foo=bar&token=%5BREDACTED%5D",
        url(
            &DefaultRedactor::default(),
            "https://example.com/path?foo=bar&token=secret"
        )
    );
}

#[test]
fn testRedactUrlLeavesUrlWithoutQueryUntouched() {
    assert_eq!(
        "https://example.com/path",
        url(&DefaultRedactor::default(), "https://example.com/path")
    );
}

#[test]
fn testRedactUrlIsDeterministic() {
    let redactor = DefaultRedactor::default();
    let given = "https://example.com/path?token=secret&foo=bar";

    assert_eq!(url(&redactor, given), url(&redactor, given));
}

#[test]
fn testRedactHeadersMasksDenyListedHeadersOnly() {
    let redacted = DefaultRedactor::default().redact_headers(&php_array![
        "authorization" => php_array!["Bearer secret"],
        "x-custom" => php_array!["keep-me"],
    ]);

    assert_eq!(["[REDACTED]"], *strings(at(&redacted, "authorization")));
    assert_eq!(["keep-me"], *strings(at(&redacted, "x-custom")));
}

#[test]
fn testRedactBodyMasksDenyListedJsonFieldsOnly() {
    let decoded = json(
        &DefaultRedactor::default(),
        r#"{"username":"bob","password":"hunter2"}"#,
    );

    assert_eq!(
        php_array!["username" => "bob", "password" => "[REDACTED]"],
        decoded
    );
}

#[test]
fn testRedactBodyLeavesNonJsonBodyUntouched() {
    assert_eq!(
        "not-json=1",
        body(&DefaultRedactor::default(), "not-json=1")
    );
}

#[test]
fn testRedactBodyLeavesNullAndEmptyUntouched() {
    assert_eq!("", body(&DefaultRedactor::default(), ""));
}

#[test]
fn testRedactBodyMasksOAuthTokenResponse() {
    let decoded = json(
        &DefaultRedactor::default(),
        r#"{"access_token":"at","token_type":"Bearer","expires_in":3600,"refresh_token":"rt","id_token":"it","scope":"openid"}"#,
    );

    assert_eq!(
        php_array![
            "access_token" => "[REDACTED]",
            "token_type" => "Bearer",
            "expires_in" => 3600,
            "refresh_token" => "[REDACTED]",
            "id_token" => "[REDACTED]",
            "scope" => "openid",
        ],
        decoded
    );
}

#[test]
fn testRedactBodyLeavesJsonErrorCodeUntouched() {
    let decoded = json(
        &DefaultRedactor::default(),
        r#"{"code":"E_NOT_FOUND","message":"nope"}"#,
    );

    assert_eq!(
        php_array!["code" => "E_NOT_FOUND", "message" => "nope"],
        decoded
    );
}

#[test]
fn testRedactBodyMasksFormEncodedTokenRequest() {
    let result = form(
        &DefaultRedactor::default(),
        "grant_type=authorization_code&code=abc&client_secret=s3cr3t&redirect_uri=https%3A%2F%2Fapp%2Fcb&code_verifier=v",
    );

    assert_eq!(
        php_array![
            "grant_type" => "authorization_code",
            "code" => "[REDACTED]",
            "client_secret" => "[REDACTED]",
            "redirect_uri" => "https://app/cb",
            "code_verifier" => "[REDACTED]",
        ],
        result
    );
}

#[test]
fn testRedactBodyMasksSamlFormPost() {
    let result = form(
        &DefaultRedactor::default(),
        "SAMLResponse=PHNhbWxwOlJlc3BvbnNlPg&RelayState=abc",
    );

    assert_eq!(
        php_array!["SAMLResponse" => "[REDACTED]", "RelayState" => "abc"],
        result
    );
}

#[test]
fn testRedactUrlMasksFragment() {
    let redacted = url(
        &DefaultRedactor::default(),
        "https://app.example/cb#access_token=tok&state=xyz&token_type=bearer",
    );

    assert!(redacted.contains("access_token=%5BREDACTED%5D"));
    assert!(redacted.contains("state=xyz"));
    assert!(redacted.contains("token_type=bearer"));
}

#[test]
fn testRedactHeadersRewritesLocation() {
    let redacted = DefaultRedactor::default().redact_headers(&php_array![
        "location" => php_array!["https://app.example/cb?code=abc&state=xyz"],
        "dpop" => php_array!["proof"],
    ]);

    let location = &strings(at(&redacted, "location"))[0];
    assert!(location.contains("code=%5BREDACTED%5D"));
    assert!(location.contains("state=xyz"));
    assert_eq!(["[REDACTED]"], *strings(at(&redacted, "dpop")));
}

#[test]
fn testConstructorArgumentsAreAddedToTheDefaults() {
    let redactor = DefaultRedactor::new(&["X-Custom-Secret", "sig", "pin"], &[]);

    let redacted = redactor.redact_headers(&php_array![
        "authorization" => php_array!["Bearer secret"],
        "X-Custom-Secret" => php_array!["custom-value"],
    ]);
    assert_eq!(["[REDACTED]"], *strings(at(&redacted, "authorization")));
    assert_eq!(["[REDACTED]"], *strings(at(&redacted, "X-Custom-Secret")));

    assert_eq!(
        "https://example.com/path?foo=bar&token=%5BREDACTED%5D&sig=%5BREDACTED%5D",
        url(
            &redactor,
            "https://example.com/path?foo=bar&token=secret&sig=value"
        )
    );

    assert_eq!(
        php_array!["username" => "bob", "password" => "[REDACTED]", "pin" => "[REDACTED]"],
        json(
            &redactor,
            r#"{"username":"bob","password":"hunter2","pin":"1234"}"#
        )
    );
}

#[test]
fn testRedactBodyMasksNestedJsonObjectsUnderDenyListedKeys() {
    let decoded = json(
        &DefaultRedactor::default(),
        r#"{"password":{"value":"hunter2"},"token":{"access_token":"x","expires_in":3600},"username":"bob"}"#,
    );

    assert_eq!(
        php_array!["password" => "[REDACTED]", "token" => "[REDACTED]", "username" => "bob"],
        decoded
    );
}

#[test]
fn testRedactBodyMasksBracketStyleFormFields() {
    let result = form(
        &DefaultRedactor::default(),
        "user[password]=secret&user[name]=bob&foo=bar",
    );

    assert_eq!(
        php_array![
            "user" => php_array!["password" => "[REDACTED]", "name" => "bob"],
            "foo" => "bar",
        ],
        result
    );
}

#[test]
fn testRedactUrlMasksBracketStyleQueryParams() {
    assert_eq!(
        "https://example.com/x?session[api_key]=%5BREDACTED%5D&a=1",
        url(
            &DefaultRedactor::default(),
            "https://example.com/x?session[api_key]=xyz&a=1"
        )
    );
}

#[test]
fn testRedactUrlMasksQueryPairsInPlace() {
    let redactor = DefaultRedactor::default();

    assert_eq!(
        "https://example.com/x?tag=1&tag=2&a.b=c&flag",
        url(&redactor, "https://example.com/x?tag=1&tag=2&a.b=c&flag")
    );
    assert_eq!(
        "https://example.com/x?tag=2",
        url(&redactor, "https://example.com/x?tag=2")
    );
    assert_eq!(
        "https://example.com/x?a.b=c&token=%5BREDACTED%5D&token=%5BREDACTED%5D&flag",
        url(
            &redactor,
            "https://example.com/x?a.b=c&token=1&token=2&flag"
        )
    );
}

#[test]
fn testRedactUrlMasksFragmentPairsInPlace() {
    assert_eq!(
        "https://example.com/cb#a.b=c&access_token=%5BREDACTED%5D&flag",
        url(
            &DefaultRedactor::default(),
            "https://example.com/cb#a.b=c&access_token=t&flag"
        )
    );
}

#[test]
fn testRedactBodyMasksFormPairsInPlace() {
    assert_eq!(
        "a.b=1&password=%5BREDACTED%5D&a.b=2",
        body(&DefaultRedactor::default(), "a.b=1&password=x&a.b=2")
    );
}

#[test]
fn testRedactUrlMasksUserInfo() {
    let redactor = DefaultRedactor::default();

    assert_eq!(
        "https://%5BREDACTED%5D@example.com/path",
        url(&redactor, "https://user:pw@example.com/path")
    );

    let redacted = url(&redactor, "https://user:pw@example.com/path?token=t&a=1");
    assert!(redacted.contains("%5BREDACTED%5D@example.com/path?"));
    assert!(redacted.contains("token=%5BREDACTED%5D"));
    assert!(redacted.contains("a=1"));
    assert!(!redacted.contains("user:pw"));
}

#[test]
fn testRedactBodyLeavesUntouchedJsonByteIdentical() {
    let given = r#"{"url":"https://x/y","name":"caf\u00e9"}"#;

    assert_eq!(given, body(&DefaultRedactor::default(), given));
}

#[test]
fn testRedactBodyKeepsTheRestOfTheJsonByteIdenticalWhenMasking() {
    assert_eq!(
        r#"{"meta":{},"password":"[REDACTED]","n":1.0,"big":12345678901234567890,"url":"https:\/\/x\/y","name":"caf\u00e9"}"#,
        body(
            &DefaultRedactor::default(),
            r#"{"meta":{},"password":"x","n":1.0,"big":12345678901234567890,"url":"https:\/\/x\/y","name":"caf\u00e9"}"#
        )
    );
}

#[test]
fn testRedactBodyKeepsTheJsonFormattingWhenMasking() {
    let given = r#"{
    "user": {
        "name": "bob",
        "password" : "hunter2" ,
        "roles": ["a", "b"]
    },
    "tokens": [{"access_token": {"nested": true}}, {"scope": "openid"}]
}"#;
    let expected = r#"{
    "user": {
        "name": "bob",
        "password" : "[REDACTED]" ,
        "roles": ["a", "b"]
    },
    "tokens": [{"access_token": "[REDACTED]"}, {"scope": "openid"}]
}"#;

    assert_eq!(expected, body(&DefaultRedactor::default(), given));
}

#[test]
fn testRedactBodyDoesNotMatchKeysInsideStringValues() {
    assert_eq!(
        r#"{"note":"a \"password\": \"x\" inside","password":"[REDACTED]"}"#,
        body(
            &DefaultRedactor::default(),
            r#"{"note":"a \"password\": \"x\" inside","password":"secret"}"#
        )
    );
}

#[test]
fn testRedactBodyMatchesEscapedKeys() {
    assert_eq!(
        r#"{"pass\u0077ord":"[REDACTED]"}"#,
        body(&DefaultRedactor::default(), r#"{"pass\u0077ord":"secret"}"#)
    );
}

#[test]
fn testRedactBodyHandlesLargeBodies() {
    let item = r#"{"id":1,"tags":["a","b"],"meta":{"deep":[1,2]}}"#;
    let given = format!(
        r#"{{"data":[{}],"access_token":"secret"}}"#,
        vec![item; 20000].join(",")
    );

    assert_eq!(
        given.replace("\"secret\"", "\"[REDACTED]\""),
        body(&DefaultRedactor::default(), &given)
    );
}

#[test]
fn testExceptRemovesNamesFromAllLists() {
    let redactor = DefaultRedactor::new(&["pin"], &["Code", "PIN", "Authorization"]);

    let callback = "https://example.com/cb?code=abc&state=xyz";
    assert_eq!(callback, url(&redactor, callback));
    assert_eq!("code=abc&state=xyz", body(&redactor, "code=abc&state=xyz"));
    assert_eq!(r#"{"pin":"1234"}"#, body(&redactor, r#"{"pin":"1234"}"#));
    let headers = php_array!["authorization" => php_array!["Bearer x"]];
    assert_eq!(headers, redactor.redact_headers(&headers));
    assert_eq!(
        r#"{"password":"[REDACTED]"}"#,
        body(&redactor, r#"{"password":"secret"}"#)
    );
}

#[test]
fn testAddedNamesAreMaskedEverywhere() {
    let redactor = DefaultRedactor::new(&["Pin"], &[]);

    assert_eq!(
        php_array!["pin" => php_array!["[REDACTED]"]],
        redactor.redact_headers(&php_array!["pin" => php_array!["1234"]])
    );
    assert_eq!(
        "https://example.com/?pin=%5BREDACTED%5D",
        url(&redactor, "https://example.com/?pin=1234")
    );
    assert_eq!("pin=%5BREDACTED%5D&a=b", body(&redactor, "pin=1234&a=b"));
    assert_eq!(
        r#"{"pin":"[REDACTED]"}"#,
        body(&redactor, r#"{"pin":"1234"}"#)
    );
}

#[test]
fn testRedactBodyMasksCodeInFormPostResponse() {
    assert_eq!(
        php_array!["code" => "[REDACTED]", "state" => "xyz"],
        form(&DefaultRedactor::default(), "code=abc&state=xyz")
    );
}

#[test]
fn testRedactBodyLeavesUntouchedFormBodyByteIdentical() {
    let given = "a.b=1&a.b=2&foo=bar";

    assert_eq!(given, body(&DefaultRedactor::default(), given));
}

#[rstest]
#[case::field_without_a_value(
    "user=a&password=%5BREDACTED%5D&remember",
    "user=a&password=x&remember"
)]
#[case::field_without_a_value_first("remember&password=%5BREDACTED%5D", "remember&password=x")]
#[case::empty_pairs("&user=a&&password=%5BREDACTED%5D&", "&user=a&&password=x&")]
#[case::final_newline("password=%5BREDACTED%5D\r\n", "password=x\r\n")]
#[case::unencoded_spaces(
    "message=a b&password=%5BREDACTED%5D&user=a",
    "message=a b&password=x y&user=a"
)]
#[case::many_fields(
    &("a=b&".repeat(20000) + "password=%5BREDACTED%5D"),
    &("a=b&".repeat(20000) + "password=x")
)]
fn testRedactBodyMasksFormsWithAnyKindOfPairs(#[case] expected: &str, #[case] given: &str) {
    assert_eq!(expected, body(&DefaultRedactor::default(), given));
}

#[rstest]
#[case::html(
    "<!DOCTYPE html>\n<script src=\"https://example.com/js?v=3&key=x\"></script>\n<p>Hello</p>"
)]
#[case::html_without_spaces_before_the_first_ampersand(
    "<title>a&b</title><a href=\"/?a=1&token=x\">c</a> <p>Hello</p>"
)]
#[case::script("(()=>{var u=\"/?a=1&token=x\";f(u)})()")]
#[case::plain_text("See https://example.com/?a=1&token=x for more")]
fn testRedactBodyLeavesTextsWithUrlsUntouched(#[case] given: &str) {
    assert_eq!(given, body(&DefaultRedactor::default(), given));
}

#[rstest]
#[case("\r\n")]
#[case("\n")]
fn testRedactBodyMasksMultipartFields(#[case] eol: &str) {
    let given = concat!(
        "--boundary\n",
        "Content-Disposition: form-data; name=\"user[name]\"\n",
        "\n",
        "bob\n",
        "--boundary\n",
        "Content-Type: text/plain; charset=utf-8\n",
        "Content-Disposition: form-data; name=\"user[password]\"\n",
        "\n",
        "x\n",
        "\n",
        "y\n",
        "--boundary\n",
        "content-disposition: form-data; filename=\"token\"; name=file\n",
        "Content-Type: application/json\n",
        "\n",
        "{\"id\": 1, \"access_token\": \"x\"}\n",
        "--boundary--\n",
    );
    let expected = given
        .replace("x\n\ny", "[REDACTED]")
        .replace("\"x\"", "\"[REDACTED]\"");

    assert_eq!(
        expected.replace('\n', eol),
        body(&DefaultRedactor::default(), &given.replace('\n', eol))
    );
}

#[rstest]
#[case::json_lines(
    "{\"id\": 1}\n{\"password\": \"[REDACTED]\"}\r\n\n[{\"token\": \"[REDACTED]\"}]\nnot json\n",
    "{\"id\": 1}\n{\"password\": \"x\"}\r\n\n[{\"token\": \"x\"}]\nnot json\n"
)]
#[case::server_sent_events(
    "event: login\ndata: {\"access_token\": \"[REDACTED]\"}\n\ndata:{\"token\":\"[REDACTED]\"}\n\ndata: [DONE]\n\n",
    "event: login\ndata: {\"access_token\": \"x\"}\n\ndata:{\"token\":\"x\"}\n\ndata: [DONE]\n\n"
)]
#[case::server_sent_event_with_data_on_several_lines(
    "data: {\ndata:   \"token\": \"[REDACTED]\",\ndata:   \"id\": 1\ndata: }\n\n",
    "data: {\ndata:   \"token\": {\ndata:     \"value\": \"x\"\ndata:   },\ndata:   \"id\": 1\ndata: }\n\n"
)]
#[case::server_sent_events_without_an_empty_line_in_between(
    "data: {\"token\": \"[REDACTED]\"}\ndata: {\"token\": \"[REDACTED]\"}\n",
    "data: {\"token\": \"x\"}\ndata: {\"token\": \"x\"}\n"
)]
fn testRedactBodyMasksEachJsonDocument(#[case] expected: &str, #[case] given: &str) {
    assert_eq!(expected, body(&DefaultRedactor::default(), given));
}
