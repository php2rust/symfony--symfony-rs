//! `AssetMapperDevServerSubscriber` against PHP's
//! (`tests/data/dev_server.json`, recorded by
//! `oracle/recorders/asset_mapper_dev_server.php`): the response or
//! exception of `onKernelRequest()` for request paths, with and without a
//! cache pool, and `onKernelResponse()`'s propagation. The upstream tests
//! of this class are functional (a kernel and its browser).
//!
//! Upstream: none

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{Handle, Key};
use php2rs_rustfony_asset_mapper::asset_mapper_dev_server_subscriber::AssetMapperDevServerSubscriber;
use php2rs_rustfony_asset_mapper::{AssetMapperInterface, Assets, MappedAsset, MappedAssetArgs};
use psr_cache::{CacheItemInterface as _, CacheItemPoolInterface as _};
use serde_json::{Map, Value as Json, json};
use symfony_cache::ArrayAdapter;
use symfony_event_dispatcher::Subscription;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::{RequestEvent, ResponseEvent};
use symfony_http_kernel::exception::{Throwable, class_of, message_of};
use symfony_http_kernel::http_kernel::{HttpKernelInterface, KernelRef};

use crate::common::{TestResult, s, tests_dir};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/dev_server.json")).unwrap_or_default()
});

/// Where the recorder saw `tests/` (`/work` is the repository).
const RECORDED_TESTS_DIR: &str = "/work/crates/asset-mapper/tests";

/// A kernel stub.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Ok(Handle::new(Response::default()))
    }
}

/// The recorder's `ListMapper`: these assets, `allAssets()` counted.
#[derive(Default)]
struct ListMapper {
    assets: Vec<Arc<MappedAsset>>,
    all_assets_calls: AtomicUsize,
}

impl AssetMapperInterface for ListMapper {
    fn get_asset(
        &self,
        logical_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(self
            .assets
            .iter()
            .find(|asset| asset.logical_path == logical_path)
            .cloned())
    }

    fn all_assets(&self) -> Assets<'_> {
        self.all_assets_calls.fetch_add(1, Ordering::SeqCst);
        Box::new(self.assets.iter().cloned().map(Ok))
    }

    fn get_asset_from_source_path(
        &self,
        _: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Arc<MappedAsset>>> {
        Ok(None)
    }

    fn get_public_path(
        &self,
        logical_path: &[u8],
    ) -> php2rs_rustfony_asset_mapper::Result<Option<Vec<u8>>> {
        Ok(self
            .get_asset(logical_path)?
            .and_then(|asset| asset.public_path().ok().map(<[u8]>::to_vec)))
    }
}

/// `new MappedAsset($logicalPath, $sourcePath, $publicPathWithoutDigest,
/// $publicPath, $content, $digest)`.
fn asset(
    logical_path: &str,
    source: &str,
    without_digest: &str,
    public_path: &str,
    content: Option<&str>,
    digest: &str,
) -> Arc<MappedAsset> {
    let mut source_path = tests_dir();
    source_path.extend_from_slice(b"/Fixtures/dir1/");
    source_path.extend_from_slice(source.as_bytes());
    Arc::new(MappedAsset::with(
        logical_path.as_bytes(),
        MappedAssetArgs {
            source_path: Some(source_path),
            public_path_without_digest: Some(without_digest.as_bytes().to_vec()),
            public_path: Some(public_path.as_bytes().to_vec()),
            content: content.map(|text| text.as_bytes().to_vec()),
            digest: Some(digest.as_bytes().to_vec()),
            ..MappedAssetArgs::default()
        },
    ))
}

