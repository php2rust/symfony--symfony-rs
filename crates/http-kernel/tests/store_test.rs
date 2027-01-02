//! Port of Symfony\Component\HttpKernel\Tests\HttpCache\StoreTest.php.
//!
//! Adapted where PHP has something Rust has not:
//! - `getStoreMetadata()` and `getStorePath()` reach the private
//!   `getMetadata()`, `getCacheKey()` and `getPath()` by reflection; the
//!   port makes them public;
//! - each test has a cache directory of its own (see
//!   `common/http_cache.rs`).
//!
//! Upstream: symfony/http-kernel Tests/HttpCache/StoreTest.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_compatibility_tools::value::{Handle, Key, PhpArray, PhpString, Value};
use php2rs_rustfony_http_kernel::controller::ResponseHandle;
use php2rs_rustfony_http_kernel::http_cache::{Lock, Store, StoreInterface};
use rstest::{fixture, rstest};
use sha2::{Digest, Sha256};
use symfony_http_foundation::binary_file_response::{self, FileArgument};
use symfony_http_foundation::cookie::Cookie;
use symfony_http_foundation::header_bag::{Cookies, ResponseHeaderBag};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};

use crate::http_cache::{CacheDir, content, create, create_with, header, many, new_response, one};

struct Test {
    request: RequestHandle,
    response: ResponseHandle,
    store: Store,
    dir: CacheDir,
}

#[fixture]
fn t() -> Test {
    let dir = CacheDir::new();
    Test {
        request: create("/"),
        response: new_response("hello world", 200, &[]),
        store: Store::new(dir.path(), None).unwrap(),
        dir,
    }
}

