//! The `HttpCache` of `FrameworkBundle` against PHP's output
//! (`tests/data/http_cache.json`, from
//! `oracle/recorders/framework_bundle_http_cache.php`): the options the
//! base cache gets, the store's directory, the surrogate, and, after one
//! request, the response, its trace header, and the container's `cache`
//! service. Upstream has no test of its own.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpString, php_array};
use php2rs_rustfony_framework_bundle::http_cache::{Cache, HttpCache};
use rstest::rstest;
use serde_json::{Value as Json, json};
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::InvalidBehavior;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_cache::http_cache::TraceLevel;
use symfony_http_kernel::http_cache::ssi::Ssi;
use symfony_http_kernel::http_cache::store::Store;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::{AppKernel, HttpKernelObject, Kernel, KernelSubclass};

static RECORDED: LazyLock<Json> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/http_cache.json")).unwrap());

const RECORDER_HTTP_KERNEL: &str = "RecorderHttpKernel";

/// `class RecorderHttpKernel implements HttpKernelInterface`.
struct RecorderHttpKernel;

impl HttpKernelInterface for RecorderHttpKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        let response = Response::new(
            Some(PhpString::from("hello")),
            200,
            ResponseHeaderBag::empty(),
        )
        .map_err(|e| Arc::new(e) as Throwable)?;
        Ok(Handle::new(response))
    }
}

/// `class RecorderKernel extends Kernel`.
struct RecorderKernel {
    base_dir: String,
    classes: Arc<ClassRegistry>,
}

impl RecorderKernel {
    fn new(base_dir: &str) -> Self {
        let mut classes = ClassRegistry::new();
        classes.add_class(
            ClassMetadata::class(RECORDER_HTTP_KERNEL).with_constructor(|_| {
                Ok(
                    HttpKernelObject::new(RECORDER_HTTP_KERNEL, Arc::new(RecorderHttpKernel))
                        .into_value(),
                )
            }),
        );
        Self {
            base_dir: base_dir.to_owned(),
            classes: Arc::new(classes),
        }
    }
}

impl KernelSubclass for RecorderKernel {
    fn class(&self) -> &'static str {
        "RecorderKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(Vec::new())
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        container
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .register("http_kernel", Some(RECORDER_HTTP_KERNEL))?
            .set_public(true);
        Ok(())
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.base_dir.clone())
    }

    fn get_cache_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!("{}/cache", self.base_dir))
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/log", self.base_dir)))
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// The recorder's `$cases`: debug, cache, options.
fn case(name: &str) -> (bool, &'static str, Option<PhpArray>) {
    match name {
        "debug, no options" => (true, "", None),
        "debug, empty options" => (true, "", Some(PhpArray::new())),
        "debug option keeps stale_if_error" => (
            false,
            "",
            Some(php_array!["debug" => true, "stale_if_error" => 5]),
        ),
        "debug option sets stale_if_error" => (
            false,
            "",
            Some(php_array!["debug" => true, "default_ttl" => 10, "trace_level" => "short"]),
        ),
        "cache directory" => (false, "custom", None),
        "store" => (false, "store", None),
        "surrogate" => (false, "ssi", None),
        _ => (false, "", None),
    }
}

/// The directories under `base` that hold a store (`.../http_cache` or the
/// given ones), relative to `base`.
fn store_dir(base: &str) -> String {
    ["cache/http_cache", "custom", "given-store"]
        .into_iter()
        .find(|dir| std::path::Path::new(&format!("{base}/{dir}")).is_dir())
        .unwrap_or("")
        .to_owned()
}

fn run(name: &str) -> Json {
    let (debug, cache, options) = case(name);
    let base_dir = std::env::temp_dir()
        .join(format!(
            "fb-http-cache-{}-{}",
            name.replace([' ', ','], "-"),
            std::process::id()
        ))
        .to_string_lossy()
        .replace('\\', "/");
    let _ = std::fs::remove_dir_all(&base_dir);
    let kernel = Kernel::create("test", debug, RecorderKernel::new(&base_dir)).unwrap();
    let (cache, surrogate) = match cache {
        "custom" => (Cache::Dir(Some(format!("{base_dir}/custom"))), None),
        "store" => (
            Cache::Store(Arc::new(
                Store::new(format!("{base_dir}/given-store"), None).unwrap(),
            )),
            None,
        ),
        "ssi" => (
            Cache::Dir(None),
            Some(Arc::new(Ssi::new())
                as Arc<
                    dyn symfony_http_kernel::http_cache::surrogate_interface::SurrogateInterface,
                >),
        ),
        _ => (Cache::Dir(None), None),
    };
    let http_cache = HttpCache::create(kernel.clone(), cache, surrogate, options).unwrap();

    let base_options = http_cache.get_options();
    let surrogate = match http_cache.get_surrogate().map(|s| s.get_name()) {
        Some("ssi") => "Symfony\\Component\\HttpKernel\\HttpCache\\Ssi",
        _ => "Symfony\\Component\\HttpKernel\\HttpCache\\Esi",
    };
    let request = Handle::new(Request::create("/").unwrap());
    let response = http_cache
        .handle(&request, <dyn HttpKernelInterface>::MAIN_REQUEST, true)
        .unwrap();
    let (content, trace) = response.with(|r| {
        (
            r.get_content()
                .map_or_default(|c| c.to_string_lossy().into_owned()),
            r.headers()
                .get("X-Symfony-Cache", None)
                .map(|v| v.to_string_lossy().into_owned()),
        )
    });
    let service = kernel
        .get_container()
        .unwrap()
        .get("cache", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let service = HttpKernelObject::from_value(&service).unwrap();
    let same = std::ptr::eq(
        Arc::as_ptr(service.http_kernel()).cast::<()>(),
        Arc::as_ptr(&http_cache).cast::<()>(),
    );

    let entry = json!({
        "options": {
            "debug": base_options.debug,
            "trace_level": match base_options.trace_level {
                Some(TraceLevel::Full) => "full",
                Some(TraceLevel::Short) => "short",
                _ => "none",
            },
            "stale_if_error": base_options.stale_if_error,
            "default_ttl": base_options.default_ttl,
        },
        "store_dir": store_dir(&base_dir),
        "surrogate": surrogate,
        "content": content,
        "trace": trace,
        "cache_service": same,
    });
    kernel.shutdown().unwrap();
    let _ = std::fs::remove_dir_all(&base_dir);
    entry
}

#[rstest]
#[case::debug_no_options("debug, no options")]
#[case::debug_empty_options("debug, empty options")]
#[case::no_debug_no_options("no debug, no options")]
#[case::debug_option_keeps_stale_if_error("debug option keeps stale_if_error")]
#[case::debug_option_sets_stale_if_error("debug option sets stale_if_error")]
#[case::cache_directory("cache directory")]
#[case::store("store")]
#[case::surrogate("surrogate")]
fn http_cache_as_php(#[case] name: &str) {
    assert_eq!(run(name), RECORDED[name]);
}
