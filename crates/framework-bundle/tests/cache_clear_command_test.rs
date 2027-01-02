//! Port of Symfony\Bundle\FrameworkBundle\Tests\Command\CacheClearCommand\CacheClearCommandTest.php
//! and its `Fixture/TestAppKernel.php` (`TestAppKernel`,
//! `DummyFileCacheWarmer`, `TerminateListener`).
//!
//! `TestAppKernel` builds its container on the class registry of a
//! recorded functional install that has symfony/console and booted a
//! debug kernel (`ConsoleProfiler`, see `functional_app.rs`), and loads
//! upstream's `Fixture/config.yml`. Its project directory (upstream's
//! `__DIR__.'/test'`) is a temporary directory of each test: the tests run
//! at the same time. `TerminateListener::$calls` is a counter of each
//! kernel. `$_SERVER['REQUEST_TIME']` is the kernel's: it is set to the
//! test's start (PHP's CLI value, the script's start) unless the test sets
//! it.
//!
//! Upstream: symfony/framework-bundle Tests/Command/CacheClearCommand/CacheClearCommandTest.php Tests/Command/CacheClearCommand/Fixture/TestAppKernel.php

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_framework_bundle::FrameworkBundle;
use php2rs_rustfony_framework_bundle::command::cache_clear_command::{
    CacheClearCommand, CacheClearFilesystem,
};
use php2rs_rustfony_framework_bundle::console::Application;
use php2rs_rustfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_config::loader::LoaderInterface;
use symfony_console::input::input::Input;
use symfony_console::output::null_output::NullOutput;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{BundleClasses, BundleInterface, KernelInterface as _};
use symfony_dependency_injection::loader::{SharedContainer, from_config_error};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_event_dispatcher::dependency_injection::CallableObject;
use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventObject, Throwable, UndefinedMethod,
};
use symfony_filesystem::Error as FilesystemError;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelInterface, KernelSubclass};

use crate::functional_app::recorded_kernel_parts;

const DUMMY_FILE_CACHE_WARMER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Command\\CacheClearCommand\\Fixture\\DummyFileCacheWarmer";
const TERMINATE_LISTENER: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Command\\CacheClearCommand\\Fixture\\TerminateListener";

/// Upstream's `Fixture/config.yml`.
const CONFIG: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../upstream/symfony/framework-bundle/Tests/Command/CacheClearCommand/Fixture/config.yml"
);

/// `class TestAppKernel extends Kernel`.
struct TestAppKernel {
    project_dir: String,
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
    platform: Platform,
}