/// The key of `getStoreMetadata()`: a key or a request.
#[derive(Clone, Copy)]
enum K<'a> {
    Key(&'a PhpString),
    Request(&'a RequestHandle),
}

impl Test {
    fn store_simple_entry(&mut self, path: Option<&str>, headers: &[(&str, &str)]) -> PhpString {
        let path = path.unwrap_or("/test");

        self.request = create_with(path, "get", headers, None);
        self.response = new_response("test", 200, &[("Cache-Control", one("max-age=420"))]);

        self.store.write(&self.request, &self.response).unwrap()
    }

    fn get_store_metadata(&self, key: K<'_>) -> PhpArray {
        let key = match key {
            K::Key(key) => key.clone(),
            K::Request(request) => self.store.get_cache_key(request).unwrap(),
        };
        self.store.get_metadata(key.as_bytes())
    }

    fn get_store_path(&self, key: &str) -> String {
        self.store
            .get_path(key.as_bytes())
            .to_string_lossy()
            .into_owned()
    }
}

/// `$array[$i]...` along a path of keys.
fn at(array: &PhpArray, path: &[Key]) -> Value {
    let mut value = Value::Array(array.clone());
    for key in path {
        value = match value {
            Value::Array(a) => a.get(key).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
    }
    value
}

fn digest_of(metadata: &PhpArray) -> String {
    at(
        metadata,
        &[
            Key::from(0),
            Key::from(1),
            Key::from("x-content-digest"),
            Key::from(0),
        ],
    )
    .to_php_string()
    .unwrap_or_default()
    .to_string_lossy()
    .into_owned()
}

/// `'en'.hash('sha256', $data)`.
fn entity(data: &str) -> String {
    Sha256::digest(data)
        .iter()
        .fold("en".to_owned(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

fn path_exists(path: &str) -> bool {
    std::path::Path::new(path).is_file()
}

#[rstest]
fn testReadsAnEmptyArrayWithReadWhenNothingCachedAtKey(t: Test) {
    let request = create("/nothing");
    assert!(t.get_store_metadata(K::Request(&request)).is_empty());
}

#[rstest]
fn testUnlockFileThatDoesExist(mut t: Test) {
    t.store_simple_entry(None, &[]);
    t.store.lock(&t.request).unwrap();

    assert!(t.store.unlock(&t.request).unwrap());
}

#[rstest]
fn testUnlockFileThatDoesNotExist(t: Test) {
    assert!(!t.store.unlock(&t.request).unwrap());
}

#[rstest]
fn testRemovesEntriesForKeyWithPurge(t: Test) {
    let request = create("/foo");
    t.store
        .write(&request, &new_response("foo", 200, &[]))
        .unwrap();

    let metadata = t.get_store_metadata(K::Request(&request));
    assert!(!metadata.is_empty());

    assert!(t.store.purge(b"/foo").unwrap());
    assert!(t.get_store_metadata(K::Request(&request)).is_empty());

    // cached content should be kept after purging
    let path = t.get_store_path(&digest_of(&metadata));
    assert!(path_exists(&path));

    assert!(!t.store.purge(b"/bar").unwrap());
}

fn is_empty_dir(dir: &CacheDir) -> bool {
    std::fs::read_dir(&dir.0).unwrap().next().is_none()
}

/// `assertStringEqualsFile($this->store->lookup($this->request)->headers->
/// get('X-Body-File'), 'test')`.
fn assert_simple_entry_is_stored(t: &Test) {
    let response = t.store.lookup(&t.request).unwrap().unwrap();
    let file = header(&response, "X-Body-File").unwrap();
    assert_eq!("test", std::fs::read_to_string(file).unwrap());
}

#[rstest]
fn testClearRemovesAllEntries(t: Test) {
    let request1 = create("/foo");
    let request2 = create("https://example.com/bar");
    t.store
        .write(&request1, &new_response("foo", 200, &[]))
        .unwrap();
    t.store
        .write(&request2, &new_response("bar", 200, &[]))
        .unwrap();

    t.store.clear().unwrap();

    assert!(t.store.lookup(&request1).unwrap().is_none());
    assert!(t.store.lookup(&request2).unwrap().is_none());
    assert!(is_empty_dir(&t.dir));
}

#[rstest]
fn testStoreIsUsableAfterClear(mut t: Test) {
    t.store_simple_entry(None, &[]);

    t.store.clear().unwrap();

    assert!(t.store.lookup(&t.request).unwrap().is_none());

    t.store_simple_entry(None, &[]);

    assert_simple_entry_is_stored(&t);
}

#[rstest]
fn testClearReleasesLocks(mut t: Test) {
    t.store_simple_entry(None, &[]);
    assert!(matches!(t.store.lock(&t.request).unwrap(), Lock::Acquired));

    t.store.clear().unwrap();

    assert!(!t.store.is_locked(&t.request).unwrap());
    assert!(!t.store.unlock(&t.request).unwrap());
    let other = Store::new(t.dir.path(), None).unwrap();
    assert!(matches!(other.lock(&t.request).unwrap(), Lock::Acquired));
}

#[rstest]
fn testClearWhenTheRootDirectoryIsMissing(mut t: Test) {
    std::fs::remove_dir_all(&t.dir.0).unwrap();

    t.store.clear().unwrap();

    t.store_simple_entry(None, &[]);

    assert_simple_entry_is_stored(&t);
}

#[rstest]
fn testStoresACacheEntry(mut t: Test) {
    let cache_key = t.store_simple_entry(None, &[]);

    assert!(!t.get_store_metadata(K::Key(&cache_key)).is_empty());
}

#[rstest]
fn testSetsTheXContentDigestResponseHeaderBeforeStoring(mut t: Test) {
    let cache_key = t.store_simple_entry(None, &[]);
    let entries = t.get_store_metadata(K::Key(&cache_key));

    assert_eq!(
        "en9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
        digest_of(&entries)
    );
}

#[rstest]
fn testDoesNotTrustXContentDigestFromUpstream(t: Test) {
    let response = new_response(
        "test",
        200,
        &[("X-Content-Digest", one("untrusted-from-elsewhere"))],
    );

    let cache_key = t.store.write(&t.request, &response).unwrap();
    let entries = t.get_store_metadata(K::Key(&cache_key));

    assert_eq!(
        "en9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
        digest_of(&entries)
    );
    assert_eq!(
        Some("en9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08".to_string()),
        header(&response, "X-Content-Digest")
    );
}

#[rstest]
fn testWritesResponseEvenIfXContentDigestIsPresent(t: Test) {
    // Prime the store
    t.store
        .write(
            &t.request,
            &new_response(
                "test",
                200,
                &[("X-Content-Digest", one("untrusted-from-elsewhere"))],
            ),
        )
        .unwrap();

    let response = t.store.lookup(&t.request).unwrap();
    assert!(response.is_some());
}

#[rstest]
fn testWritingARestoredResponseDoesNotCorruptCache(t: Test) {
    // This covers the regression reported in https://github.com/symfony/symfony/issues/37174.
    t.store.write(&t.request, &t.response).unwrap();
    let digest = header(&t.response, "X-Content-Digest").unwrap();
    let path = t.get_store_path(&digest);

    let response = t.store.lookup(&t.request).unwrap().unwrap();
    t.store.write(&t.request, &response).unwrap();
    assert_eq!(Some(digest.clone()), header(&response, "X-Content-Digest")); // Checkpoint 1
    assert_eq!(Some(path.clone()), header(&response, "X-Body-File")); // Checkpoint 2

    let response = t.store.lookup(&t.request).unwrap().unwrap();
    assert_eq!(Some(digest), header(&response, "X-Content-Digest"));
    assert_eq!(Some(path), header(&response, "X-Body-File"));
}

#[rstest]
fn testFindsAStoredEntryWithLookup(mut t: Test) {
    t.store_simple_entry(None, &[]);
    let response = t.store.lookup(&t.request).unwrap();

    // assertInstanceOf(Response::class): the type says it.
    assert!(response.is_some());
}

#[rstest]
fn testDoesNotFindAnEntryWithLookupWhenNoneExists(t: Test) {
    let request = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Foo"), ("HTTP_BAR", "Bar")],
        None,
    );

    assert!(t.store.lookup(&request).unwrap().is_none());
}

#[rstest]
fn testCanonizesUrlsForCacheKeys(mut t: Test) {
    let path = "/test?x=y&p=q";
    t.store_simple_entry(Some(path), &[]);
    let hits_req = create(path);
    let miss_req = create("/test?p=x");

    assert!(t.store.lookup(&hits_req).unwrap().is_some());
    assert!(t.store.lookup(&miss_req).unwrap().is_none());
}

#[rstest]
fn testDoesNotFindAnEntryWithLookupWhenTheBodyDoesNotExist(mut t: Test) {
    t.store_simple_entry(None, &[]);
    assert!(header(&t.response, "X-Content-Digest").is_some());
    let path = t.get_store_path(&header(&t.response, "X-Content-Digest").unwrap());
    let _ = std::fs::remove_file(&path);
    assert!(t.store.lookup(&t.request).unwrap().is_none());
}

#[rstest]
fn testRestoresResponseHeadersProperlyWithLookup(mut t: Test) {
    t.store_simple_entry(None, &[]);
    let response = t.store.lookup(&t.request).unwrap().unwrap();

    // assertEquals() of two arrays: keys in any order, loose values.
    let mut expected: Vec<(String, Vec<String>)> = vec![
        ("content-length".into(), vec!["4".into()]),
        (
            "x-body-file".into(),
            vec![t.get_store_path(&header(&response, "X-Content-Digest").unwrap())],
        ),
    ];
    for (k, v) in t.response.with(|r| r.headers().all()).iter() {
        let name = k
            .to_value()
            .to_php_string()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let values = v
            .iter()
            .map(|v| v.as_ref().unwrap().to_string_lossy().into_owned())
            .collect();
        match expected.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = values,
            None => expected.push((name, values)),
        }
    }
    let mut actual: Vec<(String, Vec<String>)> = response
        .with(|r| r.headers().all())
        .iter()
        .map(|(k, v)| {
            (
                k.to_value()
                    .to_php_string()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                v.iter()
                    .map(|v| v.as_ref().unwrap().to_string_lossy().into_owned())
                    .collect(),
            )
        })
        .collect();
    expected.sort();
    actual.sort();
    assert_eq!(actual, expected);
}

#[rstest]
fn testRestoresResponseContentFromEntityStoreWithLookup(mut t: Test) {
    t.store_simple_entry(None, &[]);
    let response = t.store.lookup(&t.request).unwrap().unwrap();
    assert_eq!(
        Some(t.get_store_path(&entity("test"))),
        header(&response, "X-Body-File")
    );
}

#[rstest]
fn testInvalidatesMetaAndEntityStoreEntriesWithInvalidate(mut t: Test) {
    t.store_simple_entry(None, &[]);
    t.store.invalidate(&t.request).unwrap();
    let response = t.store.lookup(&t.request).unwrap();
    // assertInstanceOf(Response::class)
    let response = response.unwrap();
    assert!(!response.with(Response::is_fresh).unwrap());
}

#[rstest]
fn testSucceedsQuietlyWhenInvalidateCalledWithNoMatchingEntries(t: Test) {
    let req = create("/test");
    t.store.invalidate(&req).unwrap();
    assert!(t.store.lookup(&t.request).unwrap().is_none());
}

#[rstest]
fn testDoesNotReturnEntriesThatVaryWithLookup(t: Test) {
    let req1 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Foo"), ("HTTP_BAR", "Bar")],
        None,
    );
    let req2 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Bling"), ("HTTP_BAR", "Bam")],
        None,
    );
    let res = new_response("test", 200, &[("Vary", one("Foo Bar"))]);
    t.store.write(&req1, &res).unwrap();

    assert!(t.store.lookup(&req2).unwrap().is_none());
}

#[rstest]
fn testDoesNotReturnEntriesThatSlightlyVaryWithLookup(t: Test) {
    let req1 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Foo"), ("HTTP_BAR", "Bar")],
        None,
    );
    let req2 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Foo"), ("HTTP_BAR", "Bam")],
        None,
    );
    let res = new_response("test", 200, &[("Vary", many(&["Foo", "Bar"]))]);
    t.store.write(&req1, &res).unwrap();

    assert!(t.store.lookup(&req2).unwrap().is_none());
}

