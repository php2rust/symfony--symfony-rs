//! Replays `data/test_kernel.json` (`scripts/record.sh
//! framework-bundle-test-kernel`): symfony/asset-mapper's test kernel
//! (`Tests/Fixtures/AssetMapperTestAppKernel.php`, `FrameworkBundle` with
//! `http_client`, `assets`, `asset_mapper` and `test`), booted by PHP on
//! the install of asset-mapper's own repository. The kernel here builds
//! and compiles its container on the class registry PHP's autoloader gave
//! (every class PHP declared), and the compiled container must dump to
//! the same XML.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, PoisonError};

use php_value::php_array;
use serde_json::Value as Json;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::alias::Alias;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{
    BundleClasses, BundleInterface, SERVICES_BUNDLE, ServicesBundle,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::recorded_classes;
use symfony_framework_bundle::FrameworkBundle;
use symfony_framework_bundle::dependency_injection::configuration::Platform;
use symfony_http_kernel::kernel::{AppKernel, Kernel, KernelMethods as _, KernelSubclass};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/test_kernel.json")).expect("data/test_kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-framework-test-kernel-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("project")).expect("root");
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

/// The kernel's project directory when PHP ran it, which the recording
/// writes as `ROOT/project`.
const PHP_PROJECT_DIR: &str = "/work/upstream/symfony/asset-mapper/Tests/Fixtures";

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes the bundles create by class and of the run-time classes the
/// kernel's boot creates.
fn classes() -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    symfony_console_dependency_injection::register_classes(&mut registry);
    symfony_http_client::dependency_injection::register_classes(&mut registry);
    symfony_http_kernel::cache_warmer::register_classes(&mut registry);
    symfony_http_kernel::cache_clearer::register_classes(&mut registry);
    symfony_dependency_injection::env_var_classes::register_classes(&mut registry);
    symfony_dependency_injection::service_locator::register_classes(&mut registry);
    symfony_framework_bundle::cache_warmer::register_classes(&mut registry);
    symfony_framework_bundle::test::register_classes(&mut registry);
    symfony_framework_bundle::secrets::register_classes(&mut registry);
    registry
}

/// `vendor/composer/installed.php` of the recorded install.
fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    symfony_config::composer::set_installed_versions(
        versions.iter().map(|(n, v)| (n.as_str(), v.as_deref())),
    );
}

/// `RecordedTestKernel extends AssetMapperTestAppKernel`.
struct RecordedTestKernel {
    classes: Arc<ClassRegistry>,
    bundle_classes: BundleClasses,
}

impl RecordedTestKernel {
    fn new() -> Self {
        Self {
            classes: Arc::new(classes()),
            // symfony/console is installed.
            bundle_classes: BundleClasses::new()
                .with(SERVICES_BUNDLE, Vec::new(), || {
                    Arc::new(ServicesBundle::bundle())
                })
                .with(
                    symfony_console_dependency_injection::CONSOLE_BUNDLE,
                    symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
                    || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
                )
                .with(
                    FrameworkBundle::CLASS,
                    FrameworkBundle::required_bundles(),
                    || Arc::new(FrameworkBundle::new(Platform::default())),
                ),
        }
    }
}

impl KernelSubclass for RecordedTestKernel {
    fn class(&self) -> &'static str {
        "RecordedTestKernel"
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(
            "Symfony\\Component\\AssetMapper\\Tests\\Fixtures\\AssetMapperTestAppKernel",
        )
    }

    fn register_bundles(&self, _kernel: &AppKernel<Self>) -> Result<Vec<Arc<dyn BundleInterface>>> {
        Ok(vec![Arc::new(FrameworkBundle::new(Platform::default()))])
    }

    /// PHP's own path, which the cache pools' namespaces hash
    /// (`cache.prefix.seed`); the test reads no file there.
    fn get_project_dir(&self, _kernel: &AppKernel<Self>) -> Result<String> {
        Ok(PHP_PROJECT_DIR.to_owned())
    }

    fn get_cache_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        Ok(format!(
            "{}/project/var/cache/{}",
            *ROOT,
            kernel.environment()
        ))
    }

    fn get_build_dir(&self, kernel: &AppKernel<Self>) -> Result<String> {
        self.get_cache_dir(kernel)
    }

    fn get_log_dir(&self, _kernel: &AppKernel<Self>) -> Result<Option<String>> {
        Ok(Some(format!("{}/project/var/log", *ROOT)))
    }

    fn register_container_configuration(
        &self,
        _kernel: &AppKernel<Self>,
        container: &SharedContainer,
        _loader: &Arc<dyn LoaderInterface>,
    ) -> Result<()> {
        let mut container = container.lock().unwrap_or_else(PoisonError::into_inner);
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_client" => true,
                "assets" => php_value::Value::Null,
                "asset_mapper" => php_array![
                    "paths" => php_array!["dir1", "dir2", "non_ascii", "assets"],
                    "public_prefix" => "assets",
                ],
                "test" => true,
            ]),
        )?;
        container.set_alias(
            "public.assets.packages",
            Alias::new("assets.packages", true),
        )?;
        Ok(())
    }

    fn build(&self, _kernel: &AppKernel<Self>, container: &mut ContainerBuilder) -> Result<()> {
        container.register("logger", Some("Psr\\Log\\NullLogger"))?;
        Ok(())
    }

    fn bundle_classes(&self) -> &BundleClasses {
        &self.bundle_classes
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    install();

    let kernel = Kernel::create("test", true, RecordedTestKernel::new()).unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let mut container = container.lock().unwrap();
    container.compile(false).unwrap();
    let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
    // The port reads the packages' own files from `vendor://`.
    let xml = xml
        .to_string_lossy()
        .replace(PHP_PROJECT_DIR, "ROOT/project")
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    let expected = DATA["container"].as_str().expect("container");
    if xml != expected {
        let diff = diff_lines(expected, &xml);
        panic!("{} lines differ:\n{}", diff.len(), diff.join("\n"));
    }
}

/// The lines only one side has, `-` for PHP's and `+` for ours (first 80).
fn diff_lines(expected: &str, actual: &str) -> Vec<String> {
    let expected: Vec<&str> = expected.lines().collect();
    let actual: Vec<&str> = actual.lines().collect();
    let mut out = Vec::new();
    for line in &expected {
        if !actual.contains(line) {
            out.push(format!("- {line}"));
        }
    }
    for line in &actual {
        if !expected.contains(line) {
            out.push(format!("+ {line}"));
        }
    }
    out.truncate(80);
    out
}
