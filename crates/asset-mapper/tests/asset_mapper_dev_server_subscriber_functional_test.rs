//! Port of AssetMapperDevServerSubscriberFunctionalTest.php, on the test
//! kernel of `kernel.rs`.
//!
//! Upstream: symfony/asset-mapper Tests/AssetMapperDevServerSubscriberFunctionalTest.php

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use symfony_event_dispatcher::EventDispatcherInterface as _;
use symfony_http_foundation::request_stack::{RequestHandle, RequestStack};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::profiler::file_profiler_storage::FileProfilerStorage;
use symfony_http_kernel::profiler::{ProfileRef, Profiler};
use symfony_http_kernel::profiler_listener::{ProfilerListener, ProfilerListenerTarget};

use crate::common::ScratchDir;
use crate::kernel::{AssetMapperTestAppKernel, Client, lock};

fn header(client: &Client, name: &str) -> Option<String> {
    client
        .get_response()
        .with(|response| response.headers().get(name, None))
        .map(|value| value.to_string_lossy().into_owned())
}

fn status(client: &Client) -> i64 {
    client
        .get_response()
        .with(symfony_http_foundation::response::Response::get_status_code)
}

fn is_binary_file_response(client: &Client) -> bool {
    client
        .get_response()
        .with(|response| response.binary_file().is_some())
}

#[test]
fn testGettingAssetWorks() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/file1-s0Rct6h.css");
    assert_eq!(200, status(&client));
    assert!(is_binary_file_response(&client));
    assert_eq!(
        "/* file1.css */\nbody {}\n",
        String::from_utf8_lossy(&client.internal_content())
    );
    assert_eq!(
        Some("\"b3445cb7a86a0795a7af7f2004498aef\""),
        header(&client, "ETag").as_deref()
    );
    assert_eq!(
        Some("immutable, max-age=604800, public"),
        header(&client, "Cache-Control").as_deref()
    );
    assert!(header(&client, "X-Assets-Dev").is_some());
}

#[test]
fn testGettingAssetWithNonAsciiFilenameWorks() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/voilà-Y0RCLaa.css");
    assert_eq!(200, status(&client));
    assert_eq!(
        "/* voilà.css */\nbody {}\n",
        String::from_utf8_lossy(&client.internal_content())
    );
}

#[test]
fn test404OnUnknownAsset() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/unknown.css");
    assert_eq!(404, status(&client));
    assert!(header(&client, "X-Assets-Dev").is_none());
}

#[test]
fn test404OnInvalidDigest() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/file1-fakedigest.css");
    assert_eq!(404, status(&client));
}

#[test]
fn testPreDigestedAssetIsReturned() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/already-abcdefVWXYZ0123456789.digested.css");
    assert_eq!(200, status(&client));
    assert!(is_binary_file_response(&client));
    assert_eq!(
        "/* already-abcdefVWXYZ0123456789.digested.css */\nbody {}\n",
        String::from_utf8_lossy(&client.internal_content())
    );
}

/// The lazy profiler that `profiler_listener` has in the `profiler`
/// environment: `instances` counts the profilers it makes, each with its
/// `InstantiationCountingDataCollector`.
struct LazyProfiler {
    storage: Arc<FileProfilerStorage>,
    profiler: OnceLock<Mutex<Profiler>>,
    instances: Arc<AtomicI64>,
}

impl LazyProfiler {
    fn profiler(&self) -> &Mutex<Profiler> {
        self.profiler.get_or_init(|| {
            self.instances.fetch_add(1, Ordering::SeqCst);
            Mutex::new(Profiler::new(Arc::clone(&self.storage) as _, None, true))
        })
    }
}

impl ProfilerListenerTarget for LazyProfiler {
    fn enable(&self) {
        self.profiler().enable();
    }

    fn disable(&self) {
        self.profiler().disable();
    }

    fn collect(
        &self,
        request: &RequestHandle,
        response: &ResponseHandle,
        exception: Option<&Throwable>,
    ) -> Result<Option<ProfileRef>, Throwable> {
        self.profiler().collect(request, response, exception)
    }

    fn save_profile(&self, profile: &ProfileRef) -> Result<bool, Throwable> {
        self.profiler().save_profile(profile)
    }
}

#[test]
fn testGettingAssetDoesNotBuildTheProfiler() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let instances = Arc::new(AtomicI64::new(0));
    let directory = ScratchDir::new("profiler");
    let dsn = format!("file:{}", String::from_utf8_lossy(&directory.path("")));
    let listener = ProfilerListener::new(
        Arc::new(LazyProfiler {
            storage: Arc::new(FileProfilerStorage::new(&dsn).unwrap()),
            profiler: OnceLock::new(),
            instances: Arc::clone(&instances),
        }),
        RequestStack::default(),
        None,
        false,
        false,
        None,
    );
    kernel
        .event_dispatcher
        .add_subscriber(Arc::new(listener))
        .expect("the listener");
    let mut client = kernel.client();

    client.request("GET", "/assets/file1-s0Rct6h.css");
    assert_eq!(200, status(&client));
    assert!(header(&client, "X-Debug-Token").is_none());
    assert_eq!(0, instances.load(Ordering::SeqCst));

    client.request("GET", "/assets/unknown.css");
    assert_eq!(404, status(&client));
    assert!(header(&client, "X-Debug-Token").is_some());
    assert_eq!(1, instances.load(Ordering::SeqCst));
}