fn body_file(t: &Test, request: &RequestHandle) -> Option<String> {
    header(&t.store.lookup(request).unwrap().unwrap(), "X-Body-File")
}

#[rstest]
fn testStoresMultipleResponsesForEachVaryCombination(t: Test) {
    let req1 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Foo"), ("HTTP_BAR", "Bar")],
        None,
    );
    let res1 = new_response("test 1", 200, &[("Vary", one("Foo Bar"))]);
    let key = t.store.write(&req1, &res1).unwrap();

    let req2 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Bling"), ("HTTP_BAR", "Bam")],
        None,
    );
    let res2 = new_response("test 2", 200, &[("Vary", one("Foo Bar"))]);
    t.store.write(&req2, &res2).unwrap();

    let req3 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Baz"), ("HTTP_BAR", "Boom")],
        None,
    );
    let res3 = new_response("test 3", 200, &[("Vary", one("Foo Bar"))]);
    t.store.write(&req3, &res3).unwrap();

    assert_eq!(
        Some(t.get_store_path(&entity("test 3"))),
        body_file(&t, &req3)
    );
    assert_eq!(
        Some(t.get_store_path(&entity("test 2"))),
        body_file(&t, &req2)
    );
    assert_eq!(
        Some(t.get_store_path(&entity("test 1"))),
        body_file(&t, &req1)
    );

    assert_eq!(3, t.get_store_metadata(K::Key(&key)).len());
}

