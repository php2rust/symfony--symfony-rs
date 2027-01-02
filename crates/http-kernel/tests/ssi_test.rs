//! Port of Symfony\Component\HttpKernel\Tests\HttpCache\SsiTest.php.
//!
//! Upstream: symfony/http-kernel Tests/HttpCache/SsiTest.php

use php2rs_rustfony_http_kernel::exception::instance_of;
use php2rs_rustfony_http_kernel::http_cache::{Ssi, SurrogateInterface};

use crate::http_cache::{
    MockCache, create, explode_boundary, header, new_response, one, status_response,
};

fn set_header(
    request: &symfony_http_foundation::request_stack::RequestHandle,
    name: &str,
    value: &str,
) {
    request
        .with_mut(|r| r.headers_mut().set(name.as_bytes(), value, true))
        .unwrap();
}

#[test]
fn testHasSurrogateSsiCapability() {
    let ssi = Ssi::new();

    let request = create("/");
    set_header(&request, "Surrogate-Capability", "abc=\"SSI/1.0\"");
    assert!(ssi.has_surrogate_capability(&request));

    let request = create("/");
    set_header(&request, "Surrogate-Capability", "foobar");
    assert!(!ssi.has_surrogate_capability(&request));

    let request = create("/");
    assert!(!ssi.has_surrogate_capability(&request));
}

