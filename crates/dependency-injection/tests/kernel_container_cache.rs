//! A kernel's [`ContainerCache`]: the kernels of one build directory and
//! container class compile once, as PHP's do with the dumped file, and
//! share nothing but the dump. When an entry is used follows
//! `KernelTrait::initializeContainer()`.
//!
//! Upstream: none

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::time::{Duration, SystemTime};

use php_value::object::StdClass;
use php_value::{PhpArray, Value};
use symfony_config::Error as ConfigError;
use symfony_config::resource::{FileResource, ResourceInterface, SelfCheckingResourceInterface};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::container_interface::InvalidBehavior;
use symfony_dependency_injection::exception::{Error, Result};
use symfony_dependency_injection::kernel::{AbstractKernel, ContainerCache, KernelSubclass};
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dotenv::Globals;

/// What a kernel does in `build()`.
type Build = Arc<dyn Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync>;

struct TestKernel {
    dir: String,
    cache: Option<Arc<ContainerCache>>,
    build: Build,
}

impl KernelSubclass for TestKernel {
    fn class(&self) -> &'static str {
        "App\\Kernel"
    }

    fn get_project_dir(&self, _kernel: &AbstractKernel<Self>) -> Result<String> {
        Ok(self.dir.clone())
    }

    fn build(
        &self,
        _kernel: &AbstractKernel<Self>,
        container: &mut ContainerBuilder,
    ) -> Result<()> {
        (self.build)(container)
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        let mut registry = ClassRegistry::new();
        registry.add_class(
            ClassMetadata::class("App\\Service")
                .with_constructor(|_| Ok(ServiceObject::new("App\\Service").into_value())),
        );
        Some(Arc::new(registry))
    }

    fn container_cache(&self) -> Option<&ContainerCache> {
        self.cache.as_deref()
    }
}

type Kernel = Arc<AbstractKernel<TestKernel>>;

/// A project directory and its kernels' cache, with the number of builds.
struct App {
    dir: PathBuf,
    cache: Arc<ContainerCache>,
    builds: Arc<AtomicUsize>,
}

impl App {
    fn new(test: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sf_kernel_container_cache_{test}_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self {
            dir,
            cache: Arc::new(ContainerCache::new()),
            builds: Arc::default(),
        }
    }

    fn kernel_with(
        &self,
        env: &str,
        debug: bool,
        globals: Globals,
        build: impl Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync + 'static,
    ) -> Kernel {
        let builds = self.builds.clone();
        AbstractKernel::with_globals(
            env,
            debug,
            TestKernel {
                dir: self.dir.to_string_lossy().into_owned(),
                cache: Some(self.cache.clone()),
                build: Arc::new(move |container| {
                    builds.fetch_add(1, Ordering::SeqCst);
                    container
                        .register("app", Some("App\\Service"))?
                        .set_public(true);
                    build(container)
                }),
            },
            Arc::new(Mutex::new(globals)),
        )
        .unwrap()
    }

    fn kernel(
        &self,
        debug: bool,
        build: impl Fn(&mut ContainerBuilder) -> Result<()> + Send + Sync + 'static,
    ) -> Kernel {
        self.kernel_with("test", debug, Globals::new(), build)
    }