#[rstest]
fn testOverwritesNonVaryingResponseWithStore(t: Test) {
    let req1 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Foo"), ("HTTP_BAR", "Bar")],
        None,
    );
    let res1 = new_response("test 1", 200, &[("Vary", one("Foo Bar"))]);
    t.store.write(&req1, &res1).unwrap();
    assert_eq!(
        Some(t.get_store_path(&entity("test 1"))),
        body_file(&t, &req1)
    );

    let req2 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Bling"), ("HTTP_BAR", "Bam")],
        None,
    );
    let res2 = new_response("test 2", 200, &[("Vary", one("Foo Bar"))]);
    t.store.write(&req2, &res2).unwrap();
    assert_eq!(
        Some(t.get_store_path(&entity("test 2"))),
        body_file(&t, &req2)
    );

    let req3 = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Foo"), ("HTTP_BAR", "Bar")],
        None,
    );
    let res3 = new_response("test 3", 200, &[("Vary", one("Foo Bar"))]);
    let key = t.store.write(&req3, &res3).unwrap();
    assert_eq!(
        Some(t.get_store_path(&entity("test 3"))),
        body_file(&t, &req3)
    );

    assert_eq!(2, t.get_store_metadata(K::Key(&key)).len());
}

#[rstest]
fn testLocking(t: Test) {
    let req = create_with(
        "/test",
        "get",
        &[("HTTP_FOO", "Foo"), ("HTTP_BAR", "Bar")],
        None,
    );
    assert_eq!(Lock::Acquired, t.store.lock(&req).unwrap());

    t.store.lock(&req).unwrap();
    assert!(t.store.is_locked(&req).unwrap());

    t.store.unlock(&req).unwrap();
    assert!(!t.store.is_locked(&req).unwrap());
}

