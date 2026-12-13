//! Port of Symfony\Component\HttpKernel\Tests\HttpCache\EsiTest.php.
//! `assertSame($response, $esi->process(...))` is handle identity.
//!
//! Upstream: symfony/http-kernel Tests/HttpCache/EsiTest.php

use symfony_http_kernel::exception::{class_of, instance_of};
use symfony_http_kernel::http_cache::{Esi, SurrogateInterface};

use crate::http_cache::{
    MockCache, content, create, explode_boundary, header, new_response, one, status_response,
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
fn testHasSurrogateEsiCapability() {
    let esi = Esi::new();

    let request = create("/");
    set_header(&request, "Surrogate-Capability", "abc=\"ESI/1.0\"");
    assert!(esi.has_surrogate_capability(&request));

    let request = create("/");
    set_header(&request, "Surrogate-Capability", "foobar");
    assert!(!esi.has_surrogate_capability(&request));

    let request = create("/");
    assert!(!esi.has_surrogate_capability(&request));
}

#[test]
fn testAddSurrogateEsiCapability() {
    let esi = Esi::new();

    let request = create("/");
    esi.add_surrogate_capability(&request).unwrap();
    let capability = |r: &symfony_http_foundation::request_stack::RequestHandle| {
        r.with(|r| r.headers().get("Surrogate-Capability", None))
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!("symfony=\"ESI/1.0\"", capability(&request));

    esi.add_surrogate_capability(&request).unwrap();
    assert_eq!(
        "symfony=\"ESI/1.0\", symfony=\"ESI/1.0\"",
        capability(&request)
    );
}

#[test]
fn testAddSurrogateControl() {
    let esi = Esi::new();

    let response = new_response("foo <esi:include src=\"\" />", 200, &[]);
    esi.add_surrogate_control(&response).unwrap();
    assert_eq!(
        Some("content=\"ESI/1.0\"".to_string()),
        header(&response, "Surrogate-Control")
    );

    let response = new_response("foo", 200, &[]);
    esi.add_surrogate_control(&response).unwrap();
    // assertEquals('', null)
    assert_eq!(None, header(&response, "Surrogate-Control"));
}

#[test]
fn testNeedsEsiParsing() {
    let esi = Esi::new();

    let response = new_response(
        "",
        200,
        &[("Surrogate-Control", one("content=\"ESI/1.0\""))],
    );
    assert!(esi.needs_parsing(&response).unwrap());

    let response = new_response("", 200, &[]);
    assert!(!esi.needs_parsing(&response).unwrap());
}

#[test]
fn testRenderIncludeTag() {
    let esi = Esi::new();

    assert_eq!(
        "<esi:include src=\"/\" onerror=\"continue\" alt=\"/alt\" />",
        esi.render_include_tag(b"/", Some(b"/alt"), true, b"")
            .to_string_lossy()
    );
    assert_eq!(
        "<esi:include src=\"/\" alt=\"/alt\" />",
        esi.render_include_tag(b"/", Some(b"/alt"), false, b"")
            .to_string_lossy()
    );
    assert_eq!(
        "<esi:include src=\"/\" onerror=\"continue\" />",
        esi.render_include_tag(b"/", None, true, b"")
            .to_string_lossy()
    );
    assert_eq!(
        "<esi:comment text=\"some comment\" />\n<esi:include src=\"/\" onerror=\"continue\" alt=\"/alt\" />",
        esi.render_include_tag(b"/", Some(b"/alt"), true, b"some comment")
            .to_string_lossy()
    );
}

#[test]
fn testProcessDoesNothingIfContentTypeIsNotHtml() {
    let esi = Esi::new();

    let request = create("/");
    let response = new_response("", 200, &[("Content-Type", one("text/plain"))]);
    assert!(esi.process(&request, &response).unwrap().same(&response));

    assert!(!response.with(|r| r.headers().has("x-body-eval")));
}

#[test]
fn testMultilineEsiRemoveTagsAreRemoved() {
    let esi = Esi::new();

    let request = create("/");
    let response = new_response(
        "<esi:remove> <a href=\"http://www.example.com\">www.example.com</a> </esi:remove> Keep this<esi:remove>\n <a>www.example.com</a> </esi:remove> And this",
        200,
        &[],
    );
    assert!(esi.process(&request, &response).unwrap().same(&response));

    let content = content(&response).unwrap();
    assert_eq!(" Keep this And this", &content[24..content.len() - 24]);
}

#[test]
fn testCommentTagsAreRemoved() {
    let esi = Esi::new();

    let request = create("/");
    let response = new_response(
        "<esi:comment text=\"some comment &gt;\" /> Keep this",
        200,
        &[],
    );
    assert!(esi.process(&request, &response).unwrap().same(&response));

    let content = content(&response).unwrap();
    assert_eq!(" Keep this", &content[24..content.len() - 24]);
}

#[test]
fn testProcess() {
    let esi = Esi::new();

    let request = create("/");
    let response1 = new_response(
        "foo <esi:comment text=\"some comment\" /><esi:include src=\"...\" alt=\"alt\" onerror=\"continue\" />",
        200,
        &[],
    );
    assert!(esi.process(&request, &response1).unwrap().same(&response1));

    assert_eq!(
        vec!["", "foo ", "...\nalt\n1\n", ""],
        explode_boundary(&response1)
    );
    assert_eq!(Some("ESI".to_string()), header(&response1, "x-body-eval"));

    let response2 = new_response(
        "foo <esi:comment text=\"some comment\" /><esi:include src=\"foo'\" alt=\"bar'\" onerror=\"continue\" />",
        200,
        &[],
    );
    assert!(esi.process(&request, &response2).unwrap().same(&response2));

    assert_eq!(
        vec!["", "foo ", "foo'\nbar'\n1\n", ""],
        explode_boundary(&response2)
    );

    let response3 = new_response("foo <esi:include src=\"...\" />", 200, &[]);
    assert!(esi.process(&request, &response3).unwrap().same(&response3));

    assert_eq!(
        vec!["", "foo ", "...\n\n\n", ""],
        explode_boundary(&response3)
    );

    let response4 = new_response("foo <esi:include src=\"...\"></esi:include>", 200, &[]);
    assert!(esi.process(&request, &response4).unwrap().same(&response4));

    assert_eq!(
        vec!["", "foo ", "...\n\n\n", ""],
        explode_boundary(&response4)
    );
}

#[test]
fn testProcessEscapesPhpTags() {
    let esi = Esi::new();

    let request = create("/");
    let response = new_response("<?php <? <% <script language=php>", 200, &[]);
    assert!(esi.process(&request, &response).unwrap().same(&response));

    assert_eq!(
        vec!["", "<?php <? <% <script language=php>", ""],
        explode_boundary(&response)
    );
}

#[test]
fn testProcessWhenNoSrcInAnEsi() {
    let esi = Esi::new();

    let request = create("/");
    let response = new_response("foo <esi:include />", 200, &[]);
    let e = esi.process(&request, &response).unwrap_err();
    assert!(
        instance_of(e.as_ref(), "RuntimeException"),
        "{}",
        class_of(e.as_ref())
    );
}

#[test]
fn testProcessRemoveSurrogateControlHeader() {
    let esi = Esi::new();

    let request = create("/");
    let response = new_response(
        "foo <esi:include src=\"...\" />",
        200,
        &[("Surrogate-Control", one("content=\"ESI/1.0\""))],
    );
    assert!(esi.process(&request, &response).unwrap().same(&response));
    assert_eq!(Some("ESI".to_string()), header(&response, "x-body-eval"));

    response
        .with_mut(|r| {
            r.headers_mut()
                .set(b"Surrogate-Control", "no-store, content=\"ESI/1.0\"", true)
        })
        .unwrap();
    assert!(esi.process(&request, &response).unwrap().same(&response));
    assert_eq!(Some("ESI".to_string()), header(&response, "x-body-eval"));
    assert_eq!(
        Some("no-store".to_string()),
        header(&response, "surrogate-control")
    );

    response
        .with_mut(|r| {
            r.headers_mut()
                .set(b"Surrogate-Control", "content=\"ESI/1.0\", no-store", true)
        })
        .unwrap();
    assert!(esi.process(&request, &response).unwrap().same(&response));
    assert_eq!(Some("ESI".to_string()), header(&response, "x-body-eval"));
    assert_eq!(
        Some("no-store".to_string()),
        header(&response, "surrogate-control")
    );
}

#[test]
fn testHandle() {
    let esi = Esi::new();
    let cache = MockCache::new(create("/"), vec![new_response("foo", 200, &[])]);
    assert_eq!(
        "foo",
        esi.handle(&cache, b"/", b"/alt", true)
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn testHandleWhenResponseIsNot200() {
    let esi = Esi::new();
    let response = status_response("foo", 404);
    let cache = MockCache::new(create("/"), vec![response]);
    let e = esi.handle(&cache, b"/", b"/alt", false).unwrap_err();
    assert!(instance_of(e.as_ref(), "RuntimeException"));
}

#[test]
fn testHandleWhenResponseIsNot200AndErrorsAreIgnored() {
    let esi = Esi::new();
    let response = status_response("foo", 404);
    let cache = MockCache::new(create("/"), vec![response]);
    assert_eq!(
        "",
        esi.handle(&cache, b"/", b"/alt", true)
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn testHandleWhenResponseIsNot200AndAltIsPresent() {
    let esi = Esi::new();
    let response1 = status_response("foo", 404);
    let response2 = new_response("bar", 200, &[]);
    let cache = MockCache::new(create("/"), vec![response1, response2]);
    assert_eq!(
        "bar",
        esi.handle(&cache, b"/", b"/alt", false)
            .unwrap()
            .to_string_lossy()
    );
}

#[test]
fn testHandleWhenResponseIsNotModified() {
    let esi = Esi::new();
    let response = status_response("", 304);
    let cache = MockCache::new(create("/"), vec![response]);
    assert_eq!(
        "",
        esi.handle(&cache, b"/", b"/alt", true)
            .unwrap()
            .to_string_lossy()
    );
}