impl KernelSubclass for TestAppKernel {
    fn class(&self) -> &'static str {
        "Symfony\\Bundle\\FrameworkBundle\\Tests\\Command\\CacheClearCommand\\Fixture\\TestAppKernel"
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(FrameworkBundle::new(self.platform.clone()))])
    }

    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(self.project_dir.clone())
    }

    /// `$loader->load(__DIR__.DIRECTORY_SEPARATOR.'config.yml')`.
    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        _container: &SharedContainer,
        loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        loader
            .load(&Value::from(CONFIG), None)
            .map_err(|e| from_config_error(&e))?;
        Ok(())
    }

    fn build(&self, _kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.register("logger", Some("Psr\\Log\\NullLogger"))?;
        container
            .register(DUMMY_FILE_CACHE_WARMER, Some(DUMMY_FILE_CACHE_WARMER))?
            .add_tag("kernel.cache_warmer", PhpArray::new());
        container
            .register(TERMINATE_LISTENER, Some(TERMINATE_LISTENER))?
            .add_tag(
                "kernel.event_listener",
                php_array!["event" => "console.terminate", "method" => "onConsoleTerminate"],
            );
        Ok(())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

/// `DummyFileCacheWarmer`: not optional, writes `dummy.txt` in the cache
/// directory.
fn dummy_file_cache_warmer() -> Value {
    ServiceObject::new(DUMMY_FILE_CACHE_WARMER)
        .implements("Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface")
        .method("isOptional", |_, _| Ok(Value::Bool(false)))
        .method("warmUp", |_, arguments| {
            let cache_dir = arguments
                .first()
                .and_then(Value::to_php_string)
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            std::fs::write(format!("{cache_dir}/dummy.txt"), "Hello").map_err(|e| {
                symfony_dependency_injection::Error::logic(format!("file_put_contents: {e}"))
            })?;
            Ok(Value::Array(PhpArray::new()))
        })
        .into_value()
}

/// `TerminateListener`: `onConsoleTerminate()` counts its calls in `calls`.
struct TerminateListener {
    calls: Arc<AtomicI64>,
}

impl Callable for TerminateListener {
    fn class(&self) -> &'static str {
        TERMINATE_LISTENER
    }

    fn call(
        &self,
        method: &str,
        _event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), Throwable> {
        if !method.eq_ignore_ascii_case("onConsoleTerminate") {
            return Err(UndefinedMethod::error(TERMINATE_LISTENER, method));
        }
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

fn terminate_listener(calls: &Arc<AtomicI64>) -> Value {
    CallableObject::new(Arc::new(TerminateListener {
        calls: Arc::clone(calls),
    }))
    .into_value()
}

/// A test's project directory and `TerminateListener::$calls`.
struct Fixture {
    project_dir: String,
    calls: Arc<AtomicI64>,
}

impl Fixture {
    /// `setUp()`: the project directory; `None` when upstream is not
    /// fetched.
    fn set_up(test: &str) -> Option<Self> {
        if !Path::new(CONFIG).is_file() {
            eprintln!("skipped: {CONFIG} is not fetched (run scripts/fetch-upstream.sh)");
            return None;
        }
        let project_dir = std::env::temp_dir()
            .join(format!(
                "cache-clear-command-test-{}-{test}/test",
                std::process::id()
            ))
            .to_string_lossy()
            .replace('\\', "/");
        let _ = std::fs::remove_dir_all(&project_dir);
        std::fs::create_dir_all(&project_dir).unwrap();
        Some(Self {
            project_dir,
            calls: Arc::new(AtomicI64::new(0)),
        })
    }

    /// `new TestAppKernel('test', true)` (or a clone of it), whose
    /// `$_SERVER['REQUEST_TIME']` is `request_time`.
    fn kernel(&self, request_time: i64) -> Arc<AppKernel<TestAppKernel>> {
        let (mut classes, bundle_classes, platform) =
            recorded_kernel_parts("ConsoleProfiler").expect("recorded ConsoleProfiler");
        classes.add_implementation(
            ClassMetadata::class(DUMMY_FILE_CACHE_WARMER)
                .with_method(MethodMetadata::public("isOptional"))
                .with_method(MethodMetadata::public("warmUp"))
                .with_constructor(|_| Ok(dummy_file_cache_warmer())),
        );
        let calls = Arc::clone(&self.calls);
        classes.add_implementation(
            ClassMetadata::class(TERMINATE_LISTENER)
                .with_constructor(move |_| Ok(terminate_listener(&calls))),
        );
        let kernel = Kernel::create(
            "test",
            true,
            TestAppKernel {
                project_dir: self.project_dir.clone(),
                classes: Arc::new(classes),
                bundle_classes,
                platform,
            },
        )
        .unwrap();
        kernel
            .globals()
            .server
            .insert(Key::from("REQUEST_TIME"), Value::from(request_time));
        kernel
    }

    /// `new Application($kernel)` with `setCatchExceptions(false)`.
    fn application(kernel: &Arc<AppKernel<TestAppKernel>>) -> Application {
        let mut application =
            Application::new(Arc::clone(kernel) as Arc<dyn KernelInterface>).unwrap();
        application.set_catch_exceptions(false);
        application
    }

    /// `$application->doRun(new ArrayInput(['cache:clear']), new NullOutput())`.
    fn clear(application: &mut Application) {
        Self::run_clear(application).unwrap();
    }

    fn run_clear(application: &mut Application) -> symfony_console::exception::Result<i64> {
        let mut input = Input::array(php_array!["cache:clear"], None)?;
        application.do_run(&mut input, &mut NullOutput::new())
    }
}

impl Drop for Fixture {
    /// `tearDown()`.
    fn drop(&mut self) {
        if let Some(parent) = Path::new(&self.project_dir).parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }
}

#[test]
fn testConsoleTerminateListenersAreCalled() {
    let Some(fixture) = Fixture::set_up("terminate") else {
        return;
    };
    let kernel = fixture.kernel(php2rs_compatibility_tools::value::clock::time());

    fixture.calls.store(0, Ordering::SeqCst);

    let mut application = Fixture::application(&kernel);
    Fixture::clear(&mut application);

    assert_eq!(1, fixture.calls.load(Ordering::SeqCst));
}

#[test]
fn testCacheIsWarmedWhenCalledTwice() {
    let Some(fixture) = Fixture::set_up("twice") else {
        return;
    };
    let kernel = fixture.kernel(php2rs_compatibility_tools::value::clock::time());
    let mut application =
        Fixture::application(&fixture.kernel(php2rs_compatibility_tools::value::clock::time()));
    Fixture::clear(&mut application);

    // `$_SERVER['REQUEST_TIME'] = time() + 1;`
    let mut application =
        Fixture::application(&fixture.kernel(php2rs_compatibility_tools::value::clock::time() + 1));
    Fixture::clear(&mut application);

    assert!(Path::new(&format!("{}/dummy.txt", kernel.get_cache_dir())).is_file());
}

/// The `Filesystem` of a concurrent HTTP request: it recreates the build
/// directory as soon as `cache:clear` has moved it aside.
struct ConcurrentFilesystem {
    real_build_dir: String,
}

impl CacheClearFilesystem for ConcurrentFilesystem {
    fn rename(&self, origin: &[u8], target: &[u8], overwrite: bool) -> Result<(), FilesystemError> {
        symfony_filesystem::Filesystem.rename(origin, target, overwrite)?;

        if origin == self.real_build_dir.as_bytes() && !Path::new(&self.real_build_dir).is_dir() {
            self.mkdir(self.real_build_dir.as_bytes())?;
            std::fs::write(
                format!("{}/concurrent.php", self.real_build_dir),
                "<?php // rebuilt by a concurrent request",
            )
            .map_err(|e| FilesystemError::new(symfony_filesystem::Class::Runtime, e.to_string()))?;
        }
        Ok(())
    }
}

#[test]
fn testCacheIsClearedWhenBuildDirIsRecreatedConcurrently() {
    let Some(fixture) = Fixture::set_up("concurrently") else {
        return;
    };
    let kernel = fixture.kernel(php2rs_compatibility_tools::value::clock::time());
    // Boot once to learn the exact build dir path the command will use.
    kernel.boot().unwrap();
    let real_build_dir = kernel
        .get_container()
        .unwrap()
        .get_parameter("kernel.build_dir")
        .unwrap()
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned();

    let fs = Arc::new(ConcurrentFilesystem {
        real_build_dir: real_build_dir.clone(),
    });

    let mut application = Fixture::application(&kernel);
    let command = application
        .find("cache:clear")
        .unwrap()
        .get_command()
        .unwrap();
    command
        .lock()
        .handler_mut::<CacheClearCommand>()
        .expect("CacheClearCommand")
        .set_filesystem(fs);

    // Force the rebuild+publish path (the container looks stale) instead of the
    // "cache is fresh" shortcut, so the final rename is actually exercised.
    kernel.globals().server.insert(
        Key::from("REQUEST_TIME"),
        Value::from(php2rs_compatibility_tools::value::clock::time() + 1),
    );
    Fixture::clear(&mut application);

    // The freshly warmed-up cache wins: the command completes, the warmer output is
    // in place and the concurrent rebuild is gone instead of being merged into it.
    assert!(Path::new(&format!("{}/dummy.txt", kernel.get_cache_dir())).is_file());
    assert!(!Path::new(&format!("{real_build_dir}/concurrent.php")).exists());
}

/// The `Filesystem` whose `dumpFile()` always fails.
struct ReadOnlyFilesystem;

impl CacheClearFilesystem for ReadOnlyFilesystem {
    fn dump_file(&self, _filename: &[u8], _content: &[u8]) -> Result<(), FilesystemError> {
        Err(FilesystemError::new(
            symfony_filesystem::Class::Io,
            "Cache rewrite failed.",
        ))
    }
}

#[test]
fn testFailedPathRewriteDoesNotReplaceTheWorkingCache() {
    let Some(fixture) = Fixture::set_up("rewrite") else {
        return;
    };
    let kernel = fixture.kernel(php2rs_compatibility_tools::value::clock::time());
    kernel.boot().unwrap();
    let build_dir = kernel
        .get_container()
        .unwrap()
        .get_parameter("kernel.build_dir")
        .unwrap()
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let original = format!("{build_dir}/original");
    std::fs::write(&original, "").unwrap();

    let mut application = Fixture::application(&kernel);
    let command = application
        .find("cache:clear")
        .unwrap()
        .get_command()
        .unwrap();
    command
        .lock()
        .handler_mut::<CacheClearCommand>()
        .expect("CacheClearCommand")
        .set_filesystem(Arc::new(ReadOnlyFilesystem));

    kernel.globals().server.insert(
        Key::from("REQUEST_TIME"),
        Value::from(php2rs_compatibility_tools::value::clock::time() + 1),
    );
    let error = Fixture::run_clear(&mut application).unwrap_err();

    assert_eq!("Cache rewrite failed.", error.to_string());
    assert!(Path::new(&original).is_file());
}