#[rstest]
fn testPurgeHttps(t: Test) {
    let request = create("https://example.com/foo");
    t.store
        .write(&request, &new_response("foo", 200, &[]))
        .unwrap();

    assert!(!t.get_store_metadata(K::Request(&request)).is_empty());

    assert!(t.store.purge(b"https://example.com/foo").unwrap());
    assert!(t.get_store_metadata(K::Request(&request)).is_empty());
}

#[rstest]
fn testPurgeHttpAndHttps(t: Test) {
    let request_http = create("https://example.com/foo");
    t.store
        .write(&request_http, &new_response("foo", 200, &[]))
        .unwrap();

    let request_https = create("http://example.com/foo");
    t.store
        .write(&request_https, &new_response("foo", 200, &[]))
        .unwrap();

    assert!(!t.get_store_metadata(K::Request(&request_http)).is_empty());
    assert!(!t.get_store_metadata(K::Request(&request_https)).is_empty());

    assert!(t.store.purge(b"http://example.com/foo").unwrap());
    assert!(t.get_store_metadata(K::Request(&request_http)).is_empty());
    assert!(t.get_store_metadata(K::Request(&request_https)).is_empty());
}

#[rstest]
fn testDoesNotStorePrivateHeaders(t: Test) {
    let request = create("https://example.com/foo");
    let response = new_response("foo", 200, &[]);
    response.with_mut(|r| {
        r.headers_mut()
            .set_cookie(Cookie::from_string(b"foo=bar", false).unwrap());
    });

    t.store.write(&request, &response).unwrap();
    let metadata = t.get_store_metadata(K::Request(&request));
    let Value::Array(entry) = at(&metadata, &[Key::from(0), Key::from(1)]) else {
        panic!("no entry");
    };
    assert!(!entry.contains_key(&Key::from("set-cookie")));
    let cookies = response.with(|r| r.headers().get_cookies("flat").unwrap());
    assert!(matches!(cookies, Cookies::Flat(list) if !list.is_empty()));
}

#[rstest]
fn testDoesNotStoreResponsesWithUnreadableContent(t: Test) {
    let request = create("https://example.com/file");
    // __FILE__: this test file.
    let file = binary_file_response::new(
        FileArgument::Path(
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/store_test.rs")
                .as_bytes()
                .to_vec(),
        ),
        200,
        [("Cache-Control", "max-age=420")],
        true,
        None,
        false,
        false,
    );
    t.store
        .write(&request, &Handle::new(file.unwrap()))
        .unwrap();

    assert!(t.get_store_metadata(K::Request(&request)).is_empty());
    assert!(t.store.lookup(&request).unwrap().is_none());

    let request = create("https://example.com/stream");
    let streamed = streamed_response::new(
        CallbackOrChunks::Callback(Arc::new(|| {
            streamed_response::echo("foo");
            Ok(())
        })),
        200,
        ResponseHeaderBag::new([("Cache-Control", "max-age=420")]).unwrap(),
    )
    .unwrap();
    t.store.write(&request, &Handle::new(streamed)).unwrap();

    assert!(t.get_store_metadata(K::Request(&request)).is_empty());
    assert!(t.store.lookup(&request).unwrap().is_none());
}

fn eval_body(a: char, b: char, closing: bool) -> String {
    let mut body = a.to_string().repeat(24) + &b.to_string() + &a.to_string().repeat(24);
    if closing {
        body.push(b);
    }
    body
}

#[rstest]
fn testDiscardsInvalidBodyEval(t: Test) {
    let request = create("https://example.com/foo");
    let response1 = new_response("foo", 200, &[("X-Body-Eval", one("SSI"))]);

    t.store.write(&request, &response1).unwrap();
    assert!(t.store.lookup(&request).unwrap().is_none());

    let request = create("https://example.com/foo");
    let body = eval_body('a', 'b', true);
    let response2 = new_response(&body, 200, &[("X-Body-Eval", one("SSI"))]);

    t.store.write(&request, &response2).unwrap();
    assert!(t.store.lookup(&request).unwrap().is_none());
}

#[rstest]
fn testLoadsBodyEval(t: Test) {
    let request = create("https://example.com/foo");
    let body = eval_body('a', 'b', false);
    let response = new_response(&body, 200, &[("X-Body-Eval", one("SSI"))]);

    t.store.write(&request, &response).unwrap();
    let response = t.store.lookup(&request).unwrap().unwrap();
    assert_eq!(Some(body), content(&response));
}

