//! Port of Symfony\Component\HttpKernel\Tests\HttpCache\EsiTest.php.
//! `assertSame($response, $esi->process(...))` is handle identity.
//!
//! Upstream: symfony/http-kernel Tests/HttpCache/EsiTest.php

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::exception::{Throwable, instance_of, message_of};
use php2rs_rustfony_http_kernel::http_cache::{Esi, SurrogateCache, SurrogateInterface};
use symfony_http_foundation::request_stack::RequestHandle;

use crate::http_cache::{
    MockCache, body_read_with_input, content, create, create_with, explode_boundary, header,
    new_response, one, status_response,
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
fn testProcessLeavesTagsWithoutSrcAsIs() {
    let esi = Esi::new();

    let request = create("/");
    let response = new_response(
        r#"foo <esi:include /> <script>var bio = "<esi:include src=\"\/x\" \/>";</script> <esi:include src="/a" />"#,
        200,
        &[],
    );
    assert!(esi.process(&request, &response).unwrap().same(&response));

    assert_eq!(
        vec![
            "",
            r#"foo <esi:include /> <script>var bio = "<esi:include src=\"\/x\" \/>";</script> "#,
            "/a\n\n\n",
            ""
        ],
        explode_boundary(&response)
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

/// `$esi->process()` of a text with a content type.
fn processed(text: &str, content_type: Option<&str>) -> Vec<String> {
    let headers = content_type.map(|t| ("Content-Type", one(t)));
    let response = new_response(text, 200, headers.as_slice());
    assert!(
        Esi::new()
            .process(&create("/"), &response)
            .unwrap()
            .same(&response)
    );
    explode_boundary(&response)
}

#[test]
fn testProcessIgnoresTagsInCdataSections() {
    let cdata = "<![CDATA[<esi:include src=\"/a\" />]]<esi:remove>x</esi:remove>><esi:comment text=\"b\" /></esi:remove>]]>";
    assert_eq!(
        vec![
            String::new(),
            format!("<r>{cdata}"),
            format!("...\n\n\n{cdata}</r>"),
            String::new(),
        ],
        processed(
            &format!("<r>{cdata}<esi:include src=\"...\" />{cdata}</r>"),
            Some("text/xml")
        )
    );

    assert_eq!(
        vec!["", "foo <![CDATA[ <esi:include src=\"...\" />", ""],
        processed(
            &format!("foo <esi:remove>{cdata}</esi:remove><![CDATA[ <esi:include src=\"...\" />"),
            Some("application/xhtml+xml")
        )
    );

    assert_eq!(
        vec![
            "",
            "<![CDATA[<esi:include src=\"/a\" />]]>",
            "...\n\n\n",
            ""
        ],
        processed(
            "<![CDATA[<esi:include src=\"/a\" />]]><esi:include src=\"...\" />",
            Some("text/html")
        )
    );
}

#[test]
fn testProcessIgnoresTagsInComments() {
    assert_eq!(
        vec![
            "",
            "<p><!-- <esi:include src=\"/a\" /> -->",
            "...\n\n\n<!--esi ",
            "/b\n\n\n --></p>",
            ""
        ],
        processed(
            "<p><!-- <esi:include src=\"/a\" /> --><esi:include src=\"...\" /><!--esi <esi:include src=\"/b\" /> --></p>",
            None
        )
    );
    assert_eq!(
        vec![
            "",
            "<!-- <![CDATA[ -->",
            "...\n\n\n]]><![CDATA[ <!-- ]]>",
            "...\n\n\n -->",
            ""
        ],
        processed(
            "<!-- <![CDATA[ --><esi:include src=\"...\" />]]><![CDATA[ <!-- ]]><esi:include src=\"...\" /> -->",
            None
        )
    );
    assert_eq!(
        vec!["", "foo <!-- <?php echo \"<esi:remove>\"; ?> --> baz", ""],
        processed(
            "foo <esi:remove><!-- </esi:remove> --> bar</esi:remove><!-- <?php echo \"<esi:remove>\"; ?> --> baz",
            None
        )
    );
    assert_eq!(
        vec!["", "", "...\n\n\n<!-- <esi:include src=\"/a\" />", ""],
        processed(
            "<esi:include src=\"...\" /><!-- <esi:include src=\"/a\" />",
            None
        )
    );
}

/// A cache that keeps the sub-request it handles.
struct ContentCache {
    request: RequestHandle,
    sub_request: Mutex<Option<RequestHandle>>,
}

impl SurrogateCache for ContentCache {
    fn get_request(&self) -> RequestHandle {
        self.request.clone()
    }

    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        *self.sub_request.lock().unwrap() = Some(request.clone());
        Ok(new_response("foo", 200, &[]))
    }
}

#[test]
fn testHandleDoesNotLetTheSubRequestReadTheBodyOfTheMainRequest() {
    let cache = ContentCache {
        request: create_with(
            "/",
            "POST",
            &[("CONTENT_TYPE", "application/json")],
            Some("{\"foo\":\"bar\"}"),
        ),
        sub_request: Mutex::new(None),
    };

    assert_eq!(
        "foo",
        Esi::new()
            .handle(&cache, b"/", b"", false)
            .unwrap()
            .to_string_lossy()
    );

    // a null content would be read from php://input, which holds the body of the main request
    let sub_request = cache.sub_request.lock().unwrap().take().unwrap();
    assert_eq!("", body_read_with_input(&sub_request, "{\"foo\":\"bar\"}"));
}

/// A cache whose responses at `/$level` include `/$level + 1`, up to 17.
struct DeepCache {
    request: RequestHandle,
    esi: Esi,
    ignore_errors: AtomicBool,
}

impl SurrogateCache for DeepCache {
    fn get_request(&self) -> RequestHandle {
        self.request.clone()
    }

    fn handle(
        &self,
        request: &RequestHandle,
        _: i64,
        _: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let path = request.with_mut(|r| r.get_path_info().unwrap());
        let level: i64 = path.to_string_lossy()[1..].parse().unwrap();
        let mut content = level.to_string();
        if level < 17 {
            let next = format!("/{}", level + 1);
            let ignore_errors = self.ignore_errors.load(Ordering::SeqCst);
            let included = self.esi.handle(self, next.as_bytes(), b"", ignore_errors)?;
            content.push_str(&included.to_string_lossy());
        }
        Ok(new_response(&content, 200, &[]))
    }
}

#[test]
fn testHandleStopsAtMaxDepth() {
    let cache = DeepCache {
        request: create("/"),
        esi: Esi::new(),
        ignore_errors: AtomicBool::new(true),
    };
    let expected: String = (1..=15)
        .map(|i: i32| i.to_string())
        .collect::<Vec<_>>()
        .concat();

    assert_eq!(
        expected,
        cache
            .esi
            .handle(&cache, b"/1", b"", true)
            .unwrap()
            .to_string_lossy()
    );

    cache.ignore_errors.store(false, Ordering::SeqCst);
    let e = cache.esi.handle(&cache, b"/1", b"", false).unwrap_err();
    assert_eq!(
        message_of(&*e),
        "Error when rendering \"http://localhost/16\" (Maximum include depth of 15 reached)."
    );

    cache.ignore_errors.store(true, Ordering::SeqCst);
    assert_eq!(
        expected,
        cache
            .esi
            .handle(&cache, b"/1", b"", true)
            .unwrap()
            .to_string_lossy()
    );
}