fn mapper() -> ListMapper {
    ListMapper {
        assets: vec![
            asset(
                "file1.css",
                "file1.css",
                "/assets/file1.css",
                "/assets/file1-b3445cb7.css",
                Some("body { color: red; }\n"),
                "b3445cb7",
            ),
            asset(
                "subdir/file5.js",
                "file2.js",
                "/assets/subdir/file5.js",
                "/assets/subdir/file5-f4fdc37375.js",
                None,
                "f4fdc37375",
            ),
            asset(
                "missing.js",
                "missing.js",
                "/assets/missing.js",
                "/assets/missing-0.js",
                None,
                "0",
            ),
            asset(
                "voilà.css",
                "file1.css",
                "/assets/voilà.css",
                "/assets/voilà-6344422da6.css",
                Some("voilà"),
                "6344422da6",
            ),
            asset(
                "images/logo.unknownext",
                "file1.css",
                "/assets/images/logo.unknownext",
                "/assets/images/logo-abc.unknownext",
                Some("x"),
                "abc",
            ),
            asset(
                "custom.css",
                "file1.css",
                "/my-assets/custom.css",
                "/my-assets/custom-123.css",
                Some("custom"),
                "123",
            ),
            asset(
                "data.foo",
                "file1.css",
                "/my-assets/data.foo",
                "/my-assets/data-456.foo",
                Some("foo"),
                "456",
            ),
        ],
        all_assets_calls: AtomicUsize::new(0),
    }
}

/// `response_data($response)`.
fn response_data(response: &Response) -> Json {
    let mut headers = Map::new();
    for (name, values) in response.headers().all().iter() {
        let name = match name {
            Key::Str(name) => name.to_string_lossy().into_owned(),
            Key::Int(n) => n.to_string(),
        };
        if name == "date" {
            continue;
        }
        let values: Vec<Json> = values
            .iter()
            .map(|value| {
                value
                    .as_ref()
                    .map_or(Json::Null, |v| Json::from(v.to_string_lossy()))
            })
            .collect();
        headers.insert(name, Json::from(values));
    }
    let binary = response.binary_file();
    json!({
        "class": if binary.is_some() {
            "Symfony\\Component\\HttpFoundation\\BinaryFileResponse"
        } else {
            "Symfony\\Component\\HttpFoundation\\Response"
        },
        "status": response.get_status_code(),
        "headers": headers,
        "content": if binary.is_some() {
            Json::Null
        } else {
            response
                .get_content()
                .map_or(Json::Bool(false), |content| Json::from(content.to_string_lossy()))
        },
        "file": binary.map(|file| s(php2rs_compatibility_tools::value::path::basename(file.get_file().get_pathname()))),
    })
}

/// `request($subscriber, $kernel, $uri, $type)`.
fn request(subscriber: &AssetMapperDevServerSubscriber, uri: &str, sub: bool) -> Json {
    let kernel: KernelRef = Arc::new(StubKernel);
    let request_type = if sub {
        <dyn HttpKernelInterface>::SUB_REQUEST
    } else {
        <dyn HttpKernelInterface>::MAIN_REQUEST
    };
    let request = Handle::new(Request::create(uri).unwrap_or_else(|e| panic!("{uri}: {e}")));
    let mut event = RequestEvent::new(kernel, request, Some(request_type));
    if let Err(e) = subscriber.on_kernel_request(&mut event) {
        let status = e
            .downcast_ref::<symfony_http_kernel::exception::HttpException>()
            .map_or(Json::Null, |e| Json::from(e.get_status_code()));
        return json!({"exception": {
            "class": class_of(&*e),
            "message": message_of(&*e).to_string_lossy(),
            "status": status,
        }});
    }
    json!({
        "response": event
            .get_response()
            .map_or(Json::Null, |response| response.with(response_data)),
        "stopped": event.is_propagation_stopped(),
    })
}

/// The recorded case, with the recorder's paths made this checkout's.
fn expected(case: &Json) -> Json {
    let text = case
        .to_string()
        .replace(RECORDED_TESTS_DIR, &s(&tests_dir()));
    serde_json::from_str(&text).unwrap_or_default()
}