fn vary_write(t: &Test, server: &[(&str, &str)], body: &str, vary: &[&str]) -> RequestHandle {
    let req = create_with("/foo", "get", server, None);
    let res = new_response(
        body,
        200,
        &[("vary", many(vary)), ("X-Body-Eval", one("SSI"))],
    );
    t.store.write(&req, &res).unwrap();
    req
}

fn looked_up(t: &Test, request: &RequestHandle) -> Option<String> {
    content(&t.store.lookup(request).unwrap().unwrap())
}

/// Basic case when the second header has a different value.
/// Both responses should be cached.
#[rstest]
fn testWriteWithMultipleVaryAndCachedAllResponse(t: Test) {
    let content1 = eval_body('a', 'b', false);
    let req1 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_BAR", "bar")],
        &content1,
        &["Foo", "Bar"],
    );

    assert_eq!(Some(content1.clone()), looked_up(&t, &req1));

    let content2 = eval_body('b', 'a', false);
    let req2 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_BAR", "foobar")],
        &content2,
        &["Foo", "Bar"],
    );

    assert_eq!(Some(content2), looked_up(&t, &req2));

    assert_eq!(Some(content1), looked_up(&t, &req1));
}

/// Basic case when the second header has the same value on both requests.
/// The last response should be cached.
#[rstest]
fn testWriteWithMultipleVaryAndCachedLastResponse(t: Test) {
    let content1 = eval_body('a', 'b', false);
    let req1 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_BAR", "bar")],
        &content1,
        &["Foo", "Bar"],
    );

    assert_eq!(Some(content1), looked_up(&t, &req1));

    let content2 = eval_body('b', 'a', false);
    let req2 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_BAR", "bar")],
        &content2,
        &["Foo", "Bar"],
    );

    assert_eq!(Some(content2.clone()), looked_up(&t, &req2));

    assert_eq!(Some(content2), looked_up(&t, &req1));
}

/// Case when a vary value has been removed.
/// Both responses should be cached.
#[rstest]
fn testWriteWithChangingVary(t: Test) {
    let content1 = eval_body('a', 'b', false);
    let req1 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_BAR", "bar")],
        &content1,
        &["Foo", "bar", "foobar"],
    );

    let content2 = eval_body('b', 'a', false);
    let req2 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_FOOBAR", "bar")],
        &content2,
        &["Foo", "foobar"],
    );

    assert_eq!(Some(content2), looked_up(&t, &req2));

    assert_eq!(Some(content1), looked_up(&t, &req1));
}

/// Case when a vary value has been removed and headers of the new vary list are the same.
/// The last response should be cached.
#[rstest]
fn testWriteWithRemoveVaryAndAllHeadersOnTheList(t: Test) {
    let content1 = eval_body('a', 'b', false);
    let req1 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_FOOBAR", "bar")],
        &content1,
        &["Foo", "bar", "foobar"],
    );

    let content2 = eval_body('b', 'a', false);
    let req2 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_FOOBAR", "bar")],
        &content2,
        &["Foo", "foobar"],
    );

    assert_eq!(Some(content2.clone()), looked_up(&t, &req2));

    assert_eq!(Some(content2), looked_up(&t, &req1));
}

/// Case when a vary value has been added and headers of the new vary list are the same.
/// The last response should be cached.
#[rstest]
fn testWriteWithAddingVaryAndAllHeadersOnTheList(t: Test) {
    let content1 = eval_body('a', 'b', false);
    let req1 = vary_write(
        &t,
        &[("HTTP_FOO", "foo"), ("HTTP_FOOBAR", "bar")],
        &content1,
        &["Foo", "foobar"],
    );

    let content2 = eval_body('b', 'a', false);
    let req2 = vary_write(
        &t,
        &[
            ("HTTP_FOO", "foo"),
            ("HTTP_BAR", "foobar"),
            ("HTTP_FOOBAR", "bar"),
        ],
        &content2,
        &["Foo", "bar", "foobar"],
    );

    assert_eq!(Some(content2), looked_up(&t, &req2));

    assert_eq!(Some(content1), looked_up(&t, &req1));
}

fn max_age_response(body: &str) -> ResponseHandle {
    new_response(body, 200, &[("Cache-Control", one("max-age=420"))])
}