    fn builds(&self) -> usize {
        self.builds.load(Ordering::SeqCst)
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn service(kernel: &Kernel, id: &str) -> Value {
    kernel
        .container()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

#[test]
fn kernels_share_the_compiled_container_only() {
    let app = App::new("share");
    let one = app.kernel(false, |_| Ok(()));
    let two = app.kernel(false, |_| Ok(()));
    one.parent_boot().unwrap();
    two.parent_boot().unwrap();

    assert_eq!(1, app.builds());
    assert!(service(&one, "kernel").identical(&one.to_value().unwrap()));
    assert!(service(&two, "kernel").identical(&two.to_value().unwrap()));
    assert!(service(&one, "app").identical(&service(&one, "app")));
    assert!(!service(&one, "app").identical(&service(&two, "app")));
}

#[test]
fn a_kernel_booted_again_has_new_services() {
    let app = App::new("reboot");
    let kernel = app.kernel(false, |_| Ok(()));
    kernel.parent_boot().unwrap();
    let before = service(&kernel, "app");
    kernel.parent_shutdown().unwrap();
    assert!(kernel.container().is_err());
    kernel.parent_boot().unwrap();

    assert_eq!(1, app.builds());
    assert!(!before.identical(&service(&kernel, "app")));
    assert!(service(&kernel, "kernel").identical(&kernel.to_value().unwrap()));
}

#[test]
fn env_vars_are_those_of_the_kernel() {
    let app = App::new("env");
    for dsn in ["one", "two"] {
        let mut globals = Globals::new();
        globals.env.insert("APP_DSN", Value::from(dsn));
        let kernel = app.kernel_with("test", false, globals, |container| {
            container.set_parameter("dsn", "dsn:%env(APP_DSN)%")
        });
        kernel.parent_boot().unwrap();
        let parameter = kernel.container().unwrap().get_parameter("dsn").unwrap();
        assert!(parameter.identical(&Value::from(format!("dsn:{dsn}"))));
    }
    assert_eq!(1, app.builds());
}

#[test]
fn environment_and_debug_have_their_own_entry() {
    let app = App::new("key");
    for _ in 0..2 {
        for (env, debug) in [("test", false), ("test", true), ("dev", false)] {
            app.kernel_with(env, debug, Globals::new(), |_| Ok(()))
                .parent_boot()
                .unwrap();
        }
    }
    assert_eq!(3, app.builds());
}

#[test]
fn concurrent_misses_compile_once() {
    const KERNELS: usize = 4;
    let app = App::new("concurrent");
    let barrier = Barrier::new(KERNELS);
    std::thread::scope(|scope| {
        for _ in 0..KERNELS {
            scope.spawn(|| {
                let kernel = app.kernel(true, |container| {
                    std::thread::sleep(Duration::from_millis(50));
                    container.set_parameter("built", true)
                });
                barrier.wait();
                kernel.parent_boot().unwrap();
                let built = kernel.container().unwrap().get_parameter("built").unwrap();
                assert!(built.is_truthy());
                assert!(service(&kernel, "kernel").identical(&kernel.to_value().unwrap()));
            });
        }
    });
    assert_eq!(1, app.builds());
}

#[test]
fn a_failed_build_is_not_kept() {
    let app = App::new("failed");
    let failing = app.kernel(false, |_| Err(Error::runtime("no build")));
    assert_eq!("no build", failing.parent_boot().unwrap_err().message());
    app.kernel(false, |_| Ok(())).parent_boot().unwrap();
    assert_eq!(2, app.builds());
}

#[test]
fn a_panicking_build_lets_the_next_kernel_build() {
    let app = App::new("panic");
    std::thread::scope(|scope| {
        let kernel = app.kernel(false, |_| panic!("a build that panics"));
        assert!(scope.spawn(move || kernel.parent_boot()).join().is_err());
    });
    app.kernel(false, |_| Ok(())).parent_boot().unwrap();
    assert_eq!(2, app.builds());
}

#[test]
fn a_kernel_booted_by_a_build_compiles_its_own() {
    let app = App::new("nested");
    let inner = app.kernel(false, |_| Ok(()));
    let outer = app.kernel(false, move |_| inner.parent_boot());
    outer.parent_boot().unwrap();
    assert_eq!(2, app.builds());
}

/// As PHP's dump would fail; without the cache the container is not
/// dumped, and boots.
#[test]
fn an_object_in_a_definition_fails_the_boot() {
    let build = |container: &mut ContainerBuilder| {
        container
            .register("object", Some("App\\Service"))?
            .set_public(true)
            .add_argument(StdClass::object(PhpArray::new()));
        Ok(())
    };
    let app = App::new("object");
    assert_eq!(
        "Unable to dump a service container if a parameter is an object or a resource, got \"stdClass\".",
        app.kernel(false, build)
            .parent_boot()
            .unwrap_err()
            .message()
    );

    let uncached = AbstractKernel::with_globals(
        "test",
        false,
        TestKernel {
            dir: app.dir.to_string_lossy().into_owned(),
            cache: None,
            build: Arc::new(build),
        },
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap();
    uncached.parent_boot().unwrap();
}

#[test]
fn deleting_the_cache_directory_empties_the_cache() {
    let app = App::new("deleted");
    app.kernel(false, |_| Ok(())).parent_boot().unwrap();
    std::fs::remove_dir_all(app.dir.join("var")).unwrap();
    app.kernel(false, |_| Ok(())).parent_boot().unwrap();
    assert_eq!(2, app.builds());
}

/// Writes the tracked file of [`tracking`] kernels as of `seconds` from
/// now.
fn touch(app: &App, seconds: u64) {
    let file = std::fs::File::create(app.dir.join("tracked")).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(seconds))
        .unwrap();
}

/// A kernel whose container depends on a file.
fn tracking(app: &App, debug: bool) -> Kernel {
    let tracked = app.dir.join("tracked").to_string_lossy().into_owned();
    app.kernel(debug, move |container| {
        container.add_resource(Arc::new(FileResource::new(tracked.as_bytes()).unwrap()));
        Ok(())
    })
}

#[test]
fn debug_kernels_check_the_resources_until_they_are_fresh() {
    let app = App::new("stale");
    touch(&app, 0);
    tracking(&app, true).parent_boot().unwrap();
    touch(&app, 100);
    tracking(&app, true).parent_boot().unwrap();
    assert_eq!(2, app.builds(), "a changed file makes the entry stale");

    let app = App::new("fresh");
    touch(&app, 0);
    tracking(&app, true).parent_boot().unwrap();
    tracking(&app, true).parent_boot().unwrap();
    assert_eq!(1, app.builds(), "an unchanged file does not");
    touch(&app, 100);
    tracking(&app, true).parent_boot().unwrap();
    assert_eq!(1, app.builds(), "self::$freshCache: checked once");
}

#[test]
fn kernels_without_debug_check_no_resource() {
    let app = App::new("no_debug");
    touch(&app, 0);
    tracking(&app, false).parent_boot().unwrap();
    touch(&app, 100);
    tracking(&app, false).parent_boot().unwrap();
    assert_eq!(1, app.builds());
}

#[test]
fn resource_tracking_can_be_disabled() {
    let app = App::new("untracked");
    let boot = || {
        let mut globals = Globals::new();
        globals
            .server
            .insert("SYMFONY_DISABLE_RESOURCE_TRACKING", Value::from("1"));
        let tracked = app.dir.join("tracked").to_string_lossy().into_owned();
        app.kernel_with("test", true, globals, move |container| {
            container.add_resource(Arc::new(FileResource::new(tracked.as_bytes()).unwrap()));
            Ok(())
        })
        .parent_boot()
        .unwrap();
    };
    touch(&app, 0);
    boot();
    touch(&app, 100);
    boot();
    assert_eq!(1, app.builds());
}

/// A resource whose class the meta file's reader does not know.
#[derive(Debug)]
struct UnknownResource;

impl ResourceInterface for UnknownResource {
    fn class(&self) -> &'static str {
        "App\\UnknownResource"
    }

    fn to_string(&self) -> Vec<u8> {
        b"unknown".to_vec()
    }

    fn serialize(&self) -> std::result::Result<PhpArray, ConfigError> {
        Ok(PhpArray::new())
    }

    fn as_self_checking(&self) -> Option<&dyn SelfCheckingResourceInterface> {
        Some(self)
    }
}

impl SelfCheckingResourceInterface for UnknownResource {
    fn is_fresh(&self, _timestamp: i64) -> std::result::Result<bool, ConfigError> {
        Ok(true)
    }
}

#[test]
fn a_resource_that_cannot_be_checked_is_stale() {
    let app = App::new("unknown");
    for _ in 0..2 {
        app.kernel(true, |container| {
            container.add_resource(Arc::new(UnknownResource));
            Ok(())
        })
        .parent_boot()
        .unwrap();
    }
    assert_eq!(2, app.builds());
}
