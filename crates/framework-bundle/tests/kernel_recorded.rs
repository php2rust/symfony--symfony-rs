//! Replays `data/kernel.json` (`scripts/record.sh framework-bundle-kernel`):
//! a `MicroKernelTrait` kernel with `FrameworkBundle`, booted by PHP on a
//! project that requires only symfony/framework-bundle and
//! symfony/console. The kernel here builds and compiles its container on
//! the class registry PHP's autoloader gave (every class PHP declared),
//! and the compiled container must dump to the same XML.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::php_array;
use php2rs_rustfony_framework_bundle::kernel::{MicroAppKernel, MicroKernel, MicroKernelSubclass};
use serde_json::Value as Json;
use symfony_config::loader::LoaderInterface;
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::dumper::XmlDumper;
use symfony_dependency_injection::exception::Result;
use symfony_dependency_injection::kernel::{AbstractKernel, BundleClasses};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::recorded_classes;
use symfony_dotenv::Globals;
use symfony_http_kernel::kernel::{Kernel, KernelMethods as _};

static DATA: LazyLock<Json> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/kernel.json")).expect("data/kernel.json")
});

/// Where `ROOT` is here: a directory under the system's temporary one.
static ROOT: LazyLock<String> = LazyLock::new(|| {
    let dir = std::env::temp_dir().join(format!(
        "symfony-rs-framework-kernel-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("project")).expect("root");
    let real = symfony_finder::fs::realpath(dir.to_string_lossy().as_bytes()).expect("realpath");
    String::from_utf8_lossy(&real).replace('\\', "/")
});

fn text(json: &Json) -> Option<String> {
    json.as_str().map(str::to_owned)
}

/// The classes PHP declared, with the Rust constructors of the compiler
/// passes the bundles create by class.
pub(crate) fn classes() -> ClassRegistry {
    let mut registry = recorded_classes::registry(&DATA["classes"], &ROOT);
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    symfony_console_dependency_injection::register_classes(&mut registry);
    registry
}

/// `vendor/composer/installed.php` of the recorded install.
pub(crate) fn install() {
    let versions = recorded_classes::installed_versions(&DATA["versions"]);
    // The versions are the process's: the other tests, which run at the same
    // time, write the documentation links of FrameworkBundle 8.2.
    symfony_config::composer::set_installed_versions(versions.iter().map(|(name, version)| {
        let version = match name.as_str() {
            "symfony/framework-bundle" => Some("8.2.3.0"),
            _ => version.as_deref(),
        };
        (name.as_str(), version)
    }));
}

/// `RecordedKernel`.
struct RecordedKernel {
    classes: Arc<ClassRegistry>,
}

impl MicroKernelSubclass for RecordedKernel {
    fn class(&self) -> &'static str {
        "RecordedKernel"
    }

    fn get_project_dir(&self, _kernel: &MicroAppKernel<Self>) -> Result<String> {
        Ok(format!("{}/project", *ROOT))
    }

    fn register_bundles(
        &self,
        _kernel: &MicroAppKernel<Self>,
    ) -> Result<Vec<Arc<dyn symfony_dependency_injection::kernel::BundleInterface>>> {
        Ok(vec![Arc::new(
            php2rs_rustfony_framework_bundle::FrameworkBundle::new(self.platform()),
        )])
    }

    /// `configureContainer(ContainerBuilder $c, LoaderInterface $loader)`.
    fn configure_container_type(&self) -> Option<&'static str> {
        Some("Symfony\\Component\\DependencyInjection\\ContainerBuilder")
    }

    fn configure_container(
        &self,
        _kernel: &MicroAppKernel<Self>,
        _container: &ContainerConfigurator,
        _loader: &Arc<dyn LoaderInterface>,
        builder: &SharedContainer,
    ) -> Result<()> {
        builder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .load_from_extension(
                "framework",
                Some(php_array![
                    "secret" => "S3CRET",
                    "router" => php_array!["utf8" => true],
                    "http_method_override" => false,
                    "php_errors" => php_array!["log" => true],
                    "handle_all_throwables" => true,
                    "cache" => php_array!["prefix_seed" => "recorded"],
                ]),
            )?;
        Ok(())
    }

    /// symfony/console is installed.
    fn bundle_classes(&self) -> BundleClasses {
        BundleClasses::new().with(
            symfony_console_dependency_injection::CONSOLE_BUNDLE,
            symfony_console_dependency_injection::ConsoleBundle::required_bundles(),
            || Arc::new(symfony_console_dependency_injection::ConsoleBundle::bundle()),
        )
    }

    fn class_registry(&self) -> Option<Arc<ClassRegistry>> {
        Some(self.classes.clone())
    }
}

#[test]
fn the_compiled_container_is_the_one_php_compiles() {
    install();

    let kernel = AbstractKernel::with_globals(
        "test",
        false,
        Kernel::wrap(MicroKernel::new(RecordedKernel {
            classes: Arc::new(classes()),
        })),
        Arc::new(Mutex::new(Globals::new())),
    )
    .unwrap();
    kernel.parent_initialize_bundles().unwrap();
    let container = kernel.build_container().unwrap();
    let mut container = container.lock().unwrap();
    container.compile(false).unwrap();
    let xml = XmlDumper::new(&mut container).dump_xml().unwrap();
    // The port reads the packages' own files from `vendor://`.
    let xml = xml
        .to_string_lossy()
        .replace(ROOT.as_str(), "ROOT")
        .replace("vendor://", "ROOT/vendor/");

    let expected = text(&DATA["container"]).expect("container");
    if xml != expected {
        let diff: Vec<String> = diff_lines(&expected, &xml);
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