#[rstest]
fn testDoesNotKeepRequestsInMemory(t: Test) {
    let request = create("/");
    t.store.write(&request, &max_age_response("test")).unwrap();
    assert!(t.store.lookup(&request).unwrap().is_some());

    let reference = request.downgrade();
    drop(request);

    assert!(reference.upgrade().is_none());
}

#[rstest]
fn testQueryMethodCacheKeyIncludesBody(t: Test) {
    let response = max_age_response("test");

    let request1 = create_with("/", "QUERY", &[], Some(r#"{"query": "users"}"#));
    let request2 = create_with("/", "QUERY", &[], Some(r#"{"query": "posts"}"#));
    let request3 = create_with("/", "QUERY", &[], Some(r#"{"query": "users"}"#));

    let key1 = t.store.write(&request1, &response).unwrap();
    let key2 = t.store.write(&request2, &response).unwrap();
    let key3 = t.store.write(&request3, &response).unwrap();

    assert_ne!(key1, key2);
    assert_eq!(key1, key3);

    assert!(!t.get_store_metadata(K::Key(&key1)).is_empty());
    assert!(!t.get_store_metadata(K::Key(&key2)).is_empty());

    assert!(t.store.lookup(&request1).unwrap().is_some());
    assert!(t.store.lookup(&request2).unwrap().is_some());
    assert!(t.store.lookup(&request3).unwrap().is_some());
}

#[rstest]
fn testQueryMethodCacheKeyDiffersFromGet(t: Test) {
    let response = max_age_response("test");

    let get_request = create("/");
    let query_request = create_with("/", "QUERY", &[], Some(r#"{"query": "test"}"#));

    let get_key = t.store.write(&get_request, &response).unwrap();
    let query_key = t.store.write(&query_request, &response).unwrap();

    assert_ne!(get_key, query_key);

    assert!(!t.get_store_metadata(K::Key(&get_key)).is_empty());
    assert!(!t.get_store_metadata(K::Key(&query_key)).is_empty());

    assert!(t.store.lookup(&get_request).unwrap().is_some());
    assert!(t.store.lookup(&query_request).unwrap().is_some());
}

#[rstest]
fn testOtherMethodsCacheKeyIgnoresBody(t: Test) {
    let response1 = max_age_response("test 1");
    let response2 = max_age_response("test 2");

    let get_request1 = create_with("/", "GET", &[], Some(r#"{"data": "test"}"#));
    let get_request2 = create_with("/", "GET", &[], Some(r#"{"data": "different"}"#));

    let key1 = t.store.write(&get_request1, &response1).unwrap();
    let key2 = t.store.write(&get_request2, &response2).unwrap();

    assert_eq!(key1, key2);

    let lookup1 = t.store.lookup(&get_request1).unwrap();
    let lookup2 = t.store.lookup(&get_request2).unwrap();
    assert!(lookup1.is_some());
    assert!(lookup2.is_some());

    assert_eq!(1, t.get_store_metadata(K::Key(&key1)).len());
    assert_eq!(content(&lookup1.unwrap()), content(&lookup2.unwrap()));
}

#[rstest]
fn testQueryMethodCacheKeyAvoidsBoundaryCollisions(t: Test) {
    let response = max_age_response("test");

    let request1 = create_with("/api/query", "QUERY", &[], Some("test"));
    let request2 = create_with("/api/que", "QUERY", &[], Some("rytest"));

    let key1 = t.store.write(&request1, &response).unwrap();
    let key2 = t.store.write(&request2, &response).unwrap();

    assert_ne!(key1, key2);

    assert!(!t.get_store_metadata(K::Key(&key1)).is_empty());
    assert!(!t.get_store_metadata(K::Key(&key2)).is_empty());

    assert!(t.store.lookup(&request1).unwrap().is_some());
    assert!(t.store.lookup(&request2).unwrap().is_some());
}

/// Two bodies with the same `xxh128` hash.
#[rstest]
fn testDoesNotShareTheBodyOfResponsesWithTheSameXxh128Hash(t: Test) {
    let body = |a: u8, b: u8| {
        let mut body = vec![0xb8, 0xfe, 0x6c, 0x39, a, 0, 0, 0];
        body.extend([b'-'; 56]);
        body.extend([0x7c, 0x01, 0x81, 0x2c, b, 0, 0, 0]);
        body.extend([b'-'; 184]);
        body
    };
    let (body1, body2) = (body(1, 2), body(2, 1));
    assert_eq!(
        twox_hash::XxHash3_128::oneshot(&body1),
        twox_hash::XxHash3_128::oneshot(&body2)
    );

    let request1 = create("/first");
    let request2 = create("/second");
    for (request, body) in [(&request1, &body1), (&request2, &body2)] {
        let response = max_age_response("");
        response
            .with_mut(|r| {
                r.set_content(Some(PhpString::from(body.clone())))
                    .map(|_| ())
            })
            .unwrap();
        t.store.write(request, &response).unwrap();
    }

    for (request, body) in [(&request1, &body1), (&request2, &body2)] {
        assert_eq!(
            *body,
            std::fs::read(body_file(&t, request).unwrap()).unwrap()
        );
    }
}

#[rstest]
fn testDoesNotStoreResponsesThatVaryOnEverything(t: Test) {
    let request = create_with("/test", "get", &[("HTTP_FOO", "Foo")], None);

    for vary in [one("*"), one("Foo, *"), many(&["Foo", "*"])] {
        let response = new_response(
            "test",
            200,
            &[("Cache-Control", one("s-maxage=420")), ("Vary", vary)],
        );
        let key = t.store.write(&request, &response).unwrap();

        assert_eq!(PhpArray::new(), t.get_store_metadata(K::Key(&key)));
        assert!(t.store.lookup(&request).unwrap().is_none());
    }
}

#[rstest]
fn testDoesNotReturnEntriesThatVaryOnEverythingWithLookup(mut t: Test) {
    let key = t.store_simple_entry(None, &[]);

    let mut entries = t.get_store_metadata(K::Key(&key));
    let Some(Value::Array(entry)) = entries.get_mut(&Key::from(0)) else {
        panic!("no entry")
    };
    let Some(Value::Array(headers)) = entry.get_mut(&Key::from(1)) else {
        panic!("no response headers")
    };
    headers.insert("vary", Value::Array(PhpArray::list([Value::from("*")])));
    std::fs::write(
        t.store.get_path(key.as_bytes()).to_string_lossy().as_ref(),
        serialize(&Value::Array(entries)).as_bytes(),
    )
    .unwrap();

    assert!(t.store.lookup(&t.request).unwrap().is_none());
}

#[rstest]
fn testWriteKeepsTheLockHeldByAnotherStore(t: Test) {
    let another = || Store::new(t.dir.path(), None).unwrap();
    let holder = another();
    assert_eq!(Lock::Acquired, holder.lock(&t.request).unwrap());

    t.store
        .write(&t.request, &new_response("v1", 200, &[]))
        .unwrap();
    assert!(another().is_locked(&t.request).unwrap());

    holder
        .write(&t.request, &new_response("v2", 200, &[]))
        .unwrap();
    assert_eq!(
        Some(t.get_store_path(&entity("v2"))),
        body_file(&t, &t.request)
    );
}

/// `WakingPayload` is read as `__PHP_Incomplete_Class`: the port has no
/// class that a metadata file could wake.
#[rstest]
fn testMetadataIsReadWithoutInstantiatingObjects(t: Test) {
    let key = t.store.write(&t.request, &t.response).unwrap();
    std::fs::write(
        t.store.get_path(key.as_bytes()).to_string_lossy().as_ref(),
        "a:1:{i:0;a:2:{i:0;a:1:{s:7:\"payload\";O:13:\"WakingPayload\":0:{}}i:1;a:0:{}}}",
    )
    .unwrap();

    let metadata = t.get_store_metadata(K::Key(&key));

    let payload = at(
        &metadata,
        &[Key::from(0), Key::from(0), Key::from("payload")],
    );
    assert_eq!(
        Some("__PHP_Incomplete_Class"),
        payload.as_object().map(|o| o.class())
    );
}

#[rstest]
fn testQueryMethodCacheKeyIncludesContentType(t: Test) {
    let query = |content_type: &str| {
        create_with(
            "/",
            "QUERY",
            &[("CONTENT_TYPE", content_type)],
            Some(r#"{"query": "users"}"#),
        )
    };
    let json_request = query("application/json");
    let form_request = query("application/x-www-form-urlencoded");

    t.store
        .write(&form_request, &max_age_response("test"))
        .unwrap();

    assert!(t.store.lookup(&json_request).unwrap().is_none());
    assert!(t.store.lookup(&form_request).unwrap().is_some());
}