#[test]
fn testAddSurrogateSsiCapability() {
    let ssi = Ssi::new();

    let request = create("/");
    ssi.add_surrogate_capability(&request).unwrap();
    let capability = |r: &symfony_http_foundation::request_stack::RequestHandle| {
        r.with(|r| r.headers().get("Surrogate-Capability", None))
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!("symfony=\"SSI/1.0\"", capability(&request));

    ssi.add_surrogate_capability(&request).unwrap();
    assert_eq!(
        "symfony=\"SSI/1.0\", symfony=\"SSI/1.0\"",
        capability(&request)
    );
}

#[test]
fn testAddSurrogateControl() {
    let ssi = Ssi::new();

    let response = new_response("foo <!--#include virtual=\"\" -->", 200, &[]);
    ssi.add_surrogate_control(&response).unwrap();
    assert_eq!(
        Some("content=\"SSI/1.0\"".to_string()),
        header(&response, "Surrogate-Control")
    );

    let response = new_response("foo", 200, &[]);
    ssi.add_surrogate_control(&response).unwrap();
    // assertEquals('', null)
    assert_eq!(None, header(&response, "Surrogate-Control"));
}

#[test]
fn testNeedsSsiParsing() {
    let ssi = Ssi::new();

    let response = new_response(
        "",
        200,
        &[("Surrogate-Control", one("content=\"SSI/1.0\""))],
    );
    assert!(ssi.needs_parsing(&response).unwrap());

    let response = new_response("", 200, &[]);
    assert!(!ssi.needs_parsing(&response).unwrap());
}

#[test]
fn testRenderIncludeTag() {
    let ssi = Ssi::new();

    assert_eq!(
        "<!--#include virtual=\"/\" -->",
        ssi.render_include_tag(b"/", Some(b"/alt"), true, b"")
            .to_string_lossy()
    );
    assert_eq!(
        "<!--#include virtual=\"/\" -->",
        ssi.render_include_tag(b"/", Some(b"/alt"), false, b"")
            .to_string_lossy()
    );
    assert_eq!(
        "<!--#include virtual=\"/\" -->",
        ssi.render_include_tag(b"/", None, true, b"")
            .to_string_lossy()
    );
}

#[test]
fn testProcessDoesNothingIfContentTypeIsNotHtml() {
    let ssi = Ssi::new();

    let request = create("/");
    let response = new_response("", 200, &[("Content-Type", one("text/plain"))]);
    ssi.process(&request, &response).unwrap();

    assert!(!response.with(|r| r.headers().has("x-body-eval")));
}

#[test]
fn testProcess() {
    let ssi = Ssi::new();

    let request = create("/");
    let response1 = new_response("foo <!--#include virtual=\"...\" -->", 200, &[]);
    ssi.process(&request, &response1).unwrap();

    assert_eq!(
        vec!["", "foo ", "...\n\n\n", ""],
        explode_boundary(&response1)
    );
    assert_eq!(Some("SSI".to_string()), header(&response1, "x-body-eval"));

    let response2 = new_response("foo <!--#include virtual=\"foo'\" -->", 200, &[]);
    ssi.process(&request, &response2).unwrap();

    assert_eq!(
        vec!["", "foo ", "foo'\n\n\n", ""],
        explode_boundary(&response2)
    );
}

#[test]
fn testProcessEscapesPhpTags() {
    let ssi = Ssi::new();

    let request = create("/");
    let response = new_response("<?php <? <% <script language=php>", 200, &[]);
    ssi.process(&request, &response).unwrap();

    assert_eq!(
        vec!["", "<?php <? <% <script language=php>", ""],
        explode_boundary(&response)
    );
}

#[test]
fn testProcessLeavesTagsWithoutVirtualAsIs() {
    let ssi = Ssi::new();

    let request = create("/");
    let response = new_response(
        r#"foo <!--#include --> <script>var bio = "<!--#include virtual=\"\/x\" -->";</script> <!--#include virtual="/a" -->"#,
        200,
        &[],
    );
    ssi.process(&request, &response).unwrap();

    assert_eq!(
        vec![
            "",
            r#"foo <!--#include --> <script>var bio = "<!--#include virtual=\"\/x\" -->";</script> "#,
            "/a\n\n\n",
            ""
        ],
        explode_boundary(&response)
    );
}

#[test]
fn testProcessRemoveSurrogateControlHeader() {
    let ssi = Ssi::new();

    let request = create("/");
    let response = new_response(
        "foo <!--#include virtual=\"...\" -->",
        200,
        &[("Surrogate-Control", one("content=\"SSI/1.0\""))],
    );
    ssi.process(&request, &response).unwrap();
    assert_eq!(Some("SSI".to_string()), header(&response, "x-body-eval"));

    response
        .with_mut(|r| {
            r.headers_mut()
                .set(b"Surrogate-Control", "no-store, content=\"SSI/1.0\"", true)
        })
        .unwrap();
    ssi.process(&request, &response).unwrap();
    assert_eq!(Some("SSI".to_string()), header(&response, "x-body-eval"));
    assert_eq!(
        Some("no-store".to_string()),
        header(&response, "surrogate-control")
    );

    response
        .with_mut(|r| {
            r.headers_mut()
                .set(b"Surrogate-Control", "content=\"SSI/1.0\", no-store", true)
        })
        .unwrap();
    ssi.process(&request, &response).unwrap();
    assert_eq!(Some("SSI".to_string()), header(&response, "x-body-eval"));
    assert_eq!(
        Some("no-store".to_string()),
        header(&response, "surrogate-control")
    );
}

#[test]
fn testHandle() {
    let ssi = Ssi::new();
    let cache = MockCache::new(create("/"), vec![new_response("foo", 200, &[])]);
    assert_eq!(
        "foo",
        ssi.handle(&cache, b"/", b"/alt", true)
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn testHandleWhenResponseIsNot200() {
    let ssi = Ssi::new();
    let response = status_response("foo", 404);
    let cache = MockCache::new(create("/"), vec![response]);
    let e = ssi.handle(&cache, b"/", b"/alt", false).unwrap_err();
    assert!(instance_of(e.as_ref(), "RuntimeException"));
}

#[test]
fn testHandleWhenResponseIsNot200AndErrorsAreIgnored() {
    let ssi = Ssi::new();
    let response = status_response("foo", 404);
    let cache = MockCache::new(create("/"), vec![response]);
    assert_eq!(
        "",
        ssi.handle(&cache, b"/", b"/alt", true)
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn testHandleWhenResponseIsNot200AndAltIsPresent() {
    let ssi = Ssi::new();
    let response1 = status_response("foo", 404);
    let response2 = new_response("bar", 200, &[]);
    let cache = MockCache::new(create("/"), vec![response1, response2]);
    assert_eq!(
        "bar",
        ssi.handle(&cache, b"/", b"/alt", false)
            .unwrap()
            .to_string_lossy()
    );
}

/// `$ssi->process()` of a text with a content type.
fn processed(text: &str, content_type: &str) -> Vec<String> {
    let response = new_response(text, 200, &[("Content-Type", one(content_type))]);
    Ssi::new().process(&create("/"), &response).unwrap();
    explode_boundary(&response)
}

#[test]
fn testProcessIgnoresTagsInCdataSections() {
    let cdata = "<![CDATA[<!--#include virtual=\"/a\" -->]]>";
    assert_eq!(
        vec![
            String::new(),
            format!("<r>{cdata}"),
            format!("...\n\n\n{cdata}</r><![CDATA[ <!--#include virtual=\"...\" -->"),
            String::new(),
        ],
        processed(
            &format!(
                "<r>{cdata}<!--#include virtual=\"...\" -->{cdata}</r><![CDATA[ <!--#include virtual=\"...\" -->"
            ),
            "text/xml"
        )
    );

    assert_eq!(
        vec!["", cdata, "...\n\n\n", ""],
        processed(
            &format!("{cdata}<!--#include virtual=\"...\" -->"),
            "text/html"
        )
    );
}

#[test]
fn testProcessDoesNotIgnoreTagsInComments() {
    assert_eq!(
        vec!["", "<!-- ", "...\n\n\n --><!-- ", "/a\n\n\n", ""],
        processed(
            "<!-- <!--#include virtual=\"...\" --> --><!-- <!--#include virtual=\"/a\" -->",
            "text/html"
        )
    );
}