#[test]
fn requests() {
    let subscriber = AssetMapperDevServerSubscriber::new(Arc::new(mapper()), None, &[], None);
    let custom = AssetMapperDevServerSubscriber::new(
        Arc::new(mapper()),
        Some(b"/my-assets"),
        &[
            (b"css".to_vec(), b"text/x-css".to_vec()),
            (b"foo".to_vec(), b"application/x-foo".to_vec()),
        ],
        None,
    );
    let cases = DATA["requests"].as_array().cloned().unwrap_or_default();
    assert_eq!(15, cases.len());
    for case in cases {
        let uri = case["uri"].as_str().unwrap_or_default();
        let subscriber = if case["prefix"].is_null() {
            &subscriber
        } else {
            &custom
        };
        let mut got = request(subscriber, uri, case["sub"] == json!(true));
        let mut want = expected(&case);
        for key in ["prefix", "uri", "sub"] {
            want.as_object_mut().map(|o| o.remove(key));
        }
        if let (Some(got), Some(want)) = (got.as_object_mut(), want.as_object()) {
            assert_eq!(want, got, "{uri}");
        }
    }
}

#[test]
fn cache() -> TestResult {
    let mapper = Arc::new(mapper());
    let cache = Arc::new(ArrayAdapter::new());
    let cached = AssetMapperDevServerSubscriber::new(
        mapper.clone(),
        Some(b"/assets/"),
        &[],
        Some(cache.clone()),
    );
    let recorded = &DATA["cache"];

    let first = request(&cached, "/assets/file1-b3445cb7.css", false);
    let after_first = mapper.all_assets_calls.load(Ordering::SeqCst);
    let second = request(&cached, "/assets/file1-b3445cb7.css", false);
    let key = recorded["key"].as_str().unwrap_or_default();
    let item = cache.get_item(key.as_bytes())?;

    assert_eq!(
        key,
        s(&symfony_config::resource::xxh128(
            b"/assets/file1-b3445cb7.css"
        ))
    );
    assert_eq!(
        recorded["value"].as_str(),
        item.get()
            .to_php_string()
            .map(|v| v.to_string_lossy().into_owned())
            .as_deref()
    );
    assert_eq!(recorded["first"], first);
    assert_eq!(recorded["second"], second);
    assert_eq!(
        recorded["all_assets_calls"],
        json!([after_first, mapper.all_assets_calls.load(Ordering::SeqCst)])
    );
    Ok(())
}

#[test]
fn response_propagation() -> TestResult {
    for (name, header) in [
        ("with header", Some("1")),
        ("without header", None),
        ("header 0", Some("0")),
    ] {
        let headers = ResponseHeaderBag::new(header.map(|value| ("X-Assets-Dev", value)))?;
        let response = Handle::new(Response::new(Some(""), 200, headers)?);
        let mut event = ResponseEvent::new(
            Arc::new(StubKernel),
            Handle::new(Request::create("/")?),
            <dyn HttpKernelInterface>::MAIN_REQUEST,
            response,
            None,
        );
        AssetMapperDevServerSubscriber::on_kernel_response(&mut event);
        assert_eq!(
            DATA["response"][name].as_bool(),
            Some(event.is_propagation_stopped()),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn subscribed_events() {
    let events: Map<String, Json> = AssetMapperDevServerSubscriber::get_subscribed_events()
        .into_iter()
        .map(|(name, subscription)| {
            let methods = match subscription {
                Subscription::Methods(methods) => json!(
                    methods
                        .iter()
                        .map(|(m, p)| json!([m, p]))
                        .collect::<Vec<_>>()
                ),
                Subscription::Keyed(method) => json!({
                    "method": method.method,
                    "priority": method.priority,
                    "before": method.before[0],
                }),
                _ => panic!("{name}: another form"),
            };
            (name.to_owned(), methods)
        })
        .collect();
    assert_eq!(DATA["subscribed_events"], Json::Object(events));
}
